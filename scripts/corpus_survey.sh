#!/bin/sh
# Prints every diagnostic `ldh check` gives on the corpus programs, each
# checked alone (fixtures/parse/s4/*.ldh and fixtures/programs/*.ldh), so a checker
# change can be compared before and after:
#   scripts/corpus_survey.sh > before.txt; ...; scripts/corpus_survey.sh | diff before.txt -
set -eu
cd "$(dirname "$0")/.."
cargo build --quiet -p ldh
for f in fixtures/parse/s4/*.ldh fixtures/programs/*.ldh; do
    target/debug/ldh check "$f" 2>&1 | grep -v '^rev ' || true
done
