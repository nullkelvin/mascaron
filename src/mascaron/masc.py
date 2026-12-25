"""Read .masc files, and give old ones new movements. The format: spec/masc-format.md. The maker itself writes them."""

import json
import struct
import sys
import zlib
from array import array
from pathlib import Path

BEHAVIOUR = Path(__file__).parent / "data" / "behaviour.json"
MAJOR = 1


def _parts(data):
    if data[:4] != b"MASC" or data[4] != MAJOR:
        raise ValueError("Not a .masc file of this version")
    content, at, parts = zlib.decompress(data[12:], -15), 0, []
    while at < len(content):
        name, size = content[at : at + 4].decode(), struct.unpack_from("<I", content, at + 4)[0]
        parts.append((name, content[at + 8 : at + 8 + size]))
        at += 8 + size
    return parts


def _numbers(part):
    """The rows of a number part, one after another in one list."""
    rows, columns = struct.unpack_from("<IB", part)
    at, out = 5, [0] * (rows * columns)
    for c in range(columns):
        steps, both = part[at], bytearray(2 * rows)
        both[::2], both[1::2] = part[at + 1 : at + 1 + rows], part[at + 1 + rows : at + 1 + 2 * rows]
        column = array("h", bytes(both))
        if sys.byteorder == "big":
            column.byteswap()
        if steps:
            last = 0
            for i, v in enumerate(column):
                last = (last + v + 32768 & 65535) - 32768
                column[i] = last
        out[c::columns] = column
        at += 1 + 2 * rows
    return out


def read(data):
    """A face as plain numbers, the way the web player holds it."""
    parts = dict(_parts(data))
    meta, sizes, moves = json.loads(parts["META"]), _numbers(parts["SHPN"]), _numbers(parts["SHPS"])
    shapes, at = {}, 0
    for name, n in zip(meta["shapes"], sizes):
        shapes[name] = moves[at : at + 4 * n]
        at += 4 * n
    eyes = {side: {**eye, "shadow": list(range(eye["shadow"]))} for side, eye in meta["eyes"].items()}
    rig = {"points": _numbers(parts["MESH"]), "triangles": _numbers(parts["TRIS"]), "bind": _numbers(parts["BIND"]), "shapes": shapes,
           "groups": meta["groups"], "contours": meta["contours"], "eyes": eyes, **({"tongue": meta["tongue"]} if "tongue" in meta else {})}  # fmt: skip
    return {"name": meta["name"], "count": meta["count"], "positions": _numbers(parts["DOTP"]), "colors": _numbers(parts["DOTC"]),
            "normals": _numbers(parts["DOTN"]), "sizes": _numbers(parts["DOTS"]), "rig": rig}  # fmt: skip


def renew(data):
    """The same .masc file with the movements that this version of Mascaron has."""
    parts, behaviour = _parts(data), json.loads(BEHAVIOUR.read_text(encoding="utf-8"))
    if json.loads(dict(parts)["META"])["shapes"] != behaviour["shapes"]:
        raise ValueError("This face has other shapes. Make it again from its photo")
    new = json.dumps(behaviour, ensure_ascii=False, separators=(",", ":")).encode()
    content = b"".join(name.encode() + struct.pack("<I", len(p)) + p for name, p in ((n, new if n == "MOVE" else p) for n, p in parts))
    pack = zlib.compressobj(9, zlib.DEFLATED, -15, 9)
    return data[:8] + struct.pack("<I", len(content)) + pack.compress(content) + pack.flush()
