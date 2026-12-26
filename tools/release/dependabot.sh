#!/bin/sh
# Merges what Dependabot found. .github/workflows/dependabot.yml runs this once a day.
#   tools/release/dependabot.sh pick     lists its pull requests that passed all checks and are no big step
#   tools/release/dependabot.sh merge    merges that list, from $PULLS, into this folder. If the maker's libraries changed since
#                                        the last version, it also sets the next one and says so as an output
set -eu
cd "$(dirname "$0")/../.."
repo=${GITHUB_REPOSITORY:-nullkelvin/mascaron}

pick() {
  pulls=$(gh api "repos/$repo/pulls?base=main&per_page=100" --jq '.[] | select(.user.login == "dependabot[bot]") | "\(.number) \(.head.sha) \(.head.ref)"')
  echo "$pulls" | while read -r number sha branch; do
    [ -n "$number" ] || continue
    # Dependabot writes into its commit how big each step is. For Rust, 0.18 to 0.19 breaks things too, and it calls that minor
    case $branch in dependabot/cargo/*) big='semver-(major|minor)' ;; *) big=semver-major ;; esac
    small=$(gh api "repos/$repo/pulls/$number/commits" --jq 'all(.[]; .author.login == "dependabot[bot]" and .commit.verification.verified and (.commit.message
      | contains("updated-dependencies:") and (test("'"$big"'") | not) and ([scan("dependency-type: direct")] | length) <= ([scan("update-type: ")] | length)))')
    [ "$small" = true ] || { echo "#$number waits for you: a big step, or not only from Dependabot" >&2; continue; }
    green=$(gh api "repos/$repo/commits/$sha/check-runs?per_page=100" --jq '[.check_runs[] | select(.conclusion != "skipped")]
      | any(.name == "maker") and all(.conclusion == "success")')
    [ "$green" = true ] || { echo "#$number isn't green" >&2; continue; }
    echo "$number $sha $branch"
  done
}

merge() {
  git config user.name 'github-actions[bot]'
  git config user.email '41898282+github-actions[bot]@users.noreply.github.com'
  echo "$PULLS" | while read -r number sha branch; do
    [ -n "$number" ] || continue
    git fetch --quiet origin "$sha"
    if git merge --quiet --no-ff -m "Merge pull request #$number from $branch" "$sha"; then echo "#$number merged"; else git merge --abort; echo "#$number doesn't fit on main"; fi
  done
  old=$(python3 tools/release/version.py)
  # Also finds a big step that you merged yourself
  changed=$(git log --format=%h --author='dependabot\[bot\]' "$old..HEAD" -- maker/Cargo.lock)
  [ -n "$changed" ] || { echo "No new version: the maker's libraries are the same"; return; }
  new=${old%.*}.$((${old##*.} + 1))
  python3 tools/release/version.py "$new"
  for log in players/dart/CHANGELOG.md maker/dart/CHANGELOG.md; do
    { printf '## %s\n\n- Newer versions of the libraries that the maker uses to read photos.\n\n' "$new"; cat "$log"; } >"$log.new" && mv "$log.new" "$log"
  done
  echo "version=$new" >>"${GITHUB_OUTPUT:-/dev/stdout}"
}

"$1"
