#!/bin/sh
# Says what a release still has to publish, as outputs for release.yml. Usage: tools/release/plan.sh 0.1.0
# npm, crates.io and pub.dev only take a workflow for a package that exists: its first version is published by hand.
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

if waits npm https://registry.npmjs.org/mascaron "https://registry.npmjs.org/mascaron/$version"; then echo npm=true; fi
if waits pub.dev https://pub.dev/api/packages/mascaron "https://pub.dev/api/packages/mascaron/versions/$version"; then echo dart=true; fi
crates=
for folder in . egui iced; do
  name=mascaron; [ $folder = . ] || name=mascaron-$folder
  if waits "$name" "https://crates.io/api/v1/crates/$name" "https://crates.io/api/v1/crates/$name/$version"; then crates="$crates $folder"; fi
done
echo "crates=${crates# }"
if [ "$(status "https://repo1.maven.org/maven2/dev/mascaron/mascaron/$version/mascaron-$version.pom")" = 404 ]; then echo maven=true; else echo "Maven Central has $version already" >&2; fi
