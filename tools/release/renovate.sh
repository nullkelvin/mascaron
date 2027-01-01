#!/bin/sh
# Merges newer versions of the maker's libraries. .github/workflows/renovate.yml runs this once a day.
#   tools/release/renovate.sh pick     lists Renovate's pull requests for them that passed all checks and are small steps
#   tools/release/renovate.sh merge    merges that list, from $PULLS, into this folder. If the libraries changed since the last
#                                      version, it also sets the next one and says so as an output
set -eu
cd "$(dirname "$0")/../.."
repo=${GITHUB_REPOSITORY:-nullkelvin/mascaron}

pick() {
  pulls=$(gh api "repos/$repo/pulls?base=main&per_page=100" --jq '.[] | select(.user.login == "renovate[bot]" and (.head.ref | startswith("renovate/")))
    | "\(.number) \(.head.sha)"')
  echo "$pulls" | while read -r number sha; do
    [ -n "$number" ] || continue
    # Only the maker's Cargo files. The Rust toolchain and every other package wait for you
    files=$(gh api "repos/$repo/pulls/$number/files?per_page=100" --jq '[.[].filename] | join(" ")')
    maker_only=true
    for file in $files; do
      case $file in
        maker/Cargo.toml|maker/Cargo.lock|maker/core/Cargo.toml|maker/wasm/Cargo.toml) ;;
        *) maker_only=false ;;
      esac
    done
    [ "$maker_only" = true ] || continue
    own=$(gh api "repos/$repo/pulls/$number/commits" --jq 'all(.[]; .author.login == "renovate[bot]" and .commit.verification.verified)')
    [ "$own" = true ] || { echo "#$number waits for you: not only from Renovate" >&2; continue; }
    # In Rust, 0.18 to 0.19 breaks things too, although it is called minor
    small=$(PR=$number python3 - "$sha" << 'PY'
import json, os, re, subprocess, sys

sha = sys.argv[1]
repo = os.environ.get("GITHUB_REPOSITORY", "nullkelvin/mascaron")
number = os.environ["PR"]
files = json.loads(subprocess.check_output(
    ["gh", "api", f"repos/{repo}/pulls/{number}/files?per_page=100"], text=True))

def versions(text):
    found = {}
    for line in text.splitlines():
        match = re.search(r'^([A-Za-z0-9_-]+)\s*=\s*(?:\{[^}]*version\s*=\s*)?"([^"]+)"', line)
        if match and match.group(1) not in {"name", "version", "edition", "rust-version", "description", "license", "repository", "homepage", "readme"}:
            found[match.group(1)] = match.group(2).lstrip("^~=")
    return found

def parts(version):
    nums = [int(p) for p in re.findall(r"\d+", version)]
    while len(nums) < 3:
        nums.append(0)
    return nums[:3]

def patch_only(old, new):
    a, b = parts(old), parts(new)
    if a[0] == 0 or b[0] == 0:
        return a[0] == b[0] and a[1] == b[1]
    return a[0] == b[0]

ok = True
for item in files:
    name = item["filename"]
    if not name.endswith("Cargo.toml"):
        continue
    patch = item.get("patch") or ""
    before, after = {}, {}
    for line in patch.splitlines():
        if line.startswith("---") or line.startswith("+++") or line.startswith("@@"):
            continue
        body = line[1:] if line[:1] in "+-" else line
        parsed = versions(body)
        if line.startswith("-"):
            before.update(parsed)
        elif line.startswith("+"):
            after.update(parsed)
    for crate, new in after.items():
        old = before.get(crate)
        if old and not patch_only(old, new):
            ok = False
print("true" if ok else "false")
PY
)
    [ "$small" = true ] || { echo "#$number waits for you: a big step" >&2; continue; }
    green=$(gh api "repos/$repo/commits/$sha/check-runs?per_page=100" --jq '[.check_runs[] | select(.conclusion != "skipped")]
      | any(.name == "maker") and all(.conclusion == "success")')
    [ "$green" = true ] || { echo "#$number isn't green" >&2; continue; }
    echo "$number $sha"
  done
}

merge() {
  git config user.name 'github-actions[bot]'
  git config user.email '41898282+github-actions[bot]@users.noreply.github.com'
  echo "$PULLS" | while read -r number sha; do
    [ -n "$number" ] || continue
    git fetch --quiet origin "$sha"
    if git merge --quiet --no-ff -m "Merge pull request #$number: newer libraries for the maker" "$sha"; then echo "#$number merged"; else git merge --abort; echo "#$number doesn't fit on main"; fi
  done
  old=$(python3 tools/release/version.py)
  # Also finds a big step that you merged yourself, once its Cargo.lock change is on main from Renovate
  changed=$(git log --format=%h --author='renovate\[bot\]' "$old..HEAD" -- maker/Cargo.lock)
  [ -n "$changed" ] || { echo "Nothing to release"; return; }
  new=${old%.*}.$((${old##*.} + 1))
  python3 tools/release/version.py "$new"
  for log in players/dart/CHANGELOG.md maker/dart/CHANGELOG.md; do
    { printf '## %s\n\n- Newer versions of the libraries that the maker uses to read photos.\n\n' "$new"; cat "$log"; } >"$log.new" && mv "$log.new" "$log"
  done
  echo "version=$new" >>"${GITHUB_OUTPUT:-/dev/stdout}"
}

"$1"
