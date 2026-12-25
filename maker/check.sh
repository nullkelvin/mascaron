#!/bin/sh
# Every maker whose tools are installed must make the same faces, to the last byte: test/expected.txt says which.
#   maker/check.sh               all of them
#   maker/check.sh js java       only these: rust js python cpp csharp java dart swift
# maker/build.sh has to run first for csharp, java and dart.
cd "$(dirname "$0")/.." || exit 1
root=$(pwd); tmp=$(mktemp -d); bad=0; python=${PYTHON:-python3}
have() { command -v "$1" >/dev/null 2>&1 || { echo "$2: skipped, $1 isn't installed"; return 1; }; }
# The makers without a function for it write their faces into a folder
sums() {
  for f in "$1"/*.masc; do
    sum=$({ sha256sum "$f" 2>/dev/null || shasum -a 256 "$f"; } | cut -d' ' -f1)
    grep -qx "$(basename "$f" .masc) $sum" maker/test/expected.txt || { echo "$f: $sum is not what is expected"; return 1; }
  done
  echo "$2 maker: same faces"
}
rust_check() { (cd maker && cargo test --release --quiet -p mascaron-maker >"$tmp/rust.txt" 2>&1) && echo "Rust maker: same faces" || { cat "$tmp/rust.txt"; return 1; }; }
cpp_check() {
  mkdir -p "$tmp/cpp" && cmake -S maker/c -B "$tmp/cmake" -DCMAKE_BUILD_TYPE=Release >"$tmp/cpp.txt" 2>&1 && cmake --build "$tmp/cmake" --config Release --target maker_test >>"$tmp/cpp.txt" 2>&1 || { cat "$tmp/cpp.txt"; return 1; }
  "$tmp/cmake/maker_test" "$root" "$tmp/cpp" >/dev/null && sums "$tmp/cpp" "C and C++"
}
java_check() {
  mkdir -p "$tmp/java" && javac -encoding UTF-8 -d "$tmp/java" $(find maker/java/src/main/java maker/java/src/main/translated maker/java/src/test -name '*.java' ! -name Bits.java) maker/java/src/main/java9/dev/mascaron/maker/Bits.java &&
    java -cp "$tmp/java:maker/java/src/main/resources" dev.mascaron.maker.Check "$root"
}
dart_check() { (cd maker/dart && dart pub get >"$tmp/dart.txt" 2>&1 && dart run test/check.dart "$root" || { cat "$tmp/dart.txt"; return 1; }); }
swift_check() { mkdir -p "$tmp/swift" && swift run --package-path "$root" --scratch-path "$tmp/swiftpm" -c release MakerCheck "$root" "$tmp/swift" >"$tmp/swift.txt" 2>&1 && sums "$tmp/swift" Swift || { cat "$tmp/swift.txt"; return 1; }; }
for w in ${*:-rust js python cpp csharp java dart swift}; do
  case $w in
    rust) if have cargo Rust; then rust_check || bad=1; fi ;;
    js) if have npm JavaScript; then (cd maker/js && npm test --silent) || bad=1; fi ;;
    python) if have "$python" Python; then "$python" -m pytest -q tests || bad=1; fi ;;
    cpp) if have cmake 'C and C++'; then cpp_check || bad=1; fi ;;
    csharp) if have dotnet 'C#'; then dotnet run --project maker/csharp/Check -c Release --artifacts-path "$tmp/cs" -- "$root" || bad=1; fi ;;
    java) if have javac Java; then java_check || bad=1; fi ;;
    dart) if have dart Dart; then dart_check || bad=1; fi ;;
    swift) if have swift Swift; then swift_check || bad=1; fi ;;
    *) echo "Unknown: $w"; bad=1 ;;
  esac
done
rm -rf "$tmp"
exit $bad
