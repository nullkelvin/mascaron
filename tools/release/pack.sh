#!/bin/sh
# Builds every package into dist/, the way the registries get it. It uploads nothing.
#   tools/release/pack.sh              everything whose tools you have
#   tools/release/pack.sh npm rust     only these: npm python csharp java dart rust
set -e
cd "$(dirname "$0")/../.."
root=$(pwd)
dist=$root/dist
version=$(python3 tools/release/version.py)
mkdir -p "$dist"

have() { if command -v "$1" >/dev/null 2>&1; then echo "== $2"; else echo "== $2: skipped, $1 isn't installed"; return 1; fi; }

# The makers for C#, Java and Dart are translated from Rust, and aren't in git
made() { [ -f maker/java/src/main/translated/dev/mascaron/maker/Core.java ] || maker/build.sh; }

# npm and Python: also installs what it built, and starts it
npm_packages() {
  for p in players/js maker/js; do (cd "$p" && npm pack --silent --pack-destination "$dist"); done
  (cd "$(mktemp -d)" && npm install --silent "$dist/mascaron-$version.tgz" "$dist/mascaron-maker-$version.tgz" && node --input-type=module --eval 'import "mascaron"; import "mascaron-maker"')
}
python_packages() {
  for p in . players/python; do uv build --quiet "$p" --out-dir "$dist"; done
  uvx --quiet twine check --strict "$dist"/*.whl "$dist"/*.tar.gz
  uv run --quiet --no-project --isolated --with "$dist/mascaron-$version-py3-none-any.whl" --with "$dist/mascaron_player-$version-py3-none-any.whl" python -c 'import mascaron.cli, mascaron_player'
}
csharp_packages() {
  made
  for p in players/csharp/Mascaron players/csharp/Mascaron.Wpf maker/csharp/Mascaron.Maker; do dotnet pack "$p" --configuration Release --output "$dist" --nologo --verbosity quiet; done
}
java_packages() { made && players/java/gradlew --project-dir players/java --quiet -Dmaven.repo.local="$dist/maven" build publishToMavenLocal; }
dart_packages() {
  made
  for p in players/dart maker/dart; do (cd "$p" && flutter pub get >/dev/null && flutter analyze --no-fatal-infos && flutter pub publish --dry-run) || return 1; done
  # pub.dev leaves out what git ignores, and the maker's own files aren't in git
  (cd maker/dart && flutter pub publish --to-archive="$dist/mascaron_maker-$version.tar.gz" >/dev/null)
  for f in src/mascaron_maker.c src/mascaron_maker_data.h lib/src/web_maker.dart; do
    tar tzf "$dist/mascaron_maker-$version.tar.gz" | grep -qx "$f" || { echo "$f is missing in the Dart maker"; return 1; }
  done
}
rust_packages() {
  # The views take the player from this folder, because the registry may not have this version yet
  for p in . egui iced; do (cd "players/rust/$p" && cargo package --quiet --allow-dirty --config "patch.crates-io.mascaron.path='$root/players/rust'"); done
  (cd maker/core && cargo package --quiet --allow-dirty)
}

for w in ${*:-npm python csharp java dart rust}; do
  case $w in
    npm) if have npm npm; then npm_packages; fi ;;
    python) if have uv Python; then python_packages; fi ;;
    csharp) if have dotnet 'C#'; then csharp_packages; fi ;;
    java) if have java 'Java and Android'; then java_packages; fi ;;
    dart) if have flutter Dart; then dart_packages; fi ;;
    rust) if have cargo Rust; then rust_packages; fi ;;
    *) echo "Unknown: $w"; exit 1 ;;
  esac
done
echo "Version $version: done"
