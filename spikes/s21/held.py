"""S21: does a note held for 1, 2 and 3 loop slices play the model's samples, with no click at the jump? (SameBoy)

Run: python3 -B -I spikes/s21/held.py [SLICES ...]     # default 1 2 3

From the baked checkpoint, holds pitch 2 (0 semitones, 8,192 Hz: one wave sample is four
samples of the 32,768 Hz recording) with RunSlices = k, records the wave voice alone, and
compares it with `fm.unroll(loop, k)` run through the same level scale. Per 0.05 s window
it reports the correlation with the model; the window holding the jump to the tail
(prefix + k slices) is the one a click would dent. WAVs go to local/s21/held-k.wav.
"""
import os
import sys
import wave

import numpy as np

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
sys.path.insert(0, os.path.join(HERE, "..", "..", "scripts"))
import calibrate as c  # noqa: E402
import fm_instruments as fm  # noqa: E402
import make_data  # noqa: E402

PITCH = 2
OUT_RATE = 32768
RATE = make_data.RATE
WINDOW = RATE // 20             # model samples a window


def model(k: int) -> np.ndarray:
    pad = fm.stretched(fm.PRESETS["pad"], make_data.STRETCH)
    freqs = tuple(fm.NOTES[make_data.ROOT] * 2 ** (n / 12) for n in fm.CHORDS[make_data.QUALITY])
    loop = fm.looped_chord(pad, freqs, RATE, make_data.SLICE)
    hold = loop.start + loop.length
    notes = [fm.render(pad, f, hold, RATE, fm.ALIGN) for f in freqs]
    sums = [sum(v) for v in zip(*notes)]
    peak = max(abs(v) for v in sums)
    levels = fm.quantize([max(-128, min(127, v * 127 // peak)) for v in sums], "round")
    full = fm.Looped(levels, loop.start, loop.length, loop.root_freq, loop.root_freq)
    return np.array(fm.unroll(full, k), dtype=float), loop.start + k * loop.length


def highpass(x: np.ndarray, cutoff: float = 40.0) -> np.ndarray:
    """A one-pole high-pass at the model's rate: the DMG output's AC coupling drifts the level, so compare shapes."""
    a = 1.0 / (1.0 + 2 * np.pi * cutoff / 8224.0)
    y = np.zeros_like(x)
    prev_x = prev_y = 0.0
    for i, v in enumerate(x):
        prev_y = a * (prev_y + v - prev_x)
        prev_x = v
        y[i] = prev_y
    return y


def recording(path: str) -> np.ndarray:
    w = wave.open(path)
    raw = np.frombuffer(w.readframes(w.getnframes()), dtype="<i2").reshape(-1, w.getnchannels())
    mono = raw.mean(axis=1)
    # The stream plays one sample per n/2 ... precisely 2^21 / n Hz at an odd n = 255 (8,224 Hz), not 8,192.
    play_rate = 2097152 / 255
    t = np.arange(0, len(mono) - 1, OUT_RATE / play_rate)
    return np.interp(t, np.arange(len(mono)), mono)


def main(argv):
    ks = [int(a) for a in argv] or [1, 2, 3]
    c.bake_image()
    os.makedirs(c.OUT, exist_ok=True)
    failed = False
    for k in ks:
        want, jump = model(k)
        frames = int((len(want) / RATE + 1.5) * 60)
        wav = os.path.join(c.OUT, f"held-{k}.wav")
        c.sh([c.GB, "run", "--session", c.BAKE, "--at", "baked", "--patch", "RunPat=$00", "--patch", f"RunPitch=${PITCH:02X}",
              "--patch", f"RunSlices=${k:02X}", "--frames", "1"])
        c.sh([c.GB, "run", "--session", c.BAKE, "--frames", str(frames), "--wav", wav, "--channels", "each"])
        got = highpass(recording(os.path.join(c.OUT, f"held-{k}-wave.wav")))
        want = highpass(want)
        # Align: the recording starts at the run's first frame, the note a few samples later.
        n = 12000
        lag = int(np.argmax([np.corrcoef(got[o:o + n], want[:n])[0, 1] if got[o:o + n].std() else -1 for o in range(0, 3000)]))
        seg = got[lag:lag + len(want)]
        print(f"k={k}: model {len(want)} samples ({len(want) / RATE:.2f} s), note starts at recorded sample {lag}, jump at {jump}")
        rows = []
        for w0 in range(0, len(want) - WINDOW, WINDOW):
            a, b = want[w0:w0 + WINDOW], seg[w0:w0 + WINDOW]
            if b.std() == 0 or a.std() == 0:
                rows.append((w0, float("nan")))
                continue
            rows.append((w0, float(np.corrcoef(a, b)[0, 1])))
        loud = [r for r in rows if r[1] == r[1] and want[r[0]:r[0] + WINDOW].std() > 1.0]
        worst = min(loud, key=lambda r: r[1])
        print(f"   {len(loud)} loud windows, median corr {np.median([r[1] for r in loud]):.3f}")
        near = [r for r in rows if abs(r[0] - jump) < WINDOW * 2]
        print(f"   windows {len(rows)}, worst loud-window corr {worst[1]:.3f} at sample {worst[0]}; "
              f"around the jump: {[round(r[1], 3) for r in near]}")
        # Where the release really lands: the model's last 4,000 samples (the tail) against the recording.
        t = want[-4000:]
        end = int(np.argmax([np.corrcoef(got[o:o + 4000], t)[0, 1] if got[o:o + 4000].std() else -1
                             for o in range(0, len(got) - 4000)])) + 4000
        off = end - (lag + len(want))
        verdict = "ok" if abs(off) <= 256 else "FAIL"
        print(f"   release ends {off:+d} samples from the model's end (a slice is {make_data.SLICE}): {verdict}")
        failed |= abs(off) > 256
        tail_after = got[lag + len(want):lag + len(want) + RATE // 2]
        print(f"   after the note ends: max |level| {np.abs(tail_after - np.median(tail_after)).max():.0f}")
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
