#!/bin/sh
# Spike S8 (design part 10): times `ldh check` and a 600-tick `ldh test`
# with the release build, each the mean of N runs (default 20), after one
# warm-up run (the first run of a new binary pays macOS's XProtect scan).
# Usage: scripts/s8_timing.sh [N]. Prints the load average first, since
# figures taken on a busy machine read slow.
set -eu
n=${1:-20}
cd "$(dirname "$0")/.."
cargo build -q --release -p ldh
ldh=./target/release/ldh
echo "load: $(sysctl -n vm.loadavg)"
mean() {
    label=$1
    shift
    "$@" >/dev/null 2>&1 || true
    start=$(python3 -I -c 'import time; print(time.perf_counter())')
    i=0
    while [ "$i" -lt "$n" ]; do
        "$@" >/dev/null 2>&1 || true
        i=$((i + 1))
    done
    python3 -I -c "import time,sys; print(f'{sys.argv[1]}: {(time.perf_counter() - float(sys.argv[2])) / int(sys.argv[3]) * 1000:.1f} ms mean of {sys.argv[3]}')" "$label" "$start" "$n"
}
printf 'game G { target: dmg, edition: 1 }\nscene S { wait 1 }\nstart S\n' >target/s8-baseline.ldh
mean "check a 3-line game (start-up baseline)" "$ldh" check target/s8-baseline.ldh
mean "check fixtures/parse/s4/rpg.ldh ($(wc -l <fixtures/parse/s4/rpg.ldh | tr -d ' ') lines)" "$ldh" check fixtures/parse/s4/rpg.ldh
mean "check the S4 corpus (fixtures/parse/s4/) as one run per file, all $(cat fixtures/parse/s4/*.ldh | wc -l | tr -d ' ') lines" sh -c 'for f in fixtures/parse/s4/*.ldh; do "$0" check "$f"; done' "$ldh"
for f in fixtures/parse/s4/*.ldh; do
    mean "check $f ($(wc -l <"$f" | tr -d ' ') lines)" "$ldh" check "$f"
done
mean "test examples/rpg/rpg.ldh (all tests)" "$ldh" test examples/rpg/rpg.ldh
mean "test examples/rpg/rpg.ldh S8 (600 ticks)" "$ldh" test examples/rpg/rpg.ldh --only S8
