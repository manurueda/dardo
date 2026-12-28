#!/bin/sh
# Draws the chart of the stars at the end of the README: docs/readme/stars.sh FOLDER
# It asks GitHub, through `gh`, when each star came, and keeps the hour and how many, nothing of who gave them. In the folder
# are then stars.txt and the chart, light and dark. When no star came since the last time it draws nothing.
# Nobody has to call it: .github/workflows/stars.yml does, with every star.
set -eu
[ $# = 1 ] || { echo "say in which folder: docs/readme/stars.sh FOLDER" >&2; exit 2; }
mkdir -p "$1"
to=$(cd "$1" && pwd)
cd "$(dirname "$0")/../.."
new=$to/stars.new
trap 'rm -f "$new"' EXIT

gh api --paginate -H 'Accept: application/vnd.github.star+json' 'repos/manurueda/dardo/stargazers?per_page=100' \
  --jq '.[].starred_at[:13]' < /dev/null > "$new"
# An answer without any would take the whole chart away.
[ -s "$new" ] || { echo "GitHub did not say when the stars came: the chart stays as it is" >&2; exit 1; }
hours=$(sort "$new" | uniq -c | awk '{ print $2, $1 }')
if [ "$hours" = "$(cat "$to/stars.txt" 2> /dev/null || :)" ]; then
  echo "no new star"
  exit
fi
echo "$hours" > "$to/stars.txt"
cargo run --quiet --locked -p dardo-readme -- stars "$to"
echo "drawn: $(echo "$hours" | awk '{ all += $2 } END { print all }') stars"
