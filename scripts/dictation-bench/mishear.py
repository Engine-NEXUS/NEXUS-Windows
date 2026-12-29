"""Commands as text with the mistakes the engines really made (docs/changes/306).

    python -I mishear.py learn   --manifest a.jsonl,b.jsonl --heard dirA,dirB --engine NAME --out mistakes.json
    python -I mishear.py commands --mistakes mistakes.json --texts commands.txt --times 10 --seed 1 --out lines.tsv

`learn` lines up what was said with what was heard, word by word, and counts for each word and each pair of words what the
engine wrote instead. The held-out speakers are left out. `commands` changes each word as often as it went wrong there
and into what it was changed to there. A word that was never spoken gets the mistakes of the words that sound most like it
(same first and last letters, about the same length). The lines are what `heard_commands::measure` reads; what comes out
twice is one line with its count behind the `x`.

    python -I mishear.py tally --lines lines.tsv --judged out.tsv [--most 40]    how many are right, and the biggest faults
"""
import argparse
import collections
import json
import os
import random
import re
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from compare_engines import heard as read_heard  # noqa: E402


def words(t):
    return re.sub(r"[^a-z0-9' ]+", " ", t.lower().replace("’", "'")).split()


def line_up(a, b):
    """Runs of words of `a` with the words of `b` that stand for them."""
    n, m = len(a), len(b)
    d = [[0] * (m + 1) for _ in range(n + 1)]
    for i in range(n + 1):
        for j in range(m + 1):
            d[i][j] = i + j if not i or not j else min(d[i - 1][j] + 1, d[i][j - 1] + 1, d[i - 1][j - 1] + (a[i - 1] != b[j - 1]) * 1.1)
    out, i, j = [], n, m
    while i or j:
        if i and j and a[i - 1] == b[j - 1] and d[i][j] == d[i - 1][j - 1]:
            out.append((a[i - 1:i], b[j - 1:j]))
            i, j = i - 1, j - 1
            continue
        # a run of differing words is one mistake: "note pad" for "notepad"
        x, y = i, j
        while (i or j) and not (i and j and a[i - 1] == b[j - 1] and d[i][j] == d[i - 1][j - 1]):
            if i and j and d[i][j] == d[i - 1][j - 1] + 1.1:
                i, j = i - 1, j - 1
            elif i and d[i][j] == d[i - 1][j] + 1:
                i -= 1
            else:
                j -= 1
        out.append((a[i:x], b[j:y]))
    return out[::-1]


def learn(a):
    count, wrong, total, bad = collections.Counter(), collections.defaultdict(collections.Counter), 0, 0
    for man, folder in zip(a.manifest.split(","), a.heard.split(",")):
        rows = {r["id"]: r for r in map(json.loads, open(man)) if not r["held"]}
        for i, x in read_heard(folder)[a.engine].items():
            if i not in rows:
                continue
            said, got = words(rows[i]["text"]), words(x["heard"])
            total += len(said)
            if not got or abs(len(said) - len(got)) > 0.6 * len(said) + 1:
                continue  # nothing usable was heard: no mistake of a word
            for w, h in line_up(said, got):
                for one in w:
                    count[one] += 1
                if w != h:
                    bad += max(len(w), 1)
                    if w and len(w) <= 3 and len(h) <= 4:
                        wrong[" ".join(w)][" ".join(h)] += 1
    json.dump(dict(engine=a.engine, words=total, wrong_words=bad, count=count, wrong=wrong), open(a.out, "w"))
    print(a.engine, total, "words,", round(100 * bad / max(1, total), 1), "% changed,", len(wrong), "different things misheard")


def commands(a):
    m = json.load(open(a.mistakes))
    rng = random.Random(a.seed)
    count, wrong = m["count"], m["wrong"]
    rate = m["wrong_words"] / m["words"]
    kin = collections.defaultdict(list)
    for w, hs in wrong.items():
        if " " not in w and len(w) > 2:
            kin[w[0], w[-1]] += [(w, h) for h in hs]
    listed = {}

    def one(w):
        if w not in listed:
            hs = wrong.get(w, {})
            n = count.get(w, 0)
            if n >= 5:
                listed[w] = (sum(hs.values()) / n, list(hs), list(hs.values()))
            else:  # hardly ever spoken: as often as any word, into something like it
                near = [(h.replace(x, w) if x in h.split() else h) for x, h in kin.get((w[0], w[-1]), []) if abs(len(x) - len(w)) < 3]
                hs = list(hs) + near[:40]
                listed[w] = (rate * (1.5 if len(w) > 3 else 1), hs or [""], [1] * max(1, len(hs)))
        p, hs, ws = listed[w]
        return rng.choices(hs, ws)[0] if hs and rng.random() < p else w

    lines = collections.Counter()
    for text in (l.strip() for l in open(a.texts)):
        said = words(text)
        for _ in range(a.times):
            out, k = [], 0
            while k < len(said):
                pair = " ".join(said[k:k + 2])
                if k + 1 < len(said) and pair in wrong and rng.random() < sum(wrong[pair].values()) / max(5, min(count.get(x, 0) for x in said[k:k + 2])):
                    out.append(rng.choices(list(wrong[pair]), list(wrong[pair].values()))[0])
                    k += 2
                else:
                    out.append(one(said[k]))
                    k += 1
            got = " ".join(" ".join(out).split())
            lines[text, got if got != " ".join(said) else text] += 1
    with open(a.out, "w") as f:
        for i, ((text, got), n) in enumerate(sorted(lines.items())):
            f.write(f"{i}x{n}\t{text}\t{got}\n")
    print(sum(lines.values()), "commands,", len(lines), "different,", round(100 * sum(n for (t, g), n in lines.items() if t != g) / sum(lines.values()), 1), "% with a mistake")


def tally(a):
    marks, bad, faults = collections.Counter(), 0, collections.defaultdict(collections.Counter)
    for line, out in zip(open(a.lines), open(a.judged)):
        i, said, got = line.rstrip("\n").split("\t")
        o = out.rstrip("\n").split("\t")
        assert o[1] == i, "not the same lines"
        n = int(i.split("x")[1])
        marks[o[0]] += n
        if o[0] not in "=?":
            faults[o[0], o[2], o[4]][f"{said} | {got} | {o[5][:50]}"] += n
    total = sum(marks.values())
    print(total, "commands |", " | ".join(f"{k} {n} ({100 * n / total:.2f} %)" for k, n in marks.most_common()))
    for (m, want, was), c in sorted(faults.items(), key=lambda x: -sum(x[1].values()))[: a.most]:
        print(f"{m} {sum(c.values())} {want} -> {was}:", " ;; ".join(f"{k} ({n})" for k, n in c.most_common(4)))


if __name__ == "__main__":
    p = argparse.ArgumentParser()
    p.add_argument("what", choices=["learn", "commands", "tally"])
    for k in ("--manifest", "--heard", "--engine", "--out", "--mistakes", "--texts", "--lines", "--judged"):
        p.add_argument(k)
    p.add_argument("--times", type=int, default=10)
    p.add_argument("--seed", type=int, default=1)
    p.add_argument("--most", type=int, default=40)
    a = p.parse_args()
    {"learn": learn, "commands": commands, "tally": tally}[a.what](a)
