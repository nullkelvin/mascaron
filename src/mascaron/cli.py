"""The mascaron command."""

import argparse
import json
import re
import sys
import time
import webbrowser
from pathlib import Path

from . import PhotoError, __version__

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

    if not 4000 <= a.dots <= 60000:
        p.error("--dots must be between 4000 and 60000")
    if not -6 <= a.nose <= 6:
        p.error("--nose must be between -6 and 6")
    from .rig import eye_colour

    if a.eyes:
        try:
            eye_colour(a.eyes.lower())
        except ValueError as e:
            p.error(str(e))
    from . import masc, pack
    from .build import Options, make

    began = time.time()
    stem = re.sub(r"[^\w-]+", "-", a.photo.stem).strip("-").lower() or "face"
    options = Options(name=a.name or stem, face=a.face, eyes=a.eyes and a.eyes.lower(), nose=a.nose, density=a.dots / USUAL,
                      keep_hair=a.keep_hair, keep_expression=a.keep_expression, force=a.force)  # fmt: skip
    try:
        data, report = make(a.photo, options)
    except PhotoError as e:
        print(f"mascaron: {e}", file=sys.stderr)
        return 1
    out = a.out or Path(f"{stem}-face")
    out.mkdir(parents=True, exist_ok=True)
    (out / f"{stem}.masc").write_bytes(masc.write(data))
    (out / "face.js").write_text(pack.javascript(data), encoding="utf-8", newline="\n")
    (out / "face.json").write_text(json.dumps(data, separators=(",", ":")), encoding="utf-8", newline="\n")
    (out / "index.html").write_text(pack.preview(data, a.mode), encoding="utf-8", newline="\n")

    done = []
    if abs(report["angles"][0]) > 3:
        done.append(f"turned it {abs(report['angles'][0]):.0f} degrees to face forward")
    if report["expression"]:
        smile = max(report["expression"].get("mouthSmile_L", 0), report["expression"].get("mouthSmile_R", 0))
        if smile > 0.2:
            done.append("took out the smile")
        elif max(report["expression"].values()) > 0.15:
            done.append("closed the mouth")
    if report["hair"] > 0.01 and not a.keep_hair:
        done.append(f"painted skin over hair ({report['hair'] * 100:.0f}% of the face)")
    if report["covered"] < 0.995:
        done.append(f"filled in the {100 - report['covered'] * 100:.0f}% that the photo cuts off")
    print(f"{data['count']} dots from a face {report['face_height']:.0f} pixels tall" + (": " + ", ".join(done) if done else "") + ".")
    for w in report["warnings"]:
        print(f"Note: {w}")
    print(f"Saved in {out}  ({time.time() - began:.0f} s)")
    if a.open:
        webbrowser.open((out / "index.html").resolve().as_uri())
    return 0
