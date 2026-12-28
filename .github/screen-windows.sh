#!/usr/bin/env bash
# The tests of the program on the desktop of this Windows. A process for each, for
# some of it Windows is told only once.
set -uo pipefail
export DARDO_WINDOWS_E2E=1
e2e() { cargo test --locked -p dardo-windows --no-default-features --test e2e_windows -- "$@"; }
tests=$(e2e --list --format terse | tr -d '\r' | sed -n 's/: test$//p')
[ -n "$tests" ] || { echo "no test is listed"; exit 1; }
failed=
for test in $tests; do
  e2e --exact "$test" --nocapture || failed="$failed $test"
done
# Its pictures of this screen have tests of their own, beside the code.
cargo test --locked -p dardo-windows --no-default-features --lib capture -- --nocapture || failed="$failed capture"
[ -z "$failed" ] || { echo "failed:$failed"; exit 1; }
