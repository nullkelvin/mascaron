#!/bin/sh
# Merges Dependabot's pull requests that passed all checks, and pushes them with the tag of the next patch version.
# That tag starts release.yml, which tests everything again before it publishes. dependabot.yml runs this once a day.
set -eu
cd "$(dirname "$0")/../.."
repo=${GITHUB_REPOSITORY:-nullkelvin/mascaron}
git config user.name 'github-actions[bot]'
git config user.email '41898282+github-actions[bot]@users.noreply.github.com'
start=$(git rev-parse HEAD)

gh api "repos/$repo/pulls?base=main&per_page=100" --jq '.[] | select(.user.login == "dependabot[bot]") | "\(.number) \(.head.sha) \(.head.ref)"' >/tmp/pulls
while read -r number sha branch; do
  # Dependabot writes into its commit how big each step is. For Rust it only comes with breaking versions, and calls 0.38 to 0.39 minor
  ours=$(gh api "repos/$repo/pulls/$number/commits" --jq 'all(.[]; .author.login == "dependabot[bot]" and .commit.verification.verified
    and (.commit.message | contains("update-type: version-update:semver-") and (contains("semver-major") | not)))')
  case "$ours $branch" in
    *" dependabot/cargo/"* | false*) echo "#$number waits for you: a major version, or not only from Dependabot"; continue ;;
  esac
  green=$(gh api "repos/$repo/commits/$sha/check-runs?per_page=100" --jq '[.check_runs[] | select(.conclusion != "skipped")]
    | any(.name == "maker") and all(.conclusion == "success")')
  [ "$green" = true ] || { echo "#$number isn't green"; continue; }
  git fetch --quiet origin "pull/$number/head"
  git merge --quiet --no-ff -m "Merge pull request #$number from $branch" "$sha" || { git merge --abort; echo "#$number doesn't fit on main"; continue; }
  echo "#$number merged"
done </tmp/pulls
[ "$(git rev-parse HEAD)" != "$start" ] || { echo "Nothing to release"; exit 0; }

old=$(python3 tools/release/version.py)
new=${old%.*}.$((${old##*.} + 1))
python3 tools/release/version.py "$new"
for package in players maker; do
  log=$package/dart/CHANGELOG.md
  { printf '## %s\n\n- Updated dependencies.\n\n' "$new"; cat "$log"; } >/tmp/log && cp /tmp/log "$log"
done
maker/build.sh
git commit --quiet --all --message "Version $new"
git tag "$new"
git push --atomic origin HEAD:main "$new"
