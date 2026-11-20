#!/bin/sh
# The pre-release suite: tests too slow for the pre-commit gate, which must
# stay under 30 s warm. Such a test is named `prerelease_…` and carries
# `#[ignore = "pre-release: <why>"]`; the name is the filter, because other
# ignored tests here are red probes waiting on a ruling or a fix.
set -eu
cd "$(dirname "$0")/.."
cargo test --quiet --workspace --no-fail-fast -- --ignored prerelease --test-threads=1
