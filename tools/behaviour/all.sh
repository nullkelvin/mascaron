#!/bin/sh
# Rebuilds the movement data, the maker, the movement in the sample face, and the reference tests. Needs Node, Python and Rust.
# After a change to the face shapes themselves, give it a .masc file that the new maker made.
set -e
cd "$(dirname "$0")/../.."
python=${PYTHON:-python3}
node tools/behaviour/build.mjs ${1:+"$1"}
cp spec/behaviour.json src/mascaron/data/behaviour.json
"$python" maker/tools/pack_library.py
maker/build.sh
PYTHONPATH=src "$python" -c '
from pathlib import Path
from mascaron import masc
sample = Path("faces/windswept.masc")
sample.write_bytes(masc.renew(sample.read_bytes()))'
node tools/behaviour/golden.mjs
node tools/behaviour/pictures.mjs
echo "Every new face is a little different now: run maker/check.sh and put the new sums in maker/test/expected.txt"
