"""Parakeet with 4-bit weights: half the memory of the 8-bit files (docs/changes/306).

    python -I shrink_parakeet.py FLOAT_DIR INT8_DIR OUT_DIR

FLOAT_DIR and INT8_DIR: sherpa-onnx-nemo-parakeet-tdt-0.6b-v2 and ...-v2-int8 (CC-BY-4.0, NVIDIA; export by k2-fsa). The big
matrix products of the encoder get 4 bits, its convolutions 8; decoder and joiner are the 8-bit ones as they are.
"""
import os
import shutil
import sys

import onnx
from onnxruntime.quantization import QuantType, quantize_dynamic
from onnxruntime.quantization.matmul_nbits_quantizer import MatMulNBitsQuantizer

src, small, out = sys.argv[1:4]
os.makedirs(out, exist_ok=True)
tmp = f"{out}/tmp"
os.makedirs(tmp, exist_ok=True)
model = onnx.load(f"{src}/encoder.onnx")
meta = {p.key: p.value for p in model.metadata_props}
q = MatMulNBitsQuantizer(model, bits=4, block_size=32, is_symmetric=True, accuracy_level=4)
q.process()
onnx.save(q.model.model, f"{tmp}/e.onnx", save_as_external_data=True, location="e.data")
del model, q
quantize_dynamic(f"{tmp}/e.onnx", f"{out}/encoder.int4.onnx", op_types_to_quantize=["Conv"], weight_type=QuantType.QUInt8)
m = onnx.load(f"{out}/encoder.int4.onnx")
del m.metadata_props[:]
for k, v in meta.items():
    p = m.metadata_props.add()
    p.key, p.value = k, v
# the weights in a file of their own: the engine maps it instead of holding it twice (752 MB in memory, not 986)
onnx.save(m, f"{out}/encoder.int4.onnx", save_as_external_data=True, location="encoder.int4.weights", size_threshold=1024)
shutil.rmtree(tmp)
for f in ("decoder.int8.onnx", "joiner.int8.onnx", "tokens.txt"):
    shutil.copy(f"{small}/{f}", out)
print(round(os.path.getsize(f"{out}/encoder.int4.weights") / 1e6), "MB encoder")
