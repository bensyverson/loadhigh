"""S22: what estimating the peak from one block in K costs in sound, and saves in time.

Run: python3 -B -I spikes/s22/stride.py [NOTES [VOICE2]]      # S22_PROJECT=local/s22/pluck16 for another chord (make_project.py)

For each stride bakes the chord with the block kernel and a measured peak (the case of an edited patch), and prints the
estimated peak, the frames (60 a second, from boot), and against the exact bake (stride 1): the levels that differ, the
largest error and the gain change in dB. Saves local/s22/stride-NAME-K.wav for every K, to A/B by ear.
"""
import math
import os
import re
import subprocess
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.abspath(os.path.join(HERE, "..", ".."))
sys.path.insert(0, os.path.join(ROOT, "scripts"))
import fm_instruments as fm  # noqa: E402

OUT = os.path.join(ROOT, "local", "s22")
STRIDES = (1, 2, 4, 8, 16, 32)


PROJECT = os.path.abspath(os.path.join(ROOT, os.environ["S22_PROJECT"])) if "S22_PROJECT" in os.environ else HERE
NAME = os.path.basename(PROJECT)


def bake(stride: int, notes: str, voice2: str, head: str) -> tuple[int, int, bytes]:
    out = subprocess.run([sys.executable, "-B", "-I", os.path.join(HERE, "bake.py"), "0", "0", "16", "1", notes, voice2, str(stride), head],
                         capture_output=True, text=True).stdout
    peak = int(re.search(r"^peak (\d+)", out, re.M).group(1))
    frames = int(re.search(r"frame (\d+);", out).group(1))
    sav = open(os.path.join(OUT, "bake.sav"), "rb").read()
    size = len(open(os.path.join(PROJECT, "include", "chord.bin"), "rb").read())
    return peak, frames, sav[0x2000 + 16:0x2000 + size]


def levels(payload: bytes) -> list[int]:
    return [n for b in payload for n in (b >> 4, b & 15)]


def main(argv: list[str]) -> int:
    notes = argv[0] if argv else "3"
    voice2 = argv[1] if len(argv) > 1 else "1"
    head = argv[2] if len(argv) > 2 else "0"
    exact = None
    print("stride | peak  gain dB | frames seconds | levels off  max  rms")
    for k in STRIDES:
        peak, frames, payload = bake(k, notes, voice2, head)
        lv = levels(payload)
        if exact is None:
            exact, exact_peak = lv, peak
        err = [a - b for a, b in zip(lv, exact)]
        rms = (sum(e * e for e in err) / len(err)) ** 0.5
        print(f"{k:6} | {peak:4} {20 * math.log10(exact_peak / peak):+6.2f} | {frames:6} {frames / 60:6.1f} | "
              f"{sum(1 for e in err if e):6} {max(abs(e) for e in err):4} {rms:6.3f}")
        fm.write_wav4(os.path.join(OUT, f"stride-{NAME}-h{head}-{k}.wav"), lv, 8192)
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
