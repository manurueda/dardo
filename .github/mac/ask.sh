#!/bin/bash
# The mended benchmark on a Mac, some times: how near each order comes to what it may compute.
sysctl -n machdep.cpu.brand_string hw.ncpu
rustup toolchain install 1.96.1 --profile minimal > /dev/null 2>&1
rustup default 1.96.1 > /dev/null 2>&1
cargo test --locked -p dardo-score --test speed --no-run 2>&1 | tail -3
failed=0
for time in 1 2 3 4 5; do
  began=$SECONDS
  cargo test --locked -p dardo-score --test speed -- --nocapture > /tmp/said.txt 2>&1 || failed=$((failed + 1))
  echo "time $time: $((SECONDS - began)) s, $failed failed until now"
  grep -E "test result|panicked| off: | on: |too long" /tmp/said.txt | head -20
  awk -F': ' '/ ms, and at most / { split($2, n, " ms, and at most "); printf "%.2f %s\n", n[1] / n[2], $1 }' /tmp/said.txt | sort -rn | head -4
done
[ "$failed" = 0 ]
