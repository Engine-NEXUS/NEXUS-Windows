"""Speak a list of commands with many computer voices, in a room with noise (docs/changes/306).

    python -I speak_commands.py --texts commands.txt --voices DIR --out DIR --part 0/4 --seed 306 [--noise real.pcm]

Voices: Piper (Indian, British, American and second-language speakers) and Kokoro (its Hindi voices reading English). The
Hindi, Telugu and Malayalam voices of Piper read English letters by the rules of their own language, which nobody
understands (70 % of the words wrong for every engine): they get the English sounds instead, each as the nearest sound of
their language (4 to 40 % wrong). The Nepali voices stay unclear even so and are left out.
Every fifth voice is held out. One third of the clips is nearly clean, one third has some room noise (12 to 22 dB), one third
much noise and an echo (5 to 12 dB). Writes {part}.pcm and {part}.jsonl in the form engines.py reads.
"""
import argparse
import glob
import hashlib
import json
import random

import numpy as np
import soxr


def digest(s):
    return int(hashlib.sha256(s.encode()).hexdigest()[:8], 16)


def voices(d):
    out = []
    for f in sorted(glob.glob(f"{d}/piper/**/*.onnx", recursive=True)):
        name = f.split("/")[-1].removesuffix("-medium.onnx")
        cfg = json.load(open(f + ".json"))
        n = cfg.get("num_speakers", 1)
        if name[:2] == "ne":
            continue
        ids = {v: k for k, v in cfg.get("speaker_id_map", {}).items()}
        for i in range(n):
            who = ids.get(i, str(i))
            indian = name[:2] in ("hi", "te", "ml") or who in ("p248", "p251", "p376", "RRBI", "TNI", "SVBI", "ASI")
            # an Indian voice speaks as often as six others
            out.append(dict(name=f"{name}/{who}", kind="piper", file=f, speaker=i if n > 1 else None, accent="indian" if indian else name[:5],
                            weight=6 if name == "en_GB-vctk" and indian or name == "en_US-l2arctic" and indian else 5 if indian else {"en_US-libritts_r": .15, "en_GB-vctk": .8, "en_US-l2arctic": 3}[name]))
    for v in "hf_alpha hf_beta hm_omega hm_psi".split():
        out.append(dict(name=f"kokoro/{v}", kind="kokoro", file=f"{d}/kokoro/voices/{v}.bin", accent="indian", weight=12))
    for v in "af_heart am_michael bf_emma bm_george".split():
        out.append(dict(name=f"kokoro/{v}", kind="kokoro", file=f"{d}/kokoro/voices/{v}.bin", accent="en_GB" if v[0] == "b" else "en_US", weight=2))
    return out


CANDS = {  # the English sound: the nearest sounds of an Indian language, the first one the voice knows
    "tʃ": "c", "dʒ": "ɟ", "eɪ": "eː", "əʊ": "oː", "aɪ": "aɪ|ai", "aʊ": "aʊ|au", "ɔɪ": "ɔɪ|oi", "ɪə": "ɪj|ij", "eə": "eː", "ʊə": "ʊə|ua", "ɜː": "əɾ|ar", "ɑː": "aː", "ɔː": "ɔː|oː", "iː": "iː", "uː": "uː",
    "ɹ": "r", "θ": "tʰ", "ð": "d", "t": "ʈ", "d": "ɖ", "w": "ʋ|v|w", "v": "ʋ|v|b", "ɒ": "ɔ|o", "æ": "ɛ|e", "ə": "ə|a", "ɐ": "ə|a", "ʌ": "ʌ|ə|a", "ɪ": "ɪ|i", "i": "i", "ʊ": "ʊ|u", "u": "u", "ɛ": "ɛ|e", "e": "e",
    "f": "f|pʰ", "z": "z|s", "ʒ": "ʒ|ɟ", "ʃ": "ʃ|ʂ", "ŋ": "ŋ|nɡ", "g": "ɡ", "ɡ": "ɡ", "a": "a", "o": "o", "ɾ": "ʈ", "l": "l", "r": "r",
}
# the sounds each language has (from espeak on ordinary sentences)
KNOWN = {"hi": ".abcdehijklmnoprstuzɔɖəɛɟɡɪɳɾʃʈʊʋʌʰˈˌː̃", "te": "abcehijklmnoprstuɖɟɡɭʂʈʋʰʲˈˌː", "ml": ".abcdehijklmnoprstuvɐɖəɟɡɨɭɳɾʂʈʰʲˈˌː"}


def indian(ipa, lang):
    known, out, i = KNOWN[lang] + " ", "", 0
    ipa = ipa.replace("r", "ɹ")
    while i < len(ipa):
        n = next((n for n in (2, 1) if ipa[i:i + n] in CANDS), 0)
        if n:
            out += next((c for c in CANDS[ipa[i:i + n]].split("|") if all(x in known for x in c)), "")
            i += n
        else:
            out += ipa[i] if ipa[i] in known else ""
            i += 1
    return out


def room(x, rng, noise):
    level = rng.randrange(3)
    x = x / max(1e-4, np.abs(x).max()) * rng.uniform(0.15, 0.7)
    lead = np.zeros(int(16000 * rng.uniform(0.05, 0.35)), "float32")
    x = np.concatenate([lead, x, np.zeros(int(16000 * rng.uniform(0.15, 0.35)), "float32")]).astype("float32")
    if level == 2:
        n = int(16000 * rng.uniform(0.15, 0.4))
        g = np.random.default_rng(rng.randrange(1 << 30))
        ir = g.standard_normal(n) * np.exp(-6.9 * np.arange(n) / n) * 0.12
        ir[0] = 1
        x = np.convolve(x, ir)[: len(x)].astype("float32")
    snr = {0: rng.uniform(28, 40), 1: rng.uniform(12, 22), 2: rng.uniform(5, 12)}[level]
    at = rng.randrange(0, len(noise) - len(x))
    if rng.random() < 0.5:  # other people talking
        b = noise[at:at + len(x)] + noise[(at + 1_600_000) % (len(noise) - len(x)):][:len(x)] + noise[(at + 4_800_000) % (len(noise) - len(x)):][:len(x)]
    else:  # a fan, traffic
        g = np.random.default_rng(rng.randrange(1 << 30)).standard_normal(len(x) + 400)
        b = np.convolve(g, np.exp(-np.arange(400) / rng.choice([3, 12, 60])), "same")[: len(x)]
    p = np.sqrt(np.mean(x[len(lead):] ** 2)) / max(1e-6, np.sqrt(np.mean(b ** 2)))
    x = x + b * p * 10 ** (-snr / 20)
    return x / max(1.0, np.abs(x).max() / 0.98), level, round(snr)


def main():
    a = argparse.ArgumentParser()
    for k in ("--texts", "--voices", "--out", "--noise"):
        a.add_argument(k, required=True)
    a.add_argument("--part", default="0/1")
    a.add_argument("--seed", type=int, default=306)
    a.add_argument("--set", default="tts")
    a = a.parse_args()
    all_voices = voices(a.voices)
    rng = random.Random(a.seed)
    texts = [t for t in open(a.texts).read().splitlines() if t]
    jobs = list(zip(range(len(texts)), texts, rng.choices(range(len(all_voices)), [v["weight"] for v in all_voices], k=len(texts))))
    p, n = map(int, a.part.split("/"))
    # whole models to one part, so that each is loaded once
    files = sorted({v["file"] if v["kind"] == "piper" else "kokoro" for v in all_voices})
    load = {f: sum(1 for j in jobs if (all_voices[j[2]]["file"] if all_voices[j[2]]["kind"] == "piper" else "kokoro") == f) * (1 if f != "kokoro" else 12) for f in files}
    parts = [[0, []] for _ in range(n)]
    for f in sorted(files, key=lambda f: -load[f]):
        q = min(parts, key=lambda q: q[0])
        q[0] += load[f]
        q[1].append(f)
    mine = parts[p][1]
    noise = np.fromfile(a.noise, "<i2").astype("float32") / 32768
    at = 0
    with open(f"{a.out}/{p}.pcm", "wb") as pcm, open(f"{a.out}/{p}.jsonl", "w") as man:
        for f in mine:
            say = piper(f) if f != "kokoro" else kokoro(a.voices)
            for i, text, v in jobs:
                v = all_voices[v]
                if (v["file"] if v["kind"] == "piper" else "kokoro") != f:
                    continue
                r = random.Random(a.seed * 1_000_003 + i)
                x = say(text, v, r)
                if len(x) < 3000:
                    continue
                x, level, snr = room(x, r, noise)
                x = (np.clip(x, -1, 1) * 32767).astype("<i2")
                pcm.write(x.tobytes())
                man.write(json.dumps(dict(id=f"{a.set}{i:05d}", set=a.set, spk=v["name"], accent=v["accent"], text=text, file=f"{a.out.rstrip('/').split('/')[-1]}/{p}.pcm",
                                          at=at, n=len(x), held=digest("voice" + v["name"]) % 5 == 0, noise=level, snr=snr)) + "\n")
                at += len(x)


def piper(f):
    import onnxruntime as ort
    from piper_tts import PiperVoice, SynthesisConfig
    from piper_tts.phonemize_espeak import EspeakPhonemizer
    english, lang = EspeakPhonemizer(), f.split("/")[-1][:2]
    voice = PiperVoice.load(f)
    o = ort.SessionOptions()
    o.intra_op_num_threads = 1
    voice.session = ort.InferenceSession(f, o)

    def say(text, v, r):
        c = SynthesisConfig(speaker_id=v["speaker"], length_scale=r.uniform(0.8, 1.2), noise_scale=0.667, noise_w_scale=0.8)
        if lang in KNOWN:
            ids = voice.phonemes_to_ids([p for s in english.phonemize("en-gb-x-rp", text) for p in indian("".join(s), lang) + " "])
            x = np.asarray(voice.phoneme_ids_to_audio(ids, c), "float32").squeeze()
        else:
            x = np.concatenate([c.audio_float_array for c in voice.synthesize(text, c)])
        return soxr.resample(x, voice.config.sample_rate, 16000)
    return say


def kokoro(d):
    import onnxruntime as ort
    from kokoro_onnx.tokenizer import Tokenizer
    tok = Tokenizer()
    o = ort.SessionOptions()
    o.intra_op_num_threads = 1
    s = ort.InferenceSession(f"{d}/kokoro/onnx/model_quantized.onnx", o)
    styles = {}

    def say(text, v, r):
        style = styles.setdefault(v["file"], np.fromfile(v["file"], "<f4").reshape(-1, 1, 256))
        ids = tok.tokenize(tok.phonemize(text, "en-gb" if v["accent"] != "en_US" else "en-us"))
        x = s.run(None, {"input_ids": np.array([[0, *ids, 0]], "int64"), "style": style[len(ids)], "speed": np.array([r.uniform(0.85, 1.15)], "float32")})[0]
        return soxr.resample(x.squeeze(), 24000, 16000)
    return say


if __name__ == "__main__":
    main()
