#!/usr/bin/env python3
"""S23's listening test: where does the loop's slice snap start to sound out of tune?

For each tonic C1 to C5 and two voicings (a major triad, 0/4/7, and a 3rd-and-7th, 0/4/10),
renders the pad twice: increments snapped to a multiple of 8 (what the device must do, so
the 8,192-sample slice loops) and unsnapped (ideal tuning, not seamless; for comparison).
Writes WAVs under --out and prints each chord's interval error in cents.

    python3 -B -I spikes/s22/range_test.py [--out local/s22/range]
"""
import math
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(HERE, "..", "..", "scripts"))
import fm_instruments as fm  # noqa: E402

RATE = 8192
STRETCH = 0.4
SLICES = 2                      # slices of sustain a clip plays
TONICS = {"C1": 24, "C2": 36, "C3": 48, "C4": 60, "C5": 72}   # MIDI
VOICINGS = {"major": (0, 4, 7), "3rd-7th": (0, 4, 10)}


def midi_freq(n: int) -> float:
    return 440.0 * 2 ** ((n - 69) / 12)


def render_chord(inst: fm.Instrument, freqs: tuple[float, ...], align: int) -> list[int]:
    start = fm.settle_samples(inst)
    hold = start + SLICES * fm.LOOP_SLICE
    notes = [fm.render(inst, f, hold, RATE, align) for f in freqs]
    return fm.mix_signals(notes, normalize=True)


def main(argv: list[str]) -> int:
    out = argv[argv.index("--out") + 1] if "--out" in argv else "local/s22/range"
    os.makedirs(out, exist_ok=True)
    inst = fm.stretched(fm.PRESETS["pad"], STRETCH)
    print(f"{'tonic':<6}{'voicing':<9}{'car inc':>8}{'snap cents':>11}  interval error (cents) per note above the tonic")
    for name, midi in TONICS.items():
        for vname, offsets in VOICINGS.items():
            freqs = tuple(midi_freq(midi + o) for o in offsets)
            for tag, align in (("snapped", fm.ALIGN), ("ideal", 1)):
                path = os.path.join(out, f"{name}-{vname}-{tag}.wav")
                fm.write_wav16(path, render_chord(inst, freqs, align), RATE)
            car = fm.phase_inc(freqs[0], RATE)
            root_cents = 1200 * math.log2(fm._root_freq(inst, freqs[0], RATE, fm.ALIGN) / freqs[0])
            errs = ", ".join(f"{e:+.1f}" for e in fm.interval_errors(inst, freqs))
            print(f"{name:<6}{vname:<9}{car:>8}{root_cents:>+11.1f}  {errs}")
    print(f"wrote {len(TONICS) * len(VOICINGS) * 2} clips to {out}")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
