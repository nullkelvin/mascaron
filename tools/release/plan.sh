#!/bin/sh
# Says what a release still has to publish, as outputs for release.yml. Usage: tools/release/plan.sh 0.1.0
# npm, PyPI, crates.io and pub.dev get the first version of a package by hand. After that the workflow may do it.
set -e
cd "$(dirname "$0")/../.."
version=$1
[ "$(python3 tools/release/version.py)" = "$version" ] || { echo "The tag says $version, the files say $(python3 tools/release/version.py)" >&2; exit 1; }

status() { curl -sSL --retry 3 -o /dev/null -w '%{http_code}' -A 'mascaron-release (https://github.com/nullkelvin/mascaron)' "$1"; }
# Whether a package waits for this version: there is a package, but not this version of it
waits() {
  case "$(status "$2") $(status "$3")" in
    '200 404') return 0 ;;
    '200 200') echo "$1 has $version already" >&2; return 1 ;;
    '404 404') echo "::warning::$1 is new: publish its first version by hand, see docs/releasing.md" >&2; return 1 ;;
    *) echo "$1 doesn't answer, try again later" >&2; exit 1 ;;
  esac
}

npm=
for folder in players/js maker/js; do
  name=mascaron; [ $folder = players/js ] || name=mascaron-maker
  if waits "$name on npm" "https://registry.npmjs.org/$name" "https://registry.npmjs.org/$name/$version"; then npm="$npm $folder"; fi
done
echo "npm=${npm# }"
if waits "mascaron on pub.dev" https://pub.dev/api/packages/mascaron "https://pub.dev/api/packages/mascaron/versions/$version"; then echo dart=true; fi
if waits "mascaron_maker on pub.dev" https://pub.dev/api/packages/mascaron_maker "https://pub.dev/api/packages/mascaron_maker/versions/$version"; then echo dart_maker=true; fi
python=
for name in mascaron mascaron-player; do
  if waits "$name on PyPI" "https://pypi.org/pypi/$name/json" "https://pypi.org/pypi/$name/$version/json"; then python=true; fi
done
echo "python=$python"
crates=
for folder in players/rust players/rust/egui players/rust/iced maker/core; do
  case $folder in players/rust) name=mascaron ;; maker/core) name=mascaron-maker ;; *) name=mascaron-${folder##*/} ;; esac
  if waits "$name on crates.io" "https://crates.io/api/v1/crates/$name" "https://crates.io/api/v1/crates/$name/$version"; then crates="$crates $folder"; fi
done
echo "crates=${crates# }"
case "$(status "https://repo1.maven.org/maven2/dev/mascaron/mascaron/$version/mascaron-$version.pom")" in
  404) echo maven=true ;;
  200) echo "Maven Central has $version already" >&2 ;;
  # It often turns away machines like GitHub's. Uploading is safe: it refuses a version that it has
  *) echo "::warning::Maven Central doesn't say whether it has $version" >&2; echo maven=true ;;
esac
