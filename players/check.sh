#!/bin/sh
# Runs every player whose tools are installed against the shared reference in spec/tests.
cd "$(dirname "$0")"; here=$(pwd); root=$(dirname "$here"); tmp=$(mktemp -d); bad=0
run() { command -v "$1" >/dev/null 2>&1 || { echo "$2: skipped, $1 isn't installed"; return; }; shift 2; "$@" || bad=1; }
java_check() { mkdir -p "$tmp/java" && javac -encoding UTF-8 -d "$tmp/java" $(find java/src/main java/src/test -name '*.java') && java -cp "$tmp/java" dev.mascaron.Check "$root"; }
cpp_check() { c++ -std=c++17 -O2 cpp/check.cpp -o "$tmp/check" && "$tmp/check" "$root"; }
dart_check() { mkdir -p "$tmp/dart/lib" "$tmp/dart/test" && cp -r dart/lib/src dart/lib/player.dart "$tmp/dart/lib" && cp dart/test/check.dart "$tmp/dart/test" && (cd "$tmp/dart" && dart test/check.dart "$root"); }
rust_check() { CARGO_TARGET_DIR="$tmp/rust" cargo test --release --lib --manifest-path rust/Cargo.toml -- --nocapture --test-threads 1 >"$tmp/rust.txt" 2>&1; ok=$?; [ $ok = 0 ] && sed -n "s/^.*rust: /rust: /p" "$tmp/rust.txt" || cat "$tmp/rust.txt"; return $ok; }
run node JavaScript node js/test.mjs
run "${PYTHON:-python3}" Python "${PYTHON:-python3}" python/test_player.py
run javac Java java_check
run dotnet 'C#' dotnet run --project csharp/Check -c Release --artifacts-path "$tmp/cs" -- "$root"
run dart Dart dart_check
run swift Swift swift run --package-path "$root" --scratch-path "$tmp/swift" -c release -Xswiftc -enable-testing Check "$root"
run c++ 'C++' cpp_check
run cargo Rust rust_check
rm -rf "$tmp"
exit $bad
