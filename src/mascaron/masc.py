"""Write and read .masc files: a face and everything it needs to move, in one small file. See spec/masc-format.md."""

import json
import struct
import zlib
from pathlib import Path

import numpy as np

BEHAVIOUR = Path(__file__).parent / "data" / "behaviour.json"
VERSION = (1, 0)


def _pack(content):
    c = zlib.compressobj(9, zlib.DEFLATED, -15, 9)
    return c.compress(content) + c.flush()


def _numbers(values, stride):
    """Whole numbers from -32768 to 32767, one column after another, low bytes first and then high bytes.
    A column starts with 0 for plain numbers or 1 for steps from one number to the next, whichever packs smaller."""
    v = np.asarray(values, np.int64).reshape(-1, stride)
    if v.size and (v.min() < -32768 or v.max() > 32767):
        raise ValueError("A number doesn't fit in a .masc file")
    out = [struct.pack("<IB", len(v), stride)]
    for column in v.T:
        ways = [x.astype(np.uint16) for x in (column, np.diff(column, prepend=0))]
        ways = [(x & 255).astype(np.uint8).tobytes() + (x >> 8).astype(np.uint8).tobytes() for x in ways]
        steps = len(_pack(ways[1])) < len(_pack(ways[0]))
        out += [bytes([steps]), ways[steps]]
    return b"".join(out)


def _tidy(face):
    """The same face with neighbouring dots next to each other in the list, which makes the file a third smaller."""
    rig, n = face["rig"], face["count"]
    p = np.asarray(face["positions"], np.int64).reshape(-1, 3)[:, :2] + 1100
    curve = np.zeros(n, np.int64)  # a line that visits the whole face without big jumps
    x, y, side = p[:, 0].copy(), p[:, 1].copy(), 2048
    while side:
        rx, ry = (x & side) > 0, (y & side) > 0
        curve += side * side * ((3 * rx) ^ ry)
        flip, turn = ~ry & rx, ~ry
        x[flip], y[flip] = 4095 - x[flip], 4095 - y[flip]
        x[turn], y[turn] = y[turn], x[turn].copy()
        side >>= 1
    order, eyes = np.arange(n), {}
    for name, (first, count) in rig["groups"].items():
        kind = np.zeros(count, np.int64)
        if name in ("eyeR", "eyeL"):  # lid shadows first, the clean eyeball stays at the end
            eye = rig["eyes"][name[3]]
            kind[:] = 1
            kind[eye["shadow"]] = 0
            kind[count - eye["under"] :] = 2
            eyes[name[3]] = {**eye, "shadow": len(eye["shadow"])}
        order[first : first + count] = first + np.lexsort((curve[first : first + count], kind))
    pick = lambda key, stride: np.asarray(key, np.int64).reshape(-1, stride)[order]
    dots = {"positions": pick(face["positions"], 3), "colors": pick(face["colors"], 3), "normals": pick(face["normals"], 3), "sizes": pick(face["sizes"], 1)}
    return dots, pick(rig["bind"], 3), eyes


CREDITS = (
    "Movement shapes, teeth and tongue: ICT-FaceKit, (c) 2020 USC Institute for Creative Technologies, MIT License. "
    "English words: CMU Pronouncing Dictionary, (c) 1993-2015 Carnegie Mellon University, and ipa-dict, (c) 2016 dohliam, MIT License. "
    "Number words: CLDR, (c) 2004-2026 Unicode, Inc., Unicode License V3."
)


def write(face, credits=None):
    """The bytes of a .masc file from a face as `make` returns it."""
    rig, behaviour = face["rig"], json.loads(BEHAVIOUR.read_text(encoding="utf-8"))
    if list(rig["shapes"]) != behaviour["shapes"]:
        raise ValueError("data/behaviour.json belongs to other shapes. Run tools/behaviour/build.mjs again")
    dots, bind, eyes = _tidy(face)
    meta = {"name": face["name"], "count": face["count"], "groups": rig["groups"], "contours": rig["contours"], "eyes": eyes, "shapes": list(rig["shapes"])}
    meta["credits"] = credits or CREDITS
    text = lambda x: json.dumps(x, ensure_ascii=False, separators=(",", ":")).encode()
    moves = [np.asarray(m, np.int64).reshape(-1, 4) for m in rig["shapes"].values()]
    parts = [
        ("META", text(meta)),
        ("DOTP", _numbers(dots["positions"], 3)), ("DOTC", _numbers(dots["colors"], 3)), ("DOTN", _numbers(dots["normals"], 3)), ("DOTS", _numbers(dots["sizes"], 1)),
        ("BIND", _numbers(bind, 3)), ("MESH", _numbers(rig["points"], 3)), ("TRIS", _numbers(rig["triangles"], 3)),
        ("SHPN", _numbers([len(m) for m in moves], 1)), ("SHPS", _numbers(np.concatenate(moves), 4)),
        ("MOVE", text(behaviour)),
    ]  # fmt: skip
    content = b"".join(name.encode() + struct.pack("<I", len(data)) + data for name, data in parts)
    return b"MASC" + struct.pack("<BBHI", *VERSION, 0, len(content)) + _pack(content)


def renew(data):
    """The same .masc file with the movement that this version of Mascaron has."""
    if data[:4] != b"MASC" or data[4] != VERSION[0]:
        raise ValueError("Not a .masc file of this version")
    content, at, parts = zlib.decompress(data[12:], -15), 0, []
    while at < len(content):
        name, size = content[at : at + 4], struct.unpack("<I", content[at + 4 : at + 8])[0]
        parts.append((name, content[at + 8 : at + 8 + size]))
        at += 8 + size
    behaviour = json.loads(BEHAVIOUR.read_text(encoding="utf-8"))
    meta = json.loads(dict(parts)[b"META"])
    if meta["shapes"] != behaviour["shapes"]:
        raise ValueError("This face has other shapes. Make it again from its photo")
    if meta["credits"].startswith("Movement shapes"):
        meta["credits"] = CREDITS
    new = {b"META": meta, b"MOVE": behaviour}
    parts = [(n, json.dumps(new[n], ensure_ascii=False, separators=(",", ":")).encode() if n in new else p) for n, p in parts]
    content = b"".join(name + struct.pack("<I", len(p)) + p for name, p in parts)
    return data[:8] + struct.pack("<I", len(content)) + _pack(content)
