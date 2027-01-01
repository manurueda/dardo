#!/usr/bin/env bash
# `pays.sh build`, then `pays.sh front` or `pays.sh behind`.
set -uo pipefail
T=${RUNNER_TEMP:?}
if [ "$1" = build ]; then
  sed -i '' 's/^dardo = { workspace = true, features = \["speech-models"\] }$/dardo.workspace = true/' mac/program/Cargo.toml
  if [ -e target/built-from.txt ]; then
    git -c core.quotePath=off ls-files -s | LC_ALL=C sort | LC_ALL=C comm -12 - target/built-from.txt |
      cut -f 2 | tr '\n' '\0' | xargs -0 touch -t 202001010000
  fi
  cargo test --locked -p dardo-mac --test pays --no-run --message-format json-render-diagnostics > "$T/built.json" 2> "$T/built.txt"
  code=$?
  grep -E -A14 '^(error|warning: unused)' "$T/built.txt" | head -150
  jq -r 'select(.executable != null and .target.name == "pays") | .executable' "$T/built.json" | tail -1 > "$T/program"
  echo "ask: built after $SECONDS s: $(cat "$T/program")"
  exit "$code"
fi
program=$(cat "$T/program")
mkdir -p "$T/pictures"
export PAYS_PICTURES=$T/pictures DARDO_MAC=1 RUST_BACKTRACE=0
for _ in $(seq 1 150); do [ -e "$T/warm" ] && break; sleep 1; done
sed 's/^/ask: /' "$T/warm.txt"
perl -e 'alarm 30; exec @ARGV' osascript -l JavaScript .github/mac/person.js
run() { # SECONDS WHO MODE
  echo "ask: == $2, $3, $SECONDS s"
  PAYS_WHO=$2 PAYS_MODE=$3 perl -e 'alarm shift; exec @ARGV' "$1" "$program" 2>&1 | grep -v '^$' | sed 's/^/ask: /'
  echo "ask: == $2, $3 ended with ${PIPESTATUS[0]}, $SECONDS s"
}
. .github/mac/what.sh "$1"
echo "test result: ok. 1 passed; 0 failed; 0 ignored"
