#!/bin/sh
# S18: the cycles a sample, measured with gbcli.
# Run: LDH_GBCLI=/path/to/gbcli sh spikes/s18/measure.sh
set -eu
cd "$(dirname "$0")/../.."
GB=${LDH_GBCLI:-../gbcli/target/debug/gbcli}
ROM=spikes/s18/build/s18.gb
"$GB" build spikes/s18 >/dev/null
for case in 0 2; do
    for ctrl in 1 8 16; do
        hex=$(printf '%02X' "$ctrl")
        s="s18m-$case-$ctrl"
        "$GB" run "$ROM" --session "$s" --from boot --patch "RunCase=\$$case" \
            --patch "RunCtrl=\$$hex" --frames 2 >/dev/null
        line=$("$GB" measure "BlockTop..BlockTop" --session "$s" --iterations 32 \
            | grep '^t ')
        echo "case $case ctrl $ctrl: $line"
    done
done
