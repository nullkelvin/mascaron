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

npm_package() { (cd players/js && npm pack --silent --pack-destination "$dist"); }
python_packages() {
  for p in . players/python; do uv build --quiet "$p" --out-dir "$dist"; done
  uvx --quiet twine check --strict "$dist"/*.whl "$dist"/*.tar.gz
}
csharp_packages() {
  for p in Mascaron Mascaron.Wpf; do dotnet pack "players/csharp/$p" --configuration Release --output "$dist" --nologo --verbosity quiet; done
}
java_packages() { players/java/gradlew --project-dir players/java --quiet -Dmaven.repo.local="$dist/maven" build publishToMavenLocal; }
dart_package() { (cd players/dart && flutter pub get >/dev/null && flutter analyze --no-fatal-infos && flutter pub publish --dry-run); }
rust_packages() {
  # The views take the player from this folder, because the registry may not have this version yet
  for p in . egui iced; do (cd "players/rust/$p" && cargo package --quiet --allow-dirty --config "patch.crates-io.mascaron.path='$root/players/rust'"); done
}

for w in ${*:-npm python csharp java dart rust}; do
  case $w in
    npm) if have npm npm; then npm_package; fi ;;
    python) if have uv Python; then python_packages; fi ;;
    csharp) if have dotnet 'C#'; then csharp_packages; fi ;;
    java) if have java 'Java and Android'; then java_packages; fi ;;
    dart) if have flutter Dart; then dart_package; fi ;;
    rust) if have cargo Rust; then rust_packages; fi ;;
    *) echo "Unknown: $w"; exit 1 ;;
  esac
done
echo "Version $version: done"
