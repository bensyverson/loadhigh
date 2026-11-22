"""S17f: finds glitches in a streamed sine by subtracting each loop from the next.

Run: python3 -B -I spikes/s17f/glitch.py FILE.wav [START_S [SECONDS]]

The sine stream's data repeats exactly every 4,096 samples (4,096 * 510 T = 0.498047 s
of the console's time), so a recording minus itself one loop later holds only noise
and whatever the stream did differently from one loop to the next: a late or missed
write, whatever the content. The shift is searched +-3 samples per window (the
recorder's clock is not the console's). Prints the residual's RMS per 10 ms window
as a share of the signal's RMS, and the windows over a threshold: when, and how big.
"""
import math
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(HERE, "..", "..", "scripts"))
import wav_probe  # noqa: E402

LOOP_S = 4096 * 510 / 4194304


def analyze(path, start=2.0, seconds=6.0, win_s=0.010, thresh=0.25, quiet=False):
    s, r = wav_probe.read_wav(path)
    shift = LOOP_S * r
    w = int(win_s * r)
    rms_sig = math.sqrt(sum(x * x for x in s[int(start * r):int((start + seconds) * r)]) / (seconds * r))
    out = []
    i0 = int(start * r)
    k = 0
    while i0 + (k + 1) * w + int(shift) + 4 < min(len(s), int((start + seconds) * r) + int(shift) + 8):
        a = i0 + k * w
        best = None
        for d in range(-3, 4):
            b = a + int(round(shift)) + d
            e = sum((s[a + j] - s[b + j]) ** 2 for j in range(w)) / w
            if best is None or e < best:
                best = e
        out.append(math.sqrt(best) / rms_sig)
        k += 1
    med = sorted(out)[len(out) // 2]
    bad = [(round(start + k * win_s, 3), round(v, 2)) for k, v in enumerate(out) if v > thresh]
    if not quiet:
        print(f"{os.path.basename(path)}: {len(out)} windows of {win_s * 1000:.0f} ms; residual/signal median {med:.3f}, "
              f"max {max(out):.2f}; {len(bad)} windows over {thresh}")
        print("  events:", bad[:40])
    return out, bad


if __name__ == "__main__":
    a = sys.argv
    analyze(a[1], float(a[2]) if len(a) > 2 else 2.0, float(a[3]) if len(a) > 3 else 6.0)
