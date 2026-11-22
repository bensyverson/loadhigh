#!/bin/sh
# S19: the cycles a sample of the compiled bake loop, measured with gbcli.
# Run: LDH_GBCLI=/path/to/gbcli sh spikes/s19/measure.sh
#
# The span is S0_B5..S0_B5: the top of the per-sample `while` in the emitted
# Render.main (target/s19-asm.txt, or `emit_asm`). One span is one sample.
# Ctrl and the voice count are poked after a 12-frame warm-up, so the ROM is
# one build and S18's RunCase/RunCtrl patching is matched.
set -eu
cd "$(dirname "$0")/../.."
GB=${LDH_GBCLI:-../gbcli/target/debug/gbcli}
ROM=spikes/s19/build/s19.gb
LDH_GBCLI="$GB" cargo run -q -p ldh -- build spikes/s19 >/dev/null
for voices in 1 2; do
    for ctrl in 1 8 16; do
        hex=$(printf '%02X' "$ctrl")
        vhex=$(printf '%02X' "$voices")
        s="s19m-$voices-$ctrl"
        "$GB" sessions rm "$s" >/dev/null 2>&1 || true
        "$GB" run "$ROM" --session "$s" --from boot --frames 12 >/dev/null
        "$GB" poke "wVar_voices=\$$vhex" "wVar_ctrl=\$$hex" --session "$s" >/dev/null
        line=$("$GB" measure "S0_B5..S0_B5" --session "$s" --iterations 32 \
            | grep '^t ')
        echo "voices $voices ctrl $ctrl: $line"
    done
done
