#!/bin/sh
# S17b: the emulator's cases after the loop-bound fix, probed.
# Run: LDH_GBCLI=/path/to/gbcli sh spikes/s17/dmg_check.sh
set -eu
cd "$(dirname "$0")/../.."
GB=${LDH_GBCLI:-../gbcli/target/debug/gbcli}
mkdir -p local/s17
"$GB" run spikes/s17/build/s17.gb --session s17fix-static --from boot \
    --patch 'RunMode=$00' --patch 'RunPitch=$00' --patch 'RunSample=$00' \
    --frames 360 --wav local/s17/fix-static.wav --channels each >/dev/null
"$GB" run spikes/s17/build/s17.gb --session s17fix-timer --from boot \
    --patch 'RunMode=$01' --patch 'RunPitch=$00' --patch 'RunSample=$00' \
    --frames 360 --wav local/s17/fix-timer.wav --channels each >/dev/null
"$GB" run spikes/s17/build/s17.gb --session s17fix-pad --from boot \
    --patch 'RunMode=$01' --patch 'RunPitch=$00' --patch 'RunSample=$01' \
    --frames 360 --wav local/s17/fix-pad.wav --channels each >/dev/null
python3 - <<'PY'
import sys, math
sys.path.insert(0, "scripts")
import wav_probe
for name in ("static", "timer", "pad"):
    s, r = wav_probe.read_wav(f"local/s17/fix-{name}.wav")
    w = wav_probe.select(s, r, 1.0, 2.0)
    cells = []
    t = 0.5
    while t < 2.5:
        x = s[int(t * r):int((t + 0.02) * r)]
        cells.append(f"{1000 * math.sqrt(sum(v * v for v in x) / len(x)):.0f}")
        t += 0.02
    print(f"{name}: buzz256 {wav_probe.buzz_db(w, r, 256.0, 3):+.1f} dB  "
          f"env2Hz {wav_probe.buzz_db(wav_probe.select(s, r, 1.0, 4.0), r, 2.0, 1):+.1f} dB")
    print("   rms/20ms 0.5-2.5s:", " ".join(cells))
PY
