"""S22: the bake's time across the levers, one run each (SameBoy).

Run: python3 -B -I spikes/s22/matrix.py

Runs bake.py for every (budget, peak, ctrl) cell below and prints a table: the frame the bake
finished at (60 frames a second), the lag frames (the boot's arena validation adds a few), and
how many levels differ from the model. A cell with a lagged bake frame beyond the boot's is a
budget too high for lag 0.
"""
import os
import re
import subprocess
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
CELLS = [(200, 1, 1), (200, 1, 2), (200, 1, 4), (200, 1, 8), (200, 1, 16),
         (200, 0, 1), (200, 0, 8), (240, 1, 1), (240, 1, 8), (240, 0, 8), (255, 1, 8)]


def main() -> int:
    print("budget peak ctrl | frames  seconds | lag | levels off model")
    for budget, peak, ctrl in CELLS:
        out = subprocess.run([sys.executable, "-B", "-I", os.path.join(HERE, "bake.py"), str(budget), str(peak), str(ctrl)],
                             capture_output=True, text=True).stdout
        frames = re.search(r"frame (\d+);", out)
        lag = re.search(r"lag=(\d+)", out)
        diff = re.search(r"levels differing (\d+) of (\d+)", out)
        exact = "bytes differing from chord.bin: 0 " in out
        f = int(frames.group(1)) if frames else 0
        print(f"{budget:6} {'preset' if peak else 'measured':8} {ctrl:2} | {f:6} {f / 60:7.1f} | {lag.group(1) if lag else '?':>3} | "
              f"{'0 (byte-identical)' if exact else (diff.group(1) if diff else '?')}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
