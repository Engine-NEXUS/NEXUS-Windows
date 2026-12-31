"""
Moonshine STT server for NEXUS — local fallback when Groq cloud is unavailable.

This server runs LOCALLY on the user's device (127.0.0.1:39217).
Audio is sent from the NEXUS Rust client to this local server, transcribed,
and only the resulting TEXT is returned.

Architecture:
  Primary:   Groq Whisper Large v3 (cloud, free tier)
  Fallback:  Moonshine (local, CPU)

Moonshine is used instead of faster-whisper because:
  - Moonshine Small Streaming (123M params) has 7.84% WER vs Whisper tiny.en's ~18%
  - Moonshine is 10-100x faster than Whisper for real-time speech
  - Moonshine uses ONNX Runtime (same as our wake word engine)
  - Moonshine is designed for voice command recognition (low latency, streaming)

Requirements:
  pip install moonshine-voice fastapi uvicorn python-multipart

Run locally on the device:
  uvicorn stt_server:app --host 127.0.0.1 --port 39217

Environment:
  MOONSHINE_MODEL  — model architecture name (default: medium_streaming)
                     Options: tiny_streaming, small_streaming, medium_streaming
                     parakeet_ultra: Parakeet Ultra instead of Moonshine (see below; docs/changes/306)
  NEXUS_SPEECH_MODELS — folder of the Parakeet files; NEXUS sets it
  MOONSHINE_LANG   — language code (default: en)
  MOONSHINE_ORT_SINGLE_THREAD — "1" (default here): one thread instead of one per core

Models (CPU, ONNX Runtime):
  - tiny_streaming:   34M params,  12.00% WER, ~69ms on Linux x86
  - small_streaming:  123M params,  7.84% WER, ~165ms on Linux x86
  - medium_streaming: 245M params,  6.65% WER, ~269ms on Linux x86  (default)
"""

from __future__ import annotations

import os
import sys
import logging
import time
import io
import struct
import wave
import array
import asyncio
import hashlib
import json
import urllib.request

from fastapi import FastAPI, Request, UploadFile, File, WebSocket, WebSocketDisconnect
from fastapi.responses import JSONResponse

log = logging.getLogger("NEXUS.stt")
logging.basicConfig(level=logging.INFO, format="%(asctime)s %(levelname)s %(name)s %(message)s")

# ─── Model Configuration ───────────────────────────────────────────────────

# About 720 MB in memory; small_streaming takes about 430 MB (measured on Linux, 2026-12-23).
DEFAULT_MODEL = "medium_streaming"
MODEL_ARCH_NAME = os.getenv("MOONSHINE_MODEL", DEFAULT_MODEL)
LANGUAGE = os.getenv("MOONSHINE_LANG", "en")

# One thread instead of one per core: on a 16-core laptop the threads slowed each other down (1.9 s instead of 0.4 s for a
# short command, same words; docs/changes/286). NEXUS sets this too; this line is for a server started by hand.
os.environ.setdefault("MOONSHINE_ORT_SINGLE_THREAD", "1")

app = FastAPI(title="NEXUS STT (Moonshine)", version="0.3.0")

# ─── Parakeet Ultra ────────────────────────────────────────────────────────
#
# Parakeet-TDT-0.6B-v3 by NVIDIA, trained further by Moondream (Parakeet Ultra), 4-bit export by threebobss, all CC BY 4.0;
# it runs with sherpa-onnx (Apache-2.0). It reads a recording as a whole, about 750 MB in memory (docs/changes/306).

ULTRA = "parakeet_ultra"
ULTRA_SOURCE = "https://huggingface.co/threebobss/parakeet-tdt-0.6b-v3-int4-sherpa/resolve/668eec7e47652c8b90739ca901edb3c1b9ded718/"
# name: (bytes, SHA-256). `stt_model.rs` knows the sizes too.
ULTRA_FILES = {
    "encoder.int4.onnx": (391_387_125, "0ff2b716502656a5a3eae53adf4d049354cb282b0bf123b85bcb6837af95a8b0"),
    "decoder.int8.onnx": (11_845_274, "1fab98fe6c12aded87d2da66272cc9e148d0a0044ce3850a12fe56302ec4a922"),
    "joiner.int8.onnx": (6_355_277, "8ba94c6919c17a6bd27368fb89533628a72ffc81d4acedebf3cdcb2cae331dbb"),
    "tokens.txt": (93_939, "d58544679ea4bc6ac563d1f545eb7d474bd6cfa467f0a6e2c1dc1c7d37e3c35d"),
}
# The joiner that writes English letters only, made here from the downloaded one.
ULTRA_JOINER = "joiner.english.onnx"
# Where the joiner keeps the number that is added to the score of each piece of text (float32, one for each token).
ULTRA_BIAS_AT, ULTRA_BIAS_LEN = 8859, 8198
RATE = 16000


def _ultra_dir() -> str:
    root = os.getenv("NEXUS_SPEECH_MODELS") or os.path.join(os.path.expanduser("~"), ".cache", "nexus-speech-models")
    return os.path.join(root, "parakeet-ultra-668eec7e")


def _fetch_file(url: str, path: str, size: int, sha256: str) -> None:
    """Download one file. A stopped download goes on where it was; a file with other contents is never kept."""
    if os.path.exists(path) and os.path.getsize(path) == size:
        return
    partial = path + ".partial"
    have = os.path.getsize(partial) if os.path.exists(partial) else 0
    if have > size:
        have = 0
    if have < size:
        request = urllib.request.Request(url, headers={"Range": f"bytes={have}-"} if have else {})
        with urllib.request.urlopen(request, timeout=60) as answer, open(partial, "ab" if answer.status == 206 else "wb") as out:
            while block := answer.read(1 << 20):
                out.write(block)
    digest = hashlib.sha256()
    with open(partial, "rb") as f:
        while block := f.read(1 << 20):
            digest.update(block)
    if digest.hexdigest() != sha256:
        if os.path.getsize(partial) >= size:
            os.remove(partial)  # complete and wrong: start again next time
        raise OSError(f"{os.path.basename(path)} did not arrive complete")
    os.replace(partial, path)


def _english_only(joiner: bytes, tokens: str) -> bytes:
    """The joiner with a very low score for every piece of text with other letters.

    The model knows 25 languages and has no switch for one: "stop" came back as "Стоп".
    """
    import numpy as np

    end = ULTRA_BIAS_AT + 4 * ULTRA_BIAS_LEN
    bias = np.frombuffer(joiner[ULTRA_BIAS_AT:end], "<f4").copy()
    for line in tokens.splitlines():
        piece, _, number = line.rpartition(" ")
        if any(ord(c) > 127 and c not in "▁’" for c in piece):
            bias[int(number)] = -1000
    return joiner[:ULTRA_BIAS_AT] + bias.tobytes() + joiner[end:]


def _fetch_ultra() -> str:
    folder = _ultra_dir()
    os.makedirs(folder, exist_ok=True)
    for name, (size, sha256) in ULTRA_FILES.items():
        _fetch_file(ULTRA_SOURCE + name, os.path.join(folder, name), size, sha256)
    with open(os.path.join(folder, "joiner.int8.onnx"), "rb") as f:
        joiner = f.read()
    with open(os.path.join(folder, "tokens.txt"), encoding="utf-8") as f:
        joiner = _english_only(joiner, f.read())
    made = os.path.join(folder, ULTRA_JOINER)
    with open(made + ".partial", "wb") as f:
        f.write(joiner)
    os.replace(made + ".partial", made)  # the last file: with it the model is complete
    return folder


class Ultra:
    """Parakeet Ultra: samples in, text out."""

    # Longer sound is read in parts, cut where it is quiet: time and memory grow with the length of a part.
    LONGEST = 20 * RATE

    def __init__(self, folder: str):
        for name in [*ULTRA_FILES, ULTRA_JOINER]:
            if not os.path.exists(os.path.join(folder, name)):
                raise FileNotFoundError(f"{name} is not downloaded")
        import numpy
        import sherpa_onnx

        # Four threads read a command in 0.17 s, one in 0.42 s (4 cores, Linux). Never more than half of the processor.
        threads = max(1, min(4, (os.cpu_count() or 2) // 2))
        self._np = numpy
        self._engine = sherpa_onnx.OfflineRecognizer.from_transducer(
            encoder=os.path.join(folder, "encoder.int4.onnx"), decoder=os.path.join(folder, "decoder.int8.onnx"),
            joiner=os.path.join(folder, ULTRA_JOINER), tokens=os.path.join(folder, "tokens.txt"),
            num_threads=threads, model_type="nemo_transducer")
        self.read([0.0] * RATE)  # the first reading is slow; not the first command

    def cut(self, sound) -> int:
        """Where to end a part: the quietest tenth of a second in the last third of the longest part."""
        step = RATE // 10
        first = self.LONGEST * 2 // 3
        parts = sound[first:self.LONGEST][: (self.LONGEST - first) // step * step].reshape(-1, step)
        return first + int((parts**2).sum(axis=1).argmin()) * step + step // 2

    def read(self, samples, rate: int = RATE) -> str:
        sound = self._np.asarray(samples, dtype="float32")
        texts = []
        while rate == RATE and len(sound) > self.LONGEST:
            at = self.cut(sound)
            texts.append(self._read_part(sound[:at], rate))
            sound = sound[at:]
        texts.append(self._read_part(sound, rate))
        return " ".join(t for t in texts if t)

    def _read_part(self, sound, rate: int) -> str:
        if not sound.any():
            return ""  # a muted microphone; it came back as "OH"
        stream = self._engine.create_stream()
        # Without half a second of silence behind it, one recording in five came back with other words, and a very short one
        # is an error.
        stream.accept_waveform(rate, self._np.concatenate([sound, self._np.zeros(rate // 2, dtype="float32")]))
        self._engine.decode_stream(stream)
        return stream.result.text.strip()


class UltraCommand:
    """A command that is still being spoken. Ultra cannot go on from what it read, so it reads once, at the end."""

    def __init__(self, engine: Ultra):
        self._ultra = engine
        self._samples: list[float] = []

    def add_audio(self, samples, _rate: int) -> None:
        self._samples.extend(samples)

    def text(self) -> str:
        return self._ultra.read(self._samples)

    def close(self) -> None:
        self._samples = []


class UltraCaption:
    """Live captions: read what was said so far again and again. The text of a full part is kept and not read again."""

    NEW = RATE * 6 // 10
    LOUD = 0.02

    def __init__(self, engine: Ultra):
        self._ultra = engine
        self._samples: list[float] = []
        self._kept: list[str] = []
        self._new = 0
        self._spoke = False

    def add(self, samples) -> None:
        self._samples.extend(samples)
        self._new += len(samples)
        self._spoke = self._spoke or any(abs(s) > self.LOUD for s in samples)

    def due(self) -> bool:
        return self._spoke and self._new >= self.NEW

    def text(self) -> str:
        self._new, self._spoke = 0, False
        if len(self._samples) > Ultra.LONGEST:
            at = self._ultra.cut(self._ultra._np.asarray(self._samples, dtype="float32"))
            self._kept.append(self._ultra.read(self._samples[:at]))
            del self._samples[:at]
        return " ".join(t for t in [*self._kept, self._ultra.read(self._samples)] if t)


_ultra: Ultra | None = None

# ─── Model Loading ─────────────────────────────────────────────────────────

_transcriber = None
_model_path = None
_model_arch = None
_model_arch_name = MODEL_ARCH_NAME


def _fetch_model():
    """The files of the model that MOONSHINE_MODEL names, downloaded if needed: (path, architecture).

    The architecture must be passed on and the returned one used. Without it the package answers with its own default,
    medium, and until 2026-12-23 that was loaded under whatever name the setting had.
    """
    from moonshine_voice import ModelArch, get_model_for_language

    name = DEFAULT_MODEL if MODEL_ARCH_NAME == ULTRA else MODEL_ARCH_NAME
    wanted = getattr(ModelArch, name.strip().upper(), None)
    if wanted is None:
        log.warning("Unknown MOONSHINE_MODEL='%s', using %s", MODEL_ARCH_NAME, DEFAULT_MODEL)
        wanted = getattr(ModelArch, DEFAULT_MODEL.upper())
    return get_model_for_language(LANGUAGE, wanted)


def _load_model():
    """Load the Moonshine model. Called eagerly at startup."""
    global _transcriber, _model_path, _model_arch, _model_arch_name, _ultra

    if MODEL_ARCH_NAME == ULTRA:
        started = time.monotonic()
        try:
            _ultra = Ultra(_ultra_dir())
            log.info("parakeet ultra loaded in %.1fs", time.monotonic() - started)
            return
        except Exception as e:  # not downloaded, or the package is missing: the other engine is better than none
            log.warning("parakeet ultra is not available (%s), using moonshine %s", e, DEFAULT_MODEL)

    from moonshine_voice import ModelArch, Transcriber, get_model_for_language

    log.info("loading moonshine model=%s language=%s", DEFAULT_MODEL if MODEL_ARCH_NAME == ULTRA else MODEL_ARCH_NAME, LANGUAGE)
    _load_start = time.monotonic()

    try:
        model_path, arch = _fetch_model()
    except Exception as e:
        # Another size was chosen and cannot be downloaded now. The default is often on the disk already, and a speech
        # engine of the wrong size is better than none.
        log.warning("model %s is not available (%s), trying %s", MODEL_ARCH_NAME, e, DEFAULT_MODEL)
        model_path, arch = get_model_for_language(LANGUAGE, getattr(ModelArch, DEFAULT_MODEL.upper()))

    _transcriber = Transcriber(model_path=model_path, model_arch=arch)
    _teach_names(_transcriber)
    _model_path = model_path
    _model_arch = arch
    _model_arch_name = arch.name.lower()

    log.info("moonshine %s loaded in %.1fs from %s", _model_arch_name, time.monotonic() - _load_start, model_path)


def _get_transcriber():
    """Get the loaded transcriber instance."""
    if _transcriber is None:
        _load_model()
    return _transcriber


# Names the engine would otherwise write as everyday words: "track Claude" came back as "track clod" and "Codex" as
# "codec" (80 spoken commands, 2026-12-26). They only tip the balance; an ordinary "cloud" stays "cloud".
KEY_TERMS = ["Claude", "Codex", "Antigravity", "Gemini", "NEXUS", "WhatsApp", "GitHub", "CodeRabbit", "Spotify"]


def _teach_names(transcriber) -> None:
    try:
        transcriber.set_keyterms(KEY_TERMS)
    except Exception as e:  # an older package, or a model that cannot: speech works without it
        log.warning("key terms are not used (%s)", e)


def _read(samples, rate: int) -> str:
    """The text of a whole recording."""
    if _ultra is not None:
        return _ultra.read(samples, rate)
    transcript = _get_transcriber().transcribe_without_streaming(audio_data=samples, sample_rate=rate)
    return " ".join(line.text for line in transcript.lines).strip()


# One reading at a time. The engine cannot do two at once: with two or three of the same eight recordings read together, 2
# to 6 of them came back with other words or none (docs/changes/306). That is what live captions did to a command. The work
# runs in a thread, so /health still answers and nobody takes a busy engine for a dead one.
_engine = asyncio.Lock()


async def _alone(work, *args):
    async with _engine:
        return await asyncio.to_thread(work, *args)


# ─── Endpoints ─────────────────────────────────────────────────────────────


@app.get("/health")
async def health() -> JSONResponse:
    return JSONResponse({
        "ok": True,
        "model": "parakeet-ultra" if _ultra is not None else f"moonshine-{_model_arch_name}",
        "language": LANGUAGE,
        "engine": "sherpa-onnx" if _ultra is not None else "moonshine-voice (ONNX Runtime)",
        "model_loaded": _ultra is not None or _transcriber is not None,
    })


@app.post("/transcribe")
async def transcribe(audio: UploadFile = File(...)) -> JSONResponse:
    """Transcribe raw audio bytes. Returns {"text": "transcript"}.

    Accepts WAV (16kHz, mono, 16-bit PCM) or raw 16-bit LE mono PCM.
    """
    audio_bytes = await audio.read()
    if not audio_bytes:
        return JSONResponse({"text": ""}, status_code=400)

    # Check if the bytes start with a RIFF/WAV header. If not, assume raw
    # 16-bit LE mono PCM at 16kHz and wrap it in a WAV header.
    is_wav = len(audio_bytes) >= 12 and audio_bytes[:4] == b"RIFF" and audio_bytes[8:12] == b"WAVE"
    if not is_wav:
        sample_rate = 16000
        num_channels = 1
        bits_per_sample = 16
        data_len = len(audio_bytes)
        header = struct.pack(
            "<4sI4s4sIHHIIHH4sI",
            b"RIFF",
            36 + data_len,
            b"WAVE",
            b"fmt ",
            16,  # fmt chunk size
            1,   # PCM
            num_channels,
            sample_rate,
            sample_rate * num_channels * bits_per_sample // 8,  # byte rate
            num_channels * bits_per_sample // 8,  # block align
            bits_per_sample,
            b"data",
            data_len,
        )
        audio_bytes = header + audio_bytes
        log.info("wrapped raw PCM (%d bytes) in WAV header", data_len)

    # Parse WAV to extract raw float samples for Moonshine
    try:
        audio_data, sample_rate = _wav_to_float_samples(audio_bytes)
    except Exception as e:
        log.error("WAV parsing failed: %s", e)
        return JSONResponse({"text": "", "error": str(e)}, status_code=500)

    if len(audio_data) == 0:
        return JSONResponse({"text": ""})

    _transcribe_start = time.monotonic()
    try:
        text = await _alone(_read, audio_data, sample_rate)
    except Exception as e:
        log.error("transcription failed: %s", e)
        return JSONResponse({"text": "", "error": str(e)}, status_code=500)

    _elapsed = time.monotonic() - _transcribe_start
    log.info(
        "transcribed %d samples → %d chars in %.2fs: '%s'",
        len(audio_data), len(text), _elapsed, text,
    )
    return JSONResponse({"text": text})


# The command that is being spoken now: (turn, stream, samples received). One at a time, like the microphone.
_heard: tuple[int, object, int] | None = None
# Moonshine needs silence after the words, or the last one is lost ("have left" came back as "have").
_LISTEN_CLOSING = [0.0] * 8000


def _forget_heard() -> None:
    global _heard
    if _heard is not None:
        _heard[1].close()
        _heard = None


@app.post("/listen")
async def listen(request: Request, turn: int, at: int, last: bool = False) -> JSONResponse:
    """Read a command while it is still being spoken.

    The body is the next piece of raw 16-bit LE mono PCM @ 16kHz; `at` is how many samples of this turn were sent
    before it. The engine keeps what it has already worked out, so the piece that carries `last` only has the rest to
    do, and its answer is {"text": ...} for the whole turn. 409: this turn is not known here (the engine was restarted,
    a piece got lost); the caller then sends the whole recording to /transcribe.
    """
    body = await request.body()
    if len(body) % 2:
        return JSONResponse({"error": "not 16-bit audio"}, status_code=400)
    return JSONResponse(**await _alone(_listen, body, turn, at, last))


def _listen(body: bytes, turn: int, at: int, last: bool) -> dict:
    """The work of /listen: one call at a time (`_alone`), because it closes the stream of an earlier turn."""
    global _heard
    if at == 0:
        _forget_heard()
        if _ultra is not None:
            stream_handle = UltraCommand(_ultra)
        else:
            stream_handle = _get_transcriber().create_stream(update_interval=1e9)  # reads only when told to, below
            stream_handle.start()
        _heard = (turn, stream_handle, 0)
    if _heard is None or _heard[0] != turn or _heard[2] != at:
        return dict(content={"error": "unknown turn"}, status_code=409)
    stream_handle = _heard[1]
    samples = [s / 32768.0 for s in array.array("h", body)]
    started = time.monotonic()
    try:
        stream_handle.add_audio(samples, 16000)
        if last and _ultra is None:
            stream_handle.add_audio(_LISTEN_CLOSING, 16000)
        if _ultra is not None:
            text = stream_handle.text() if last else ""
        else:
            transcript = stream_handle.update_transcription(stream_handle._transcriber.MOONSHINE_FLAG_FORCE_UPDATE)
            text = " ".join(line.text for line in transcript.lines).strip()
    except Exception as e:
        log.error("listen: failed: %s", e)
        _forget_heard()
        return dict(content={"error": str(e)}, status_code=500)
    _heard = (turn, stream_handle, at + len(samples))
    if not last:
        return dict(content={"ok": True})
    log.info("listen: %d samples, the last %d read in %.2fs", _heard[2], len(samples), time.monotonic() - started)
    _forget_heard()
    return dict(content={"text": text})


@app.websocket("/stream")
async def stream(websocket: WebSocket) -> None:
    """Live partial-transcript stream (plan Phase 4 — additive, best-effort).

    Runs ENTIRELY PARALLEL to /transcribe: this is for the on-screen live
    caption only (the user's own words growing while they still talk) and
    never feeds intent parsing/NLU/brain — that stays the batch /transcribe
    path, untouched. A dropped or failed connection here must never affect
    command execution; the Rust client treats every error as a silent no-op.

    Protocol: client sends raw 16-bit LE mono PCM @ 16kHz binary frames
    (same convention as /transcribe's raw-PCM branch); server pushes
    {"text": "<growing line>"} whenever Moonshine's LineTextChanged fires
    (the full current line, not a delta — Moonshine's own semantics).
    A text frame {"cmd": "stop"} or a client disconnect ends the stream.

    Uses a FRESH `Stream` per connection (one per NEXUS turn) off the
    existing global transcriber (reuses the already-loaded model — never
    loads a second one), so no text state bleeds between turns.
    """
    await websocket.accept()
    if _ultra is not None:
        await _ultra_captions(websocket, UltraCaption(_ultra))
        return
    stream_handle = await _alone(lambda: _get_transcriber().create_stream())
    pending_texts: list[str] = []
    # Moonshine reports ONE line at a time and starts a new line after a pause. A caption that showed only the current
    # line would drop everything said before the pause, so keep every line (by id, in order) and send them all joined:
    # the text only ever grows.
    lines_by_id: dict[int, str] = {}

    def _running_text() -> str:
        return " ".join(t for _, t in sorted(lines_by_id.items()) if t).strip()

    def _on_event(event) -> None:
        from moonshine_voice import LineTextChanged
        if isinstance(event, LineTextChanged):
            lines_by_id[event.line.line_id] = (event.line.text or "").strip()
            pending_texts.append(_running_text())

    stream_handle.add_listener(_on_event)
    await _alone(stream_handle.start)
    log.info("stream: client connected")
    waiting: list[float] = []  # sound that came while the engine read a command: the caption takes it later
    try:
        while True:
            message = await websocket.receive()
            if message.get("type") == "websocket.disconnect":
                break
            audio_bytes = message.get("bytes")
            if audio_bytes:
                try:
                    samples = array.array("h", audio_bytes)
                    waiting.extend(s / 32768.0 for s in samples)
                    if not _engine.locked():
                        now, waiting = waiting, []
                        await _alone(stream_handle.add_audio, now, 16000)
                except Exception as e:
                    log.warning("stream: add_audio failed — %s", e)
                for text in pending_texts:
                    await websocket.send_json({"text": text})
                pending_texts.clear()
                continue
            text_msg = message.get("text")
            if text_msg:
                try:
                    payload = json.loads(text_msg)
                except Exception:
                    payload = {}
                if payload.get("cmd") == "stop":
                    break
    except WebSocketDisconnect:
        log.info("stream: client disconnected")
    except Exception as e:
        log.warning("stream: unexpected error — %s", e)
    finally:
        try:
            # stop() transcribes whatever audio is left and fires the final
            # LineTextChanged/LineCompleted events into pending_texts via
            # _on_event — without flushing those here, the LAST (often most
            # complete) partial would be silently dropped.
            if waiting:
                await _alone(stream_handle.add_audio, waiting, 16000)
            await _alone(stream_handle.stop)
        except Exception:
            pass
        try:
            for text in pending_texts:
                await websocket.send_json({"text": text})
        except Exception:
            pass
        try:
            await websocket.close()
        except Exception:
            pass
        log.info("stream: closed")


async def _ultra_captions(websocket: WebSocket, caption: UltraCaption) -> None:
    """/stream with Parakeet Ultra. Nothing is read at the end: the command itself is being read then."""
    shown = ""
    try:
        while True:
            message = await websocket.receive()
            if message.get("type") == "websocket.disconnect":
                return
            if message.get("text"):
                if json.loads(message["text"]).get("cmd") == "stop":
                    break
                continue
            caption.add([s / 32768.0 for s in array.array("h", message.get("bytes") or b"")])
            if caption.due() and not _engine.locked():
                text = await _alone(caption.text)
                if text and text != shown:
                    shown = text
                    await websocket.send_json({"text": text})
        await websocket.close()
    except WebSocketDisconnect:
        pass
    except Exception as e:
        log.warning("stream: unexpected error — %s", e)


def _wav_to_float_samples(wav_bytes: bytes):
    """Parse WAV bytes and return (float_samples, sample_rate).

    Converts 16-bit signed PCM to float32 in range [-1.0, 1.0].
    """
    wf = wave.open(io.BytesIO(wav_bytes), "rb")
    sample_rate = wf.getframerate()
    n_channels = wf.getnchannels()
    sample_width = wf.getsampwidth()
    n_frames = wf.getnframes()
    raw = wf.readframes(n_frames)
    wf.close()

    if sample_width == 2:
        # 16-bit signed PCM → float32
        import array
        samples = array.array("h", raw)
        if n_channels > 1:
            # Downmix to mono by averaging channels
            mono = []
            for i in range(0, len(samples), n_channels):
                chunk = samples[i:i + n_channels]
                mono.append(sum(chunk) // n_channels)
            samples = array.array("h", mono)
        float_samples = [s / 32768.0 for s in samples]
    elif sample_width == 4:
        # 32-bit signed PCM → float32
        import array
        samples = array.array("i", raw)
        if n_channels > 1:
            mono = []
            for i in range(0, len(samples), n_channels):
                chunk = samples[i:i + n_channels]
                mono.append(sum(chunk) // n_channels)
            samples = array.array("i", mono)
        float_samples = [s / 2147483648.0 for s in samples]
    else:
        raise ValueError(f"Unsupported sample width: {sample_width} bytes")

    return float_samples, sample_rate


# ─── Startup ───────────────────────────────────────────────────────────────


@app.on_event("startup")
async def _startup():
    """Eagerly load the model at startup so the first transcription is fast."""
    _load_model()


if __name__ == "__main__":
    if "--prefetch" in sys.argv:
        # Download the model files into the cache and exit (no server, no model in memory). NEXUS runs this in the
        # background from the Command Hub so the first spoken command never waits for a 250 MB download.
        if MODEL_ARCH_NAME == ULTRA:
            import sherpa_onnx  # noqa: F401  without the package the files are of no use
            _p = _fetch_ultra()
        else:
            _p, _a = _fetch_model()
        print("READY", _p, flush=True)
        sys.exit(0)
    import uvicorn
    port = int(os.environ.get("NEXUS_STT_PORT", "39217"))
    # NEXUS keeps its connection for 90 s. With the usual 5 s it was closed here first: the first try of nearly every command
    # failed, and NEXUS slept 300 ms before the next one (docs/changes/286).
    uvicorn.run(app, host="127.0.0.1", port=port, log_level="warning", timeout_keep_alive=120)
