#!/bin/bash
# The tests of the page where the model is chosen, on a Mac. It ends as cargo ends.
set -u
cargo test --locked -p dardo-ui --lib > said.txt 2>&1; code=$?
grep -E "^test result|FAILED|panicked|^error|pages::model" -A1 said.txt | grep -v "^--$" | cut -c1-260 | tail -40
echo "cargo ended with $code"
exit $code
