#!/bin/sh
# Brings the chart of the stars up to date, and the pages that name how many there are: docs/readme/stars.sh
# It asks GitHub, through `gh`, when each star came, and keeps the hour and how many, nothing of who gave them.
# When GitHub does not answer, all stays as it is. Without a new star the files are the same to the last byte.
set -eu
cd "$(dirname "$0")/../.."
work=$(mktemp -d)
trap 'rm -rf "${work:?}"' EXIT

gh api --paginate -H 'Accept: application/vnd.github.star+json' 'repos/manurueda/dardo/stargazers?per_page=100' \
  --jq '.[].starred_at[:13]' < /dev/null > "$work/hours" 2> "$work/said" &
asked=$!
# Half a minute is enough: a release waits for this.
(sleep 30 && kill "$asked") > /dev/null 2>&1 &
patience=$!
answered=yes
wait "$asked" 2> /dev/null || answered=
kill "$patience" 2> /dev/null || :
wait "$patience" 2> /dev/null || :

if [ "$answered" ] && [ -s "$work/hours" ]; then
  sort "$work/hours" | uniq -c | awk '{ print $2, $1 }' > docs/readme/stars.txt
  cargo run --quiet --locked -p dardo-readme
else
  echo "GitHub did not say when the stars came: the chart stays as it is" >&2
fi
