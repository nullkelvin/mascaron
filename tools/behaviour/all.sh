#!/bin/sh
# Rebuilds the movement data, the movement in the sample face, and the reference tests.
# After a change to the face shapes themselves, give it a new face.json. The sample is then made from that face.
set -e
cd "$(dirname "$0")/../.."
node tools/behaviour/build.mjs ${1:+"$1"}
cp spec/behaviour.json src/mascaron/data/behaviour.json
PYTHONPATH=src "${PYTHON:-.venv/bin/python}" - ${1:+"$1"} <<'END'
import json, sys
from pathlib import Path
from mascaron import masc
sample = Path("faces/windswept.masc")
sample.write_bytes(masc.write(json.loads(Path(sys.argv[1]).read_text())) if sys.argv[1:] else masc.renew(sample.read_bytes()))
END
node tools/behaviour/golden.mjs
node tools/behaviour/pictures.mjs
