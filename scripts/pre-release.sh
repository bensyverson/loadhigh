#!/bin/sh
# The pre-release suite: tests too slow for the pre-commit gate, which must
# stay under 30 s warm. Such a test is named `prerelease_…` and carries
# `#[ignore = "pre-release: <why>"]`; the name is the filter, because other
# ignored tests here are red probes waiting on a ruling or a fix.
#
# Two passes. The result probes (a built ROM compared with the interpreter,
# a scan of a corpus) run in parallel: one build of every test binary, then
# one `cargo test -p <crate>` per crate that has such a test, in two phases
# (review rv224 F1: all nine at once trip `ldh test`'s and gbcli's 60 s
# wall guards on an idle 18-CPU machine, reporting a stop that "isn't
# reproducible"; the two gbcli-heavy crates together stay green), each
# crate's output kept and printed in crate order. The timing probes, named
# `prerelease_timing_…` (each asserts a wall-time bound or a linearity
# ratio), run one at a time after, since a busy core fails them by chance.
# Both passes run and the script fails if either does. `PRERELEASE_PASS=result`
# or `=timing` runs one pass alone (to time it).
[ -n "${ZSH_VERSION:-}" ] && exec sh "$0" "$@"   # zsh does not split $crates
set -u
# The example games are checked only where LDH_GBCLI names a gbcli; the
# commit hook leaves it unset to stay under its time limit, so set it here.
: "${LDH_GBCLI:=$(command -v gbcli)}"
[ -n "$LDH_GBCLI" ] || { echo "pre-release: no gbcli (set LDH_GBCLI)" >&2; exit 1; }
export LDH_GBCLI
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

# One crate's result pass, its exit written beside its log.
run_crate() {
    (
        cargo test --quiet -p "$1" --no-fail-fast -- --ignored prerelease --skip prerelease_timing \
            >"$logs/$1.log" 2>&1
        echo $? >"$logs/$1.status"
    ) &
}

# The crates whose result probes hold gbcli's and `ldh test`'s wall guards
# run together in their own phase, alone with each other (rv224 F1: the
# pair is green at 232 s; nine crates at once fail their own guards).
heavy=" ldh ldh-oracle "
light=
for c in $crates; do
    case $heavy in *" $c "*) ;; *) light="$light $c" ;; esac
done

for c in $light; do
    run_crate "$c"
done
wait
for c in $crates; do
    case $heavy in *" $c "*) run_crate "$c" ;; esac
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

# The warm tests that reach further with a gbcli (the example games'
# frozen assembly and corpus checks), which no commit has run.
if [ "$pass" != timing ]; then
    cargo test --quiet -p ldh --no-fail-fast || status=1
fi

if [ "$pass" != result ]; then
    cargo test --quiet --workspace --no-fail-fast -- --ignored prerelease_timing --test-threads=1 || status=1
fi
exit "$status"
