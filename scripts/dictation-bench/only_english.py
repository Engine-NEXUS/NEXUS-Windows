"""A Parakeet v3 model that writes English letters only (docs/changes/306).

    python -I only_english.py MODEL_DIR OUT_DIR

The model knows 25 languages and has no switch for one: "stop" came back as "Стоп", "volume up" as "Valeu, Pá!". The last
layer of the joiner adds one number to the score of each piece of text; the pieces with other letters get a very low one.
Nothing else changes, the other files are linked.
"""
import os
import sys

import onnx
from onnx import numpy_helper

src, out = map(os.path.abspath, sys.argv[1:3])
os.makedirs(out, exist_ok=True)
for f in os.listdir(src):
    if f != "joiner.int8.onnx" and not os.path.exists(f"{out}/{f}"):
        os.symlink(f"{src}/{f}", f"{out}/{f}")
pieces = [line.rstrip("\n").rsplit(" ", 1) for line in open(f"{src}/tokens.txt", encoding="utf-8")]
other = [int(i) for p, i in pieces if any(ord(c) > 127 and c not in "▁’" for c in p)]
m = onnx.load(f"{src}/joiner.int8.onnx")
bias = next(i for i in m.graph.initializer if i.name == "joint_net.2.bias")
b = numpy_helper.to_array(bias).copy()
b[other] = -1000
bias.CopyFrom(numpy_helper.from_array(b, bias.name))
onnx.save(m, f"{out}/joiner.int8.onnx")
print(len(other), "of", len(pieces), "pieces are never written")
