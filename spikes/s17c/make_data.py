"""Writes S17c's four packed samples: the tone and the pad at 8 kHz and at 4 kHz.

Run: python3 -B -I spikes/s17c/make_data.py

The A/B has to compare the reload's gate, not the sampling, so the tone is
1,024 Hz at 8,192 Hz and 512 Hz at 4,096 Hz: eight samples a cycle either way,
four cycles in the wave voice's 32 samples. The pad is the same C4 major chord
at the same envelope times, so the 4 kHz one is the 8 kHz one resampled: its
envelopes are halved and its slice is 4,096 samples (1 s at either rate).

`tone8k.bin` and `pad8k.bin` are byte-identical to S17's `tone.bin` and
`chord.bin`; this script asserts it when that folder's copies are present.
"""

import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
SCRIPTS = os.path.join(HERE, "..", "..", "scripts")
sys.path.insert(0, SCRIPTS)
import fm_instruments as fm  # noqa: E402

TONE_8K = 1024
TONE_SECONDS = 0.5
RATE_8K = 8192
RATE_4K = 4096
SLICE_8K = 8192
SLICE_4K = 4096


def tone(hz: int, rate: int) -> bytes:
    import math

    total = round(TONE_SECONDS * rate)
    signal = [round(127 * math.sin(2 * math.pi * hz * i / rate)) for i in range(total)]
    loop = fm.Looped(signal, start=0, length=total, freq=hz, root_freq=hz)
    return fm.pack_file(loop, rate)


def chord(rate: int, slice_len: int, stretch: float) -> tuple[bytes, fm.Looped, fm.Instrument, tuple[float, ...]]:
    """The pad at `stretch`: 0.4 at 8,192 Hz and 0.2 at 4,096 Hz are the same times."""
    inst = fm.stretched(fm.PRESETS["pad"], stretch)
    freqs = tuple(fm.NOTES["C4"] * 2 ** (n / 12) for n in fm.CHORDS["major"])
    loop = fm.looped_chord(inst, freqs, rate, slice_len)
    return fm.pack_file(loop, rate), loop, inst, freqs


def main() -> int:
    out = os.path.join(HERE, "include")
    os.makedirs(out, exist_ok=True)
    files = {
        "tone8k.bin": tone(TONE_8K, RATE_8K),
        "tone4k.bin": tone(TONE_8K // 2, RATE_4K),
    }
    pad8, loop8, _, _ = chord(RATE_8K, SLICE_8K, 0.4)
    pad4, loop4, inst4, freqs4 = chord(RATE_4K, SLICE_4K, 0.2)
    files["pad8k.bin"] = pad8
    files["pad4k.bin"] = pad4
    for name, data in files.items():
        with open(os.path.join(out, name), "wb") as f:
            f.write(data)

    # The 8 kHz files are S17's, byte for byte, so the A/B's 8 kHz side is the
    # ROM S17b recorded.
    s17 = os.path.join(HERE, "..", "s17", "include")
    for mine, theirs in (("tone8k.bin", "tone.bin"), ("pad8k.bin", "chord.bin")):
        path = os.path.join(s17, theirs)
        if os.path.exists(path):
            same = open(path, "rb").read() == files[mine]
            print(f"{mine} == s17/{theirs}: {same}")
            assert same, (mine, theirs)

    start, slice_, total, rate, root = fm.unpack_header(pad8)
    print(f"pad 8k: prefix {start}, slice {slice_}, total {total}, {len(pad8)} B, root {root / 1000:.2f} Hz")
    start, slice_, total, rate, root = fm.unpack_header(pad4)
    errs = fm.interval_errors(inst4, freqs4, RATE_4K, SLICE_4K)
    print(f"pad 4k: prefix {start}, slice {slice_}, total {total}, {len(pad4)} B, root {root / 1000:.2f} Hz; "
          f"worst interval error {max(abs(e) for e in errs):.1f} cents")
    print(f"a chord pad: {len(pad8)} B at 8 kHz, {len(pad4)} B at 4 kHz; "
          f"the 24,064-B arena holds {24064 // len(pad8)} at 8 kHz, {24064 // len(pad4)} at 4 kHz")
    for name, data in files.items():
        print(f"  {name}: {len(data)} B")
    return 0


if __name__ == "__main__":
    sys.exit(main())
