"""Run one speech engine over a manifest of clips and write what it heard (docs/changes/306).

    python -I engines.py ENGINE --models DIR --manifest clips.jsonl --data DIR --out heard.jsonl
                         [--ids ids.txt] [--part 0/4] [--threads 1] [--limit N] [--ending clean]

A manifest line: {"id", "text", "file" (raw 16-bit mono 16 kHz), "at" (first sample), "n" (samples), ...}. A line that is
in the output already is skipped, so a stopped run goes on. Models are not part of NEXUS; see the change note for where
each came from and its licence. `ms` is the time for the whole clip after its end, on this machine.
"""
import argparse
import json
import os
import time

ENGINES = {}


def engine(name):
    def put(f):
        ENGINES[name] = f
        return f
    return put


def _sherpa_offline(d, threads, bits=8, **kw):
    import sherpa_onnx as so
    r = so.OfflineRecognizer.from_transducer(
        encoder=f"{d}/encoder.int{bits}.onnx", decoder=f"{d}/decoder.int8.onnx", joiner=f"{d}/joiner.int8.onnx",
        tokens=f"{d}/tokens.txt", num_threads=threads, model_type="nemo_transducer", **kw)
    return _offline(r)


def _offline(r):
    def hear(x):
        s = r.create_stream()
        s.accept_waveform(16000, x)
        r.decode_stream(s)
        return s.result.text
    return hear


@engine("parakeet-v2")
def _(m, t): return _sherpa_offline(f"{m}/pk2", t)


@engine("parakeet-v3")
def _(m, t): return _sherpa_offline(f"{m}/pk3", t)


@engine("parakeet-unified")
def _(m, t): return _sherpa_offline(f"{m}/pkuni", t)


@engine("parakeet-v2-int4")  # made by shrink_parakeet.py
def _(m, t): return _sherpa_offline(f"{m}/pk2int4x", t, 4)


@engine("parakeet-ultra-int4")
def _(m, t): return _sherpa_offline(f"{m}/pkultra4", t, 4)


@engine("parakeet-redux-int4")
def _(m, t): return _sherpa_offline(f"{m}/pkredux4", t, 4)


# the same two, writing English letters only (only_english.py)
@engine("parakeet-ultra-english")
def _(m, t): return _sherpa_offline(f"{m}/pkultra4en", t, 4)


@engine("parakeet-redux-english")
def _(m, t): return _sherpa_offline(f"{m}/pkredux4en", t, 4)


# the commands and the apps are more likely than other words: a list (data/hotwords.txt, made from sayings.rs and the apps of
# heard_commands.rs, never from the clips) and a search with four paths
def _with_list(score):
    def make(m, t):
        return _sherpa_offline(f"{m}/pkultra4en", t, 4, decoding_method="modified_beam_search", max_active_paths=4, modeling_unit="bpe",
                               bpe_vocab=f"{m}/pkredux4/bpe.vocab", hotwords_file=f"{m}/../data/hotwords.txt", hotwords_score=score)
    return make


for _score in (0.0, 1.0, 2.0):
    ENGINES[f"parakeet-ultra-list{_score:.0f}"] = _with_list(_score)


@engine("parakeet-redux-int2")
def _(m, t): return _sherpa_offline(f"{m}/pkredux2", t, 2)


@engine("parakeet-110m")
def _(m, t):
    import onnx_asr
    import onnxruntime as ort
    o = ort.SessionOptions()
    o.intra_op_num_threads = t
    r = onnx_asr.load_model("nemo-conformer-tdt", f"{m}/pk110", quantization="int8", sess_options=o)
    return lambda x: r.recognize(x, sample_rate=16000)


@engine("moonshine-base-v2")
def _(m, t):
    import sherpa_onnx as so
    d = f"{m}/moonbase2"
    return _offline(so.OfflineRecognizer.from_moonshine_v2(
        encoder=f"{d}/encoder_model.ort", decoder=f"{d}/decoder_model_merged.ort", tokens=f"{d}/tokens.txt", num_threads=t))


@engine("whisper-small")
def _(m, t):
    import sherpa_onnx as so
    d = f"{m}/whisper-small-en"
    return _offline(so.OfflineRecognizer.from_whisper(
        encoder=f"{d}/small.en-encoder.int8.onnx", decoder=f"{d}/small.en-decoder.int8.onnx",
        tokens=f"{d}/small.en-tokens.txt", num_threads=t, tail_paddings=300))


def _online(d, enc, dec, joi, t):
    import numpy as np
    import sherpa_onnx as so
    r = so.OnlineRecognizer.from_transducer(tokens=f"{d}/tokens.txt", encoder=f"{d}/{enc}", decoder=f"{d}/{dec}",
                                            joiner=f"{d}/{joi}", num_threads=t, decoding_method="modified_beam_search")

    def hear(x):
        s = r.create_stream()
        s.accept_waveform(16000, x)
        s.accept_waveform(16000, np.zeros(16000, "float32"))
        s.input_finished()
        while r.is_ready(s):
            r.decode_stream(s)
        return r.get_result(s)
    return hear


@engine("zipformer-indian")
def _(m, t):
    e = "-epoch-10-avg-5-chunk-64-left-256.int8.onnx"
    return _online(f"{m}/zip-indian", "encoder" + e, "decoder" + e, "joiner" + e, t)


@engine("zipformer-kroko")
def _(m, t): return _online(f"{m}/kroko", "encoder.onnx", "decoder.onnx", "joiner.onnx", t)


def _moonshine(path, arch, t):
    # as server/stt_server.py starts it: one thread, the same key terms
    os.environ["MOONSHINE_ORT_SINGLE_THREAD"] = "1" if t == 1 else "0"
    from moonshine_voice import ModelArch, Transcriber
    r = Transcriber(model_path=path, model_arch=getattr(ModelArch, arch))
    r.set_keyterms(["Claude", "Codex", "Antigravity", "Gemini", "NEXUS", "WhatsApp", "GitHub", "CodeRabbit", "Spotify"])
    return lambda x: " ".join(line.text for line in r.transcribe_without_streaming(x.tolist(), 16000).lines).strip()


# The newest files of the official mirror that moonshine-voice 0.1.6 can read; 26_11_07 needs a newer package.
SET = os.getenv("MOONSHINE_FILES", "quantized_26_08_21")


@engine("moonshine-small")
def _(m, t): return _moonshine(f"{m}/moonshine-assets/model/small-streaming-en/{SET}", "SMALL_STREAMING", t)


@engine("moonshine-medium")
def _(m, t): return _moonshine(f"{m}/moonshine-assets/model/medium-streaming-en/{SET}", "MEDIUM_STREAMING", t)


@engine("earlybird")
def _(m, t):
    import sys
    import torch
    torch.set_num_threads(t)
    sys.path.insert(0, f"{m}/earlybird")
    from earlybird import Earlybird
    e = Earlybird.from_pretrained(f"{m}/earlybird")
    return lambda x: e.transcribe(x)


def main():
    a = argparse.ArgumentParser()
    a.add_argument("engine", choices=sorted(ENGINES))
    for k in ("--models", "--manifest", "--data", "--out"):
        a.add_argument(k, required=True)
    a.add_argument("--ids")
    a.add_argument("--part", default="0/1")
    a.add_argument("--threads", type=int, default=1)
    a.add_argument("--limit", type=int, default=0)
    a.add_argument("--ending", choices=["none", "clean"], default="clean", help="clean: half a second of silence behind the clip, as /listen adds")
    a = a.parse_args()
    import numpy as np
    rows = [json.loads(line) for line in open(a.manifest)]
    if a.ids:
        ids = set(open(a.ids).read().split())
        rows = [r for r in rows if r["id"] in ids]
    p, n = map(int, a.part.split("/"))
    rows = rows[p::n]
    if a.limit:
        rows = rows[: a.limit]
    done = {json.loads(line)["id"] for line in open(a.out)} if os.path.exists(a.out) else set()
    rows = [r for r in rows if r["id"] not in done]
    if not rows:
        return
    import resource
    import psutil
    before = psutil.Process().memory_info().rss
    hear = ENGINES[a.engine](a.models, a.threads)
    hear(np.zeros(16000, "float32"))
    with open(a.out, "a", buffering=1) as f:
        for r in rows:
            x = np.fromfile(f"{a.data}/{r['file']}", "<i2", r["n"], offset=2 * r["at"]).astype("float32") / 32768
            if a.ending == "clean":
                x = np.concatenate([x, np.zeros(8000, "float32")])
            t = time.perf_counter()
            try:
                text = hear(x)
            except Exception as e:  # one broken clip must not end a long run, but it counts as heard nothing
                text = ""
                print(r["id"], repr(e)[:200])
            f.write(json.dumps({"id": r["id"], "heard": text.strip(), "ms": round(1000 * (time.perf_counter() - t))}) + "\n")
    m = psutil.Process().memory_info()
    print(json.dumps({"engine": a.engine, "clips": len(rows), "rss_mb": round(m.rss / 1e6), "peak_mb": round(resource.getrusage(resource.RUSAGE_SELF).ru_maxrss / 1e3), "before_mb": round(before / 1e6)}))


if __name__ == "__main__":
    main()
