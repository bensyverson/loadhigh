#!/bin/sh
# The pre-release suite: tests too slow for the pre-commit gate, which must
# stay under 30 s warm. Such a test is named `prerelease_…` and carries
# `#[ignore = "pre-release: <why>"]`; the name is the filter, because other
# ignored tests here are red probes waiting on a ruling or a fix.
#
# Two passes. The result probes (a built ROM compared with the interpreter,
# a scan of a corpus) run in parallel on every core. The timing probes, named
# `prerelease_timing_…` (each asserts a wall-time bound or a linearity ratio),
# run one at a time, since a busy core fails them by chance. Both passes run
# and the script fails if either does.
set -u
cd "$(dirname "$0")/.."
status=0
cargo test --quiet --workspace --no-fail-fast -- --ignored prerelease --skip prerelease_timing || status=1
cargo test --quiet --workspace --no-fail-fast -- --ignored prerelease_timing --test-threads=1 || status=1
exit "$status"
