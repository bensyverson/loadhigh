"""S17f: does the timer pattern land every byte at other odd 2048 - x pitches?

Run: python3 -B -I spikes/s17f/pitches.py [X ...]     # default: the list below

For each X: writes include/pitch.inc, builds, searches the 64 x 4 (RunDelay, RunPad)
settings as calibrate.py does, and prints how many land all 16 bytes and the first one.
Leaves include/pitch.inc at the last X: run make_pitch.py 1793 afterwards.
"""
import os
import subprocess
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import calibrate  # noqa: E402
import make_pitch  # noqa: E402

XS = [1795, 1791, 1789, 1919, 1537, 1025]


def search(x: int) -> list[tuple[int, int]]:
    open(os.path.join(HERE, "include", "pitch.inc"), "w").write(make_pitch.render(x))
    subprocess.run([calibrate.GB, "build", HERE], cwd=calibrate.ROOT, capture_output=True, check=True)
    hits = []
    for delay in range(64):
        for pad in range(4):
            if calibrate.attempt(delay, pad)[0] == 16:
                hits.append((delay, pad))
    return hits


if __name__ == "__main__":
    for x in [int(a) for a in sys.argv[1:]] or XS:
        n = 2048 - x
        p = make_pitch.pattern(x)
        hits = search(x)
        print(f"x={x} n={n} byte {4 * n} T, {n * 8192 // 2048 if False else ''}nops {p['nops']} tma {p['tma']}: "
              f"{len(hits)} of 256 land all 16: {hits[:6]}", flush=True)
