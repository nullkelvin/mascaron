"""The mascaron command."""

import argparse
import json
import re
import sys
import time
import webbrowser
from pathlib import Path

from . import __version__

USUAL = 14000  # dots on a face when nothing else is asked for


def main(argv=None):
    p = argparse.ArgumentParser(prog="mascaron", description="Turn a portrait into an animated 3D face made of dots.",
                                epilog="Writes <name>.masc (the face for players in every language), face.js (the same for a web page, in one file), face.json (its data) and index.html (a preview).")  # fmt: skip
    p.add_argument("photo", type=Path, help="a photo of a face from the front, eyes open")
    p.add_argument("-o", "--out", type=Path, metavar="DIR", help="folder for the result (default: <photo name>-face, next to where you are)")
    p.add_argument("--name", help="name of the face, for pages that load several (default: the photo's name)")
    p.add_argument("--eyes", metavar="COLOUR", help="blue, green, brown, hazel, grey, amber, or a colour such as #3a7bd5 (default: as in the photo)")
    p.add_argument("--nose", type=int, default=0, metavar="STEPS", help="nose size in small steps: -2 is a bit smaller, 2 a bit bigger (default: 0)")
    p.add_argument("--dots", type=int, default=USUAL, metavar="N", help=f"roughly how many visible dots; some more hide behind lids and lips (default: {USUAL})")
    p.add_argument("--mode", choices=("mono", "photo", "depth"), default="mono", help="colouring the preview starts with (default: mono)")
    p.add_argument("--face", type=int, default=1, metavar="N", help="which face, if the photo has several; 1 is the biggest")
    p.add_argument("--keep-hair", action="store_true", help="don't paint skin over hair that falls on the face")
    p.add_argument("--keep-expression", action="store_true", help="keep the photo's expression as the resting face")
    p.add_argument("--force", action="store_true", help="go on even if the photo doesn't look suitable")
    p.add_argument("--open", action="store_true", help="show the preview when done")
    p.add_argument("--version", action="version", version=f"mascaron {__version__}")
    a = p.parse_args(argv)

    from . import masc, pack
    from .maker import PhotoError, make

    began = time.time()
    stem = re.sub(r"[^\w-]+", "-", a.photo.stem).strip("-").lower() or "face"
    try:
        face = make(a.photo, name=a.name or stem, face=a.face, eyes=a.eyes, nose=a.nose, dots=a.dots, keep_hair=a.keep_hair, keep_expression=a.keep_expression, force=a.force)
    except PhotoError as e:
        print(f"mascaron: {e}{' Add --force to try anyway.' if e.can_force else ''}", file=sys.stderr)
        return 1
    data, out = masc.read(face.masc), a.out or Path(f"{stem}-face")
    out.mkdir(parents=True, exist_ok=True)
    face.save(out / f"{stem}.masc")
    texts = {"face.js": pack.javascript(data), "face.json": json.dumps(data, separators=(",", ":")), "index.html": pack.preview(data, a.mode)}
    for name, text in texts.items():
        (out / name).write_bytes(text.encode())
    print(f"{face.dots} dots from a face {face.height} pixels tall" + (": " + ", ".join(face.changes) if face.changes else "") + ".")
    for note in face.notes:
        print("Note: " + note.replace('The option "face" picks another.', "Pick another with --face 2."))
    print(f"Saved in {out}  ({time.time() - began:.0f} s)")
    if a.open:
        webbrowser.open((out / "index.html").resolve().as_uri())
    return 0
