"""Pack library/library.npz and the movements (spec/behaviour.json) for the maker, into core/data. The library becomes whole numbers
of 16 bits, with a scale for each column.

    python maker/tools/pack_library.py"""

import json
import struct
import zlib
from pathlib import Path

import numpy as np

HERE = Path(__file__).parents[1]
z = np.load(HERE / "tools" / "library" / "library.npz")
FITTED = ("jawOpen mouthFunnel mouthPucker mouthSmile_L mouthSmile_R mouthUpperUp_L mouthUpperUp_R mouthLowerDown_L mouthLowerDown_R "
          "mouthFrown_L mouthFrown_R mouthStretch_L mouthStretch_R eyeSquint_L eyeSquint_R cheekSquint_L cheekSquint_R eyeWide_L eyeWide_R "
          "browInnerUp_L browInnerUp_R browOuterUp_L browOuterUp_R browDown_L browDown_R noseSneer_L noseSneer_R").split()  # fmt: skip
names = [str(n) for n in z["shape_names"]]
assert all(n in names for n in FITTED)
head = (z["neutral"] + z["offsets"]).astype(float)
extra = np.concatenate([z["teeth_edges"].ravel(), z["eyeballs"].ravel(), z["jaw_points"].ravel(), z["jaw_moves"].ravel(), z["lip_middle"].ravel(), z["mouth_width"].ravel()])
out = [struct.pack("<I", len(names)), b"".join(bytes([len(n)]) + n.encode() for n in names)]


def put(values, columns):
    v = np.asarray(values, float).reshape(-1, columns)
    scale = np.maximum(np.abs(v).max(0), 1e-9) / 32767
    out.append(struct.pack(f"<II{columns}f", len(v), columns, *scale))
    out.append(np.round(v / scale).astype("<i2").tobytes())


put(head, 3)
put(z["identities"], 3)
put(z["shapes"], 3)
put(z["teeth"], 11)
out.append(struct.pack(f"<I{len(extra)}f", len(extra), *extra))
for ids in (z["triangles"].ravel(), z["oval"].ravel()):
    out.append(struct.pack("<I", len(ids)) + np.asarray(ids, "<u2").tobytes())


def pack(name, content):
    c = zlib.compressobj(9, zlib.DEFLATED, -15, 9)
    path = HERE / "core" / "data" / (name + ".z")
    path.write_bytes(c.compress(content) + c.flush())
    print(f"{path.name}: {len(content)} bytes, {path.stat().st_size} packed")


pack("library", b"".join(out))
behaviour = json.loads((HERE.parent / "spec" / "behaviour.json").read_text(encoding="utf-8"))
pack("behaviour", json.dumps(behaviour, ensure_ascii=False, separators=(",", ":")).encode())
