"""S22: how often does each voice of the baked chord repeat? (the tiling lever's premise)

Run: python3 -B -I spikes/s22/periods.py

S21's slice is 8,192 samples because every phase step is a multiple of 8. The lever "render
one period a note and tile it" pays only if a voice repeats sooner than the slice, so this
prints each voice's carrier and modulator period (65536 / gcd(step, 65536)) for the C major
chord at the S21 settings. The waveform repeats only when both accumulators are back at 0.
"""
import math
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(HERE, "..", "..", "scripts"))
import fm_instruments as fm  # noqa: E402

RATE, STRETCH, SLICE = 8192, 0.4, 8192


def period(step: int) -> int:
    return 65536 // math.gcd(step, 65536)


def main() -> int:
    pad = fm.stretched(fm.PRESETS["pad"], STRETCH)
    worst = 0
    for semitones in fm.CHORDS["major"]:
        freq = fm.NOTES["C4"] * 2 ** (semitones / 12)
        for i, (car, mod) in enumerate(fm.voice_incs(pad, freq, RATE, fm.ALIGN)):
            p = max(period(car), period(mod))
            worst = max(worst, p)
            print(f"+{semitones:<2} voice {i}: carrier {car:5} (period {period(car):5}), "
                  f"modulator {mod:5} (period {period(mod):5}), voice repeats every {p}")
    print(f"slice {SLICE}; the shortest tile that covers every voice is {worst}")
    return 0 if worst < SLICE else 1


if __name__ == "__main__":
    sys.exit(main())
