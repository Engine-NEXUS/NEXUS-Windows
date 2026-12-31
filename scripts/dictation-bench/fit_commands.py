"""Which known command fits the SOUND best? A test, not part of NEXUS (docs/changes/306).

    python -I fit_commands.py --model DIR/pk110 --known known.txt --manifest clips.jsonl --data DIR --ids ids.txt --out fit.jsonl

The 110M Parakeet has a CTC output: for each 80 ms the probability of every piece of text. From that comes how well ANY
sentence fits the recording, not only the one the engine would write. For each clip the 60 known commands that look most
like what was written are measured. Written out: what the engine wrote, the best known command, how much worse it fits
than the engine's own words (0 is as good), and how far behind the next different command is.
"""
import argparse
import json
import re
import time

import numpy as np


def known(path):
    """One command a line; `{a|b}` stands for one of them, `{}` in front of a word list is not needed."""
    out = []
    for line in open(path):
        part = [""]
        for piece in re.split(r"(\{[^}]*\})", line.strip()):
            choices = piece[1:-1].split("|") if piece.startswith("{") else [piece]
            part = [p + c for p in part for c in choices]
        out += [" ".join(p.split()) for p in part if p.strip()]
    return list(dict.fromkeys(out))


class Fit:
    def __init__(self, vocab):
        self.pieces, self.blank = {}, None
        for line in open(vocab, encoding="utf-8"):
            p, i = line.rstrip("\n").rsplit(" ", 1)
            if p == "<blk>":
                self.blank = int(i)
            elif not p.startswith("<"):
                self.pieces.setdefault(p.lower(), []).append(int(i))
        self.stops = [i for p in ".,?!" for i in self.pieces.get(p, [])]
        self.longest = max(map(len, self.pieces))
        self.cache = {}

    def edges(self, text):
        if text not in self.cache:
            t = "▁" + text.replace(" ", "▁")
            self.cache[text] = (len(t), [(a, b, i) for a in range(len(t)) for b in range(a + 1, min(len(t), a + self.longest) + 1) for i in self.pieces.get(t[a:b], [])],
                                [j for j in range(1, len(t) + 1) if j == len(t) or t[j] == "▁"])
        return self.cache[text]

    def score(self, lp, texts):
        """The best path through each text: all ways to cut it into pieces, any case, a full stop or comma between words."""
        n, ed, stops, ends = 0, [], [], []
        for t in texts:
            size, e, s = self.edges(t)
            ed += [(n + a, n + b, i) for a, b, i in e]
            stops += [n + j for j in s]
            ends.append(n + size)
            n += size + 1
        ed = np.array(sorted(ed, key=lambda e: e[1]))
        a, b, tok = ed.T
        first = np.flatnonzero(np.r_[True, b[1:] != b[:-1]])
        at = b[first]
        B = np.full(n, -1e9)
        B[[0] + [e + 1 for e in ends[:-1]]] = 0
        E, reach = np.full(len(ed), -1e9), np.full(n, -1e9)
        silent = np.zeros(n, bool)
        silent[stops] = True
        for row in lp:
            into = np.maximum(B, reach)
            E = row[tok] + np.maximum(E, into[a])
            B = np.where(silent, max(row[self.blank], row[self.stops].max()), row[self.blank]) + into
            reach = np.full(n, -1e9)
            reach[at] = np.maximum.reduceat(E, first)
        return np.maximum(B, reach)[ends]


def main():
    a = argparse.ArgumentParser()
    for k in ("--model", "--known", "--manifest", "--data", "--ids", "--out"):
        a.add_argument(k, required=True)
    a = a.parse_args()
    import onnx_asr
    import onnxruntime as ort
    from rapidfuzz import fuzz, process
    o = ort.SessionOptions()
    o.intra_op_num_threads = 1
    m = onnx_asr.load_model("nemo-conformer-ctc", a.model, quantization="int8", sess_options=o).asr
    fit, texts = Fit(f"{a.model}/vocab.txt"), known(a.known)
    print(len(texts), "known commands")
    ids = set(open(a.ids).read().split())
    vocab = {i: p for p, i in ((lambda x: (x[0], int(x[1])))(l.rstrip("\n").rsplit(" ", 1)) for l in open(f"{a.model}/vocab.txt", encoding="utf-8"))}
    ms = []
    with open(a.out, "w") as out:
        for r in map(json.loads, open(a.manifest)):
            if r["id"] not in ids:
                continue
            x = np.fromfile(f"{a.data}/{r['file']}", "<i2", r["n"], offset=2 * r["at"]).astype("float32") / 32768
            f, n = m._preprocessor(x[None], np.array([len(x)]))
            lp = m._model.run(["logprobs"], {"audio_signal": f, "length": n})[0][0].astype("float64")
            t0 = time.time()
            best = lp.argmax(1)
            wrote = "".join(vocab[i] for k, i in enumerate(best) if i != fit.blank and (k == 0 or best[k - 1] != i)).replace("▁", " ").strip()
            plain = " ".join(re.sub(r"[^a-z0-9' ]+", " ", wrote.lower()).split())
            near = [c for c, _, _ in process.extract(plain, texts, scorer=fuzz.ratio, limit=60)]
            s = fit.score(lp, near)
            k = int(s.argmax())
            rest = np.delete(s, k)
            out.write(json.dumps(dict(id=r["id"], wrote=wrote, known=near[k], worse=round(float(lp.max(1).sum() - s[k]), 2), next=round(float(s[k] - rest.max()), 2), frames=len(lp))) + "\n")
            out.flush()
            ms.append(1000 * (time.time() - t0))
    print(len(ms), "clips, choosing took", round(float(np.median(ms))), "ms")


if __name__ == "__main__":
    main()
