"""Writes the S18 ROM's tables and the samples it must reproduce.

Run: python3 -B -I spikes/s18/make_data.py

Everything here is derived from scripts/fm_instruments.py, which is the
specification: the sine table, the quarter-square table, each case's phase
steps and envelope lengths, and the packed levels the ROM has to produce
byte for byte.
"""

import os
import struct
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
SCRIPTS = os.path.join(HERE, "..", "..", "scripts")
sys.path.insert(0, SCRIPTS)
import fm_instruments as fm  # noqa: E402

RATE = fm.RATE  # 8,000 Hz: the rate the plan settled on

# The pad at the production envelope stretch (0.4) at C3 and C4, and the lead
# at its own envelope lengths at C4. The holds reach past attack and decay (so
# the sustain and the release are in the compare) and keep the packed buffer
# inside the DMG's 8 KB of WRAM.
CASES = [
    ("pad-C3", fm.stretched(fm.PRESETS["pad"], 0.4), fm.NOTES["C3"], 6000),
    ("pad-C4", fm.stretched(fm.PRESETS["pad"], 0.4), fm.NOTES["C4"], 6000),
    ("lead-C4", fm.PRESETS["lead"], fm.NOTES["C4"], 4000),
]

# T[-638] .. T[637]: T[x] = x*x//4. Shifts are handled by the ROM; the low
# 16 bits are what a multiply needs, since the modulation's product is added
# modulo 65536 anyway.
SQUARE_LO = -638
SQUARE_HI = 637


def square_words(xs: range) -> bytes:
    return struct.pack(f"<{len(xs)}H", *[(x * x // 4) & 0xFFFF for x in xs])


def sine_bytes() -> bytes:
    return bytes(v & 0xFF for v in fm.SINE)


def quarter_square_holds() -> None:
    """The identities the ROM's multiplies rest on; a failure here is a wrong table."""
    t = {}
    for x in range(SQUARE_LO, SQUARE_HI + 1):
        t[x] = x * x // 4
    for a in range(-128, 128):
        for b in range(0, 439):  # a modulator sample times the doubled index
            want = (a * b) & 0xFFFF
            got = (t[a + b] - t[a - b]) & 0xFFFF
            assert got == want, (a, b, got, want)
    for c in range(-128, 128):
        for amp in range(0, 254):
            want = c * amp
            got = t[c + amp] - t[c - amp]
            assert got == want, (c, amp, got, want)


def env_words(env: fm.Env) -> bytes:
    """attack, decay, sustain, release: the ROM steps the envelopes itself."""
    return struct.pack("<HHBH", env.attack, env.decay, env.sustain, env.release)


def case_bytes(inst: fm.Instrument, freq: float, hold: int) -> bytes:
    out = bytearray()
    incs = fm.voice_incs(inst, freq, RATE)
    assert len(incs) == len(inst.voices)
    out += struct.pack("<BHH", len(incs), hold + inst.release, hold)
    for v, (car, mod) in zip(inst.voices, incs):
        out += struct.pack("<HHB", car, mod, v.index)  # the ROM reads car, mod, index
        out += env_words(v.amp) + env_words(v.idx)
    return bytes(out)


def expected(inst: fm.Instrument, freq: float, hold: int) -> bytes:
    """The levels the ROM must write, packed two a byte, high nibble first."""
    signal = fm.render(inst, freq, hold, RATE)
    return fm.pack_bytes(fm.quantize(signal, "round"))


def main() -> int:
    out = os.path.join(HERE, "include")
    os.makedirs(out, exist_ok=True)
    quarter_square_holds()
    with open(os.path.join(out, "sine.bin"), "wb") as f:
        f.write(sine_bytes())
    # The negative half first, then T[0]: the ROM adds 2*x to Square0, so the
    # two labels have to sit 1,276 bytes apart.
    neg = square_words(range(SQUARE_LO, 0))
    pos = square_words(range(0, SQUARE_HI + 1))
    with open(os.path.join(out, "square-neg.bin"), "wb") as f:
        f.write(neg)
    with open(os.path.join(out, "square-pos.bin"), "wb") as f:
        f.write(pos)
    cases = bytearray()
    for i, (name, inst, freq, hold) in enumerate(CASES):
        record = case_bytes(inst, freq, hold)
        cases += record
        levels = expected(inst, freq, hold)
        with open(os.path.join(out, f"expect{i}.bin"), "wb") as f:
            f.write(levels)
        total = hold + inst.release
        print(
            f"{i} {name}: {len(inst.voices)} voices, {len(record)} B of constants, "
            f"{total} samples, {len(levels)} B of packed levels"
        )
    with open(os.path.join(out, "cases.bin"), "wb") as f:
        f.write(bytes(cases))
    sizes = {
        "sine.bin": 256,
        "square-neg.bin": 638 * 2,
        "square-pos.bin": 638 * 2,
        "cases.bin": len(cases),
    }
    for name, size in sizes.items():
        got = os.path.getsize(os.path.join(out, name))
        assert got == size, (name, got, size)
        print(f"{name}: {got} B")
    return 0


if __name__ == "__main__":
    sys.exit(main())
