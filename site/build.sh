#!/bin/sh
# Puts the website together in site/dist: the page from public, the languages, the maker, and the face with the web player as it is now.
set -eu
cd "$(dirname "$0")"
rm -rf dist
cp -R public dist
mkdir dist/lang dist/maker
cp ../languages/*.lang dist/lang/
cp ../maker/js/mascaron-maker.js ../src/mascaron/data/mascaron_maker.wasm dist/maker/
PYTHONPATH=../src python3 -c '
from pathlib import Path
from mascaron import masc, pack
face = masc.read(Path("../faces/windswept.masc").read_bytes())
Path("dist/face.js").write_bytes(pack.javascript(face).encode())'
node --check dist/face.js
echo "site/dist: $(find dist -type f | wc -l | tr -d ' ') files"
