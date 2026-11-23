"""S23: what "C-lite" would sound like: the audition's preview loop multiplied by the real amp envelope, 4-bit.

Run: python3 -B -I spikes/s22/audition_model.py [OUT_DIR]     (default local/s22)

The same chord and preview loop as audition_check's clips (the preview patch at 256-sample slice, scaled to full range),
repeated for the note's hold (attack + decay + the contour's 16 held steps = 2,048 samples) and then the release, each
sample times the first voice's amp envelope (amp * amp >> 8, as the render does) and rounded to 4 bits. The device routine
would do exactly this multiply per sample (one 8x8 product and a pack), so this is its output, not an approximation of it.
Writes audition-C-pad.wav and audition-C-pluck16.wav at 8,192 Hz (4-bit, the rate the wave voice plays).
"""
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.abspath(os.path.join(HERE, "..", ".."))
sys.path.insert(0, HERE)
sys.path.insert(0, os.path.join(ROOT, "scripts"))
import fm_instruments as fm  # noqa: E402
import make_data  # noqa: E402
import records  # noqa: E402

LOOP = 256
HELD = records.CONTOUR_GATE * records.CONTOUR_STEP


def clip(inst: fm.Instrument, tonic: int, offsets: tuple[int, ...]) -> list[int]:
    prev = records.preview_patch(inst)
    hold, _ = records.lengths(prev, LOOP)
    align = records.align_of(LOOP)
    notes = [fm.render(prev, records.midi_freq(tonic + o), hold, records.RATE, align) for o in offsets]
    sums = [sum(v) for v in zip(*notes)]
    peak = max(abs(v) for v in sums)
    loop = [max(-128, min(127, v * 127 // peak)) for v in sums][hold - LOOP - 16:hold - 16]   # one settled slice
    amp = inst.voices[0].amp
    gate = amp.attack + amp.decay + HELD
    out = []
    for n in range(gate + amp.release):
        level = fm.env_level(amp, n, gate)
        out.append(loop[n % LOOP] * (level * level >> 8) >> 8)
    return fm.quantize(out, "round")


def main(argv: list[str]) -> int:
    out = argv[0] if argv else os.path.join(ROOT, "local", "s22")
    os.makedirs(out, exist_ok=True)
    pad = fm.stretched(fm.PRESETS["pad"], make_data.STRETCH)
    for name, inst in (("pad", pad), ("pluck16", make_data.PLUCK16)):
        levels = clip(inst, 60, (0, 4, 7))
        fm.write_wav4(os.path.join(out, f"audition-C-{name}.wav"), levels + [8] * 8192, records.RATE)
        print(f"{name}: {len(levels)} samples ({len(levels) / records.RATE:.2f} s), levels {min(levels)}..{max(levels)}")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
