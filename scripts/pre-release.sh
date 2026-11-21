#!/bin/sh
# The pre-release suite: tests too slow for the pre-commit gate, which must
# stay under 30 s warm. Such a test is named `prerelease_…` and carries
# `#[ignore = "pre-release: <why>"]`; the name is the filter, because other
# ignored tests here are red probes waiting on a ruling or a fix.
#
# Two passes. The result probes (a built ROM compared with the interpreter,
# a scan of a corpus) run in parallel: one build of every test binary, then
# one `cargo test -p <crate>` per crate that has such a test, all at once
# (cargo runs a workspace's binaries one after another, so one crate's few
# slow probes would leave the other cores idle), each crate's output kept
# and printed in crate order. The timing probes, named
# `prerelease_timing_…` (each asserts a wall-time bound or a linearity
# ratio), run one at a time after, since a busy core fails them by chance.
# Both passes run and the script fails if either does. `PRERELEASE_PASS=result`
# or `=timing` runs one pass alone (to time it).
set -u
pass=${PRERELEASE_PASS:-both}
cd "$(dirname "$0")/.."
status=0

# One build for every pass, so the per-crate runs below only launch.
cargo test --quiet --workspace --no-run || exit 1

# The crates with a prerelease test, found the way the filter finds them.
crates=$(grep -rl 'fn prerelease_' crates/*/src crates/*/tests 2>/dev/null |
    cut -d/ -f2 | sort -u)

logs=$(mktemp -d "${TMPDIR:-/tmp}/ldh-prerelease.XXXXXX")
trap 'rm -rf "$logs"' EXIT

[ "$pass" = timing ] && crates=
for c in $crates; do
    (
        cargo test --quiet -p "$c" --no-fail-fast -- --ignored prerelease --skip prerelease_timing \
            >"$logs/$c.log" 2>&1
        echo $? >"$logs/$c.status"
    ) &
done
wait

for c in $crates; do
    echo "== $c"
    cat "$logs/$c.log"
    [ "$(cat "$logs/$c.status")" = 0 ] || {
        echo "== $c FAILED"
        status=1
    }
done

if [ "$pass" != result ]; then
    cargo test --quiet --workspace --no-fail-fast -- --ignored prerelease_timing --test-threads=1 || status=1
fi
exit "$status"
