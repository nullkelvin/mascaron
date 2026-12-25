"""The mascaron command."""

import argparse
import sys
import tempfile
import time
import webbrowser
from pathlib import Path

from . import __version__

USUAL = 14000  # dots on a face when nothing else is asked for


def main(argv=None):
    p = argparse.ArgumentParser(prog="mascaron", description="Turn a portrait into an animated 3D face made of dots: portrait.jpg becomes portrait.masc, for the players in every language.")
    p.add_argument("photo", type=Path, help="a photo of a face from the front, eyes open; or a .masc file, to look at it")
    p.add_argument("-o", "--out", metavar="FILE", help="where to save the face (default: <photo name>.masc, in the folder you are in)")
    p.add_argument("--open", action="store_true", help="show the face in your browser when done")
    p.add_argument("--name", help="name of the face (default: the name of the file)")
    p.add_argument("--eyes", metavar="COLOUR", help="blue, green, brown, hazel, grey, amber, or a colour such as #3a7bd5 (default: as in the photo)")
    p.add_argument("--nose", type=int, default=0, metavar="STEPS", help="nose size in small steps: -2 is a bit smaller, 2 a bit bigger (default: 0)")
    p.add_argument("--dots", type=int, default=USUAL, metavar="N", help=f"roughly how many visible dots; some more hide behind lids and lips (default: {USUAL})")
    p.add_argument("--mode", choices=("mono", "photo", "depth"), default="mono", help="colouring that --open starts with (default: mono)")
    p.add_argument("--face", type=int, default=1, metavar="N", help="which face, if the photo has several; 1 is the biggest")
    p.add_argument("--keep-hair", action="store_true", help="don't paint skin over hair that falls on the face")
    p.add_argument("--keep-expression", action="store_true", help="keep the photo's expression as the resting face")
    p.add_argument("--force", action="store_true", help="go on even if the photo doesn't look suitable")
    p.add_argument("--js", action="store_true", help="also save the face with its own player as one JavaScript file, for a web page without npm")
    p.add_argument("--version", action="version", version=f"mascaron {__version__}")
    a = p.parse_args(argv)

    from . import masc, pack
    from .maker import PhotoError, make

    if a.photo.suffix.lower() == ".masc":
        try:
            data = masc.read(a.photo.read_bytes())
        except Exception as e:
            print(f"mascaron: Can't read {a.photo} ({getattr(e, 'strerror', None) or 'it is damaged, or from another version'})", file=sys.stderr)
            return 1
        out = a.photo
    else:
        began = time.time()
        out = Path(a.out or a.photo.stem)
        if a.out and (out.is_dir() or a.out.endswith(("/", "\\"))):
            out = out / a.photo.stem
        if out.suffix.lower() != ".masc":
            out = out.with_name(out.name + ".masc")
        try:
            face = make(a.photo, name=a.name or out.stem, face=a.face, eyes=a.eyes, nose=a.nose, dots=a.dots, keep_hair=a.keep_hair, keep_expression=a.keep_expression, force=a.force)
        except PhotoError as e:
            print(f"mascaron: {e}{' Add --force to try anyway.' if e.can_force else ''}", file=sys.stderr)
            return 1
        out.parent.mkdir(parents=True, exist_ok=True)
        face.save(out)
        data = masc.read(face.masc)
        print(f"{face.dots} dots from a face {face.height} pixels tall" + (": " + ", ".join(face.changes) if face.changes else "") + ".")
        for note in face.notes:
            print("Note: " + note.replace('The option "face" picks another.', "Pick another with --face 2."))
        print(f"Saved {out}  ({time.time() - began:.0f} s)")

    if a.js:
        script = out.with_suffix(".js")
        script.write_bytes(pack.javascript(data).encode())
        print(f"Saved {script}")
    if a.open or out is a.photo and not a.js:
        page = Path(tempfile.mkdtemp(prefix="mascaron-")) / f"{out.stem}.html"  # only to look at, so it doesn't stay next to the face
        page.write_bytes(pack.preview(data, a.mode).encode())
        webbrowser.open(page.as_uri())
    return 0
