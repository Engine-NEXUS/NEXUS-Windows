"""Words wrong, commands right and time for each engine, from the output of engines.py (docs/changes/306).

    python -I compare_engines.py words   --manifest clips.jsonl --heard DIR [--held]
    python -I compare_engines.py lines   --manifest clips.jsonl --heard DIR --out for_measure.tsv [--held]
    python -I compare_engines.py letters --manifest clips.jsonl --judged judged.tsv [--held] [--mistakes N]

`words` prints the word error rate (score_bench.py's neutral one) by engine and collection. `lines` writes what
`heard_commands::measure` reads, `letters` counts its answer. The held-out speakers are left out everywhere; with --held
ONLY they are counted, and their mistakes are never printed.
"""
import argparse
import collections
import glob
import json
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from score_bench import canon, edits  # noqa: E402


def heard(folder):
    out = collections.defaultdict(dict)
    for f in sorted(glob.glob(f"{folder}/*.jsonl")):
        for line in open(f):
            if line.endswith("}\n"):
                r = json.loads(line)
                out[os.path.basename(f).split(".")[0]][r["id"]] = r
    return out


def group(r):
    return r["set"] + (" indian" if r["set"] in ("accents", "tts") and r["accent"] == "indian" else "")


def main():
    a = argparse.ArgumentParser()
    a.add_argument("what", choices=["words", "lines", "letters"])
    a.add_argument("--manifest", required=True)
    for k in ("--heard", "--judged", "--out"):
        a.add_argument(k)
    a.add_argument("--held", action="store_true")
    a.add_argument("--same", action="store_true", help="only the clips every engine has")
    a.add_argument("--mistakes", type=int, default=0)
    a = a.parse_args()
    rows = {r["id"]: r for r in map(json.loads, open(a.manifest)) if r["held"] == a.held}
    if a.what == "letters":
        return letters(a, rows)
    h = heard(a.heard)
    if a.same:
        both = set.intersection(*(set(v) for v in h.values()))
        h = {e: {i: x for i, x in v.items() if i in both} for e, v in h.items()}
    if a.what == "lines":
        # one line for each different pair, sorted so that `measure` reads each command once
        pairs = sorted({(rows[i]["text"].replace("\t", " "), x["heard"].replace("\t", " ").replace("\n", " "), e, i) for e, v in h.items() for i, x in v.items() if i in rows})
        with open(a.out, "w") as f:
            f.writelines(f"{e}|{i}\t{said}\t{got}\n" for said, got, e, i in pairs)
        return print(len(pairs), "lines")
    sets = sorted({group(r) for r in rows.values()})
    print("| engine | clips | all | " + " | ".join(sets) + " | median ms | ms per second of sound |\n|" + "---|" * (len(sets) + 5))
    for e, v in sorted(h.items()):
        c = collections.defaultdict(lambda: [0, 0])
        ms, secs = [], 0.0
        for i, x in v.items():
            if i in rows:
                r, g = canon(rows[i]["text"]), canon(x["heard"])
                n = edits(r, g)
                for k in ("all", group(rows[i])):
                    c[k][0] += n
                    c[k][1] += len(r)
                ms.append(x["ms"])
                secs += rows[i]["n"] / 16000
        if ms:
            cell = lambda k: f"{100 * c[k][0] / c[k][1]:.1f}" if c[k][1] else "-"
            print(f"| {e} | {len(ms)} | {cell('all')} | " + " | ".join(cell(k) for k in sets) + f" | {sorted(ms)[len(ms) // 2]} | {sum(ms) / secs:.0f} |")


NOTHING = ("talk", "NOT UNDERSTOOD", "greeting", "continue", "need_more_info", "AskWhat", "HowTo")


def letters(a, rows):
    c = collections.defaultdict(collections.Counter)
    wrong = collections.defaultdict(list)
    for line in open(a.judged):
        mark, key, said, detail, got, other = line.rstrip("\n").split("\t")
        e, i = key.split("|")
        if i not in rows:
            continue
        asked = said not in NOTHING and not detail.startswith("?")
        g = "commands" if asked else "talk"
        loud = rows[i].get("noise")
        for k in (g, g + " indian" if rows[i]["accent"] == "indian" else None, None if loud is None else g + (" in noise" if loud == 2 else " quiet")):
            if k:
                c[e, k][mark] += 1
        if mark != "=" and asked:
            wrong[e].append((i, said, detail, got, other))
    print("| engine | what | n | right | asks about the right thing | right feature, wrong name | nothing done | something else done | names right |\n|---|---|---|---|---|---|---|---|---|")
    for (e, g), m in sorted(c.items()):
        n = sum(m.values())
        named = m["="] + m["?"] + m["~"]
        print(f"| {e} | {g} | {n} | " + " | ".join(f"{100 * m[k] / n:.1f}" for k in "=?~-!") + f" | {100 * (named - m['~']) / max(1, named):.1f} |")
    if a.mistakes and not a.held:
        heard_by = heard(a.heard)
        for e, w in wrong.items():
            for i, *x in w[:: max(1, len(w) // a.mistakes)][: a.mistakes]:
                print(e, "|", rows[i]["text"], "|", heard_by[e][i]["heard"], "|", " / ".join(x))


if __name__ == "__main__":
    main()
