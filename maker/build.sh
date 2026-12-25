#!/bin/sh
# Translates the maker (core/, in Rust) for all other languages:
#   to WebAssembly      for JavaScript and Python
#   to C                for C++, Swift, Dart and Android
#   to C# and to Java   which then need no native library
# Needs Rust (rustup fetches the right version by itself), Node and Python 3. Takes a few minutes.
set -eu
cd "$(dirname "$0")"
mkdir -p out

# build <name> <flags for Rust> <flags for wasm-opt> <effort on packing>
build() {
  CARGO_TARGET_DIR="target/$1" RUSTFLAGS="$2 --remap-path-prefix=${CARGO_HOME:-$HOME/.cargo}=cargo --remap-path-prefix=$PWD=maker" cargo build --release --locked --target wasm32-unknown-unknown -p mascaron-maker-wasm \
    --config "profile.release.package.miniz_oxide.opt-level=$4"
  # shellcheck disable=SC2086
  npx --yes --package=binaryen@134.0.0 wasm-opt $3 --skip-pass=memory-packing --strip-debug --strip-producers --strip-target-features \
    --enable-bulk-memory --enable-nontrapping-float-to-int --enable-sign-ext --enable-reference-types --enable-mutable-globals --enable-multivalue \
    "target/$1/wasm32-unknown-unknown/release/mascaron_maker.wasm" -o "out/$1.wasm"
}
build mascaron_maker "" "-O3" 3
# Java machines run short functions fast and long ones hardly at all. Every variant gives the same faces, to the last byte.
build java "-C llvm-args=--inline-threshold=60 -C llvm-args=--unroll-threshold=30 -C no-vectorize-loops -C no-vectorize-slp" "-O2 --skip-pass=inlining --skip-pass=inlining-optimizing" '"s"'

# In git, because people get them straight from there:
cp out/mascaron_maker.wasm ../src/mascaron/data/
python3 tools/translate.py out/mascaron_maker.wasm c c

# Not in git, only in the packages:
python3 tools/translate.py out/mascaron_maker.wasm csharp csharp/Mascaron.Maker/Core
python3 tools/translate.py out/java.wasm java java/src/main/translated/dev/mascaron/maker
for m in java android; do mkdir -p $m/src/main/resources/dev/mascaron/maker; done
mv java/src/main/translated/dev/mascaron/maker/maker.bin java/src/main/resources/dev/mascaron/maker/
cp csharp/Mascaron.Maker/Core/maker.bin android/src/main/resources/dev/mascaron/maker/
mkdir -p dart/src/include
cp c/mascaron_maker.c c/mascaron_maker_data.h dart/src/
cp c/include/mascaron_maker.h dart/src/include/
python3 tools/dart_web.py
for f in core js dart; do cp ../LICENSE NOTICE $f/; done
