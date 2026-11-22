"""S21: the held, off-grid, chord-change and short-note recordings of the halt-paced engine (SameBoy).

Run: python3 -B -I spikes/s21/scenarios.py

From the baked checkpoint, pitch 2 (0 semitones) held with a scripted action (RunAct, RunCut in
groups of 4 blocks, RunFade): each scenario runs the note and a second after it, counts late
slices (LATE_CHECK) and saves the audio to local/s21/scn-NAME*.wav for Ben to hear. The off-grid
jump is also checked against the model: the unrolled note up to the cut, then the baked tail.
"""
import os
import sys

import numpy as np

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import calibrate as c  # noqa: E402
import held  # noqa: E402
import make_data  # noqa: E402

PITCH = 2
GROUP = 128                     # samples a RunCut unit: 4 blocks of 32

# (name, RunSlices, RunAct, cut in samples from the note's start, RunFade)
SCENARIOS = (
    ("held3", 3, 0, 0, 0),
    ("offgrid-half", 3, 1, 18432, 0),       # prefix 4,800 + 1.67 slices: mid-loop, a third of the way round
    ("offgrid-half-fade", 3, 1, 18432, 1),
    ("short", 3, 1, 2560, 0),               # 0.31 s: before the prefix has finished
    ("short-fade", 3, 1, 2560, 1),
    ("change", 2, 2, 12288, 0),             # a chord change 1.5 s in, to pitch 5 (+5)
    ("change-fade", 2, 2, 12288, 1),
)
CHANGE_PITCH = 5


def main(argv):
    c.bake_image()
    for name, slices, act, cut, fade in SCENARIOS:
        groups = cut // GROUP
        patches = ["--patch", "RunPat=$00", "--patch", f"RunPitch=${PITCH:02X}", "--patch", f"RunSlices=${slices:02X}",
                   "--patch", f"RunAct=${act:02X}", "--patch", f"RunCut=${groups:02X}", "--patch", f"RunFade=${fade:02X}",
                   "--patch", f"RunStep2=${CHANGE_PITCH:02X}"]
        c.sh([c.GB, "run", "--session", c.BAKE, "--at", "baked", *patches, "--frames", "1"])
        want, _ = held.model(slices)
        frames = int((len(want) / make_data.RATE + 1.5) * 60) + (240 if act == 2 else 0)   # a change's note outlasts the old one
        wav = os.path.join(c.OUT, f"scn-{name}.wav")
        c.sh([c.GB, "run", "--session", c.BAKE, "--frames", str(frames), "--wav", wav, "--channels", "each"])
        late = c.read(c.BAKE, "[wLate]")
        line = f"{name}: late slices {late}, pitch id at the end {c.read(c.BAKE, '[wPitch]')}"
        if name.startswith("offgrid") or name.startswith("short"):
            line += "; " + offgrid_check(name, slices, cut)
        print(line)
    return 0


def offgrid_check(name, slices, cut):
    """Correlation of the recording with the model: the unrolled note to the cut, then the baked tail."""
    want, _ = held.model(slices)
    pad = held.fm.stretched(held.fm.PRESETS["pad"], make_data.STRETCH)
    freqs = tuple(held.fm.NOTES[make_data.ROOT] * 2 ** (n / 12) for n in held.fm.CHORDS[make_data.QUALITY])
    loop = held.fm.looped_chord(pad, freqs, make_data.RATE, make_data.SLICE)
    hold = loop.start + loop.length
    tail = want[len(want) - (len(loop.samples) - hold):]
    cut_s = cut + 32                                    # the first block is loaded before the first block end
    ideal = np.concatenate([want[:cut_s], tail])
    got = held.highpass(held.recording(os.path.join(c.OUT, f"scn-{name}-wave.wav")))
    ideal = held.highpass(ideal)
    best = max(range(0, 600), key=lambda o: np.corrcoef(got[o:o + 6000], ideal[:6000])[0, 1])
    seg = got[best:best + len(ideal)]
    w = held.WINDOW
    rows = {}
    for i in range(0, len(ideal) - w, w):
        if ideal[i:i + w].std() > 0.3 and seg[i:i + w].std() > 0:
            rows[i] = float(np.corrcoef(ideal[i:i + w], seg[i:i + w])[0, 1])
    before = [r for i, r in rows.items() if i < cut_s - w]
    after = [r for i, r in rows.items() if i > cut_s + w]
    near = [r for i, r in rows.items() if cut_s - w <= i <= cut_s + 2 * w]
    return (f"model match: median before the cut {np.median(before):.2f}, after {np.median(after):.2f}, "
            f"windows at the cut {[round(r, 2) for r in near]}")


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
