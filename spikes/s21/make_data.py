"""Writes the S21 ROM's constants: the chord's case records, its header, the
mixed peak, the patch hash, and the pattern's pitch table.

Run: python3 -B -I spikes/s21/make_data.py

`scripts/fm_instruments.py` is the specification. The bake is the app's target:
the pad at envelope stretch 0.4, a C4 major chord, an 8,192-sample slice, at
8,192 Hz — the sample S20 streamed (17,792 samples, 8,912 B stored). This script
writes that sample as `chord.bin` (what the ROM's bake must reproduce byte for
byte) and the ROM's side of it:

  chord.inc    DEFs: header fields, the mixed peak the bake normalizes by, the
               patch hash, the per-note case records, and the pattern's pitches.
  chord.bin    the packed file: a 16-byte LDP1 header, then two 4-bit levels a
               byte (high nibble first).
  expect.bin   chord.bin's payload alone, for a byte compare against SRAM.

A case record is S18's 43 bytes (voices, total, hold; then a voice's carrier,
modulator, index and its two envelope records), so the ROM's render loop is
S18's unchanged. The bake renders each of the three notes with it, sums them,
and scales by the peak — exactly `looped_chord`'s mix.
"""

import math
import os
import struct
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
SCRIPTS = os.path.join(HERE, "..", "..", "scripts")
sys.path.insert(0, SCRIPTS)
import fm_instruments as fm  # noqa: E402

RATE = 8192                     # the plan's rate (S17's finding: 8,192, not 8,000)
STRETCH = 0.4                   # Ben's ear (project/2026-11-21-synth-spike-plan.md ▸ Decided)
SLICE = 8192                    # samples; the repeating part of the looped chord
QUALITY = "major"
ROOT = "C4"

CHORD_PATCH = f"pad:{ROOT}{QUALITY}:stretch{STRETCH}:slice{SLICE}:rate{RATE}"
FNV_BASIS = 0x811C9DC5
FNV_PRIME = 0x01000193

# The pattern: 16 steps of semitones above the chord's root, one slice a note.
PATTERN = (0, 0, 4, 4, 7, 7, 12, 7, 4, 4, 0, -5, -3, 0, 3, 5)
STEP_FRAMES = 132              # frames a step: just past a 1-slice note's 2.17 s
NOTE_SLICES = 1                # loop slices a pattern note plays before its tail

# The timer's clocks, as (TAC value, T-cycles a tick).
TIMER_CLOCKS = ((0x06, 64), (0x07, 256), (0x04, 1024))
CPU_T_CYCLES = 4_194_304


def fnv1a16(text: str) -> int:
    """FNV-1a folded to 16 bits, never 0 (the arena's tag rule)."""
    h = FNV_BASIS
    for byte in text.encode("ascii"):
        h = ((h ^ byte) * FNV_PRIME) & 0xFFFFFFFF
    folded = ((h >> 16) ^ h) & 0xFFFF
    return folded or 1


def env_words(env: fm.Env) -> bytes:
    return struct.pack("<HHBH", env.attack, env.decay, env.sustain, env.release)


def case_bytes(inst: fm.Instrument, freq: float, hold: int) -> bytes:
    """S18's record: voices, total, hold; then a voice's car, mod, index and two envelopes."""
    out = bytearray()
    incs = fm.voice_incs(inst, freq, RATE, fm.ALIGN)
    assert len(incs) == len(inst.voices) == 2, (len(incs), len(inst.voices))
    out += struct.pack("<BHH", len(incs), hold + inst.release, hold)
    for v, (car, mod) in zip(inst.voices, incs):
        out += struct.pack("<HHB", car, mod, v.index)
        out += env_words(v.amp) + env_words(v.idx)
    return bytes(out)


def pitch_register(target: float) -> tuple[int, int, int, float]:
    """(NR33, NR34, (TAC, TMA), real rate) for a playback rate.

    The timer's period must be the 32 samples the frequency register gives, or a
    block repeats or cuts a sample; the closest tick of the finest clock that
    fits a 256-tick reload is the period (S17 tied the two by hand).
    """
    reg = max(0, min(2047, 2048 - round(fm.WAVE_CLOCK / target)))
    real = fm.WAVE_CLOCK / (2048 - reg)
    block = round(32 * CPU_T_CYCLES / real)
    for tac, tick in TIMER_CLOCKS:
        ticks = round(block / tick)
        if 1 <= ticks <= 256:
            return reg & 0xFF, 0x80 | (reg >> 8), (tac, 256 - ticks), real
    raise SystemExit(f"no timer clock fits {target:.2f} Hz (block {block} T)")


SQUARE_LO = -638
SQUARE_HI = 637


def square_words(xs: range) -> bytes:
    return struct.pack(f"<{len(xs)}H", *[(x * x // 4) & 0xFFFF for x in xs])


def quarter_square_holds() -> None:
    """The identities the ROM's multiplies rest on (S18's); a failure is a wrong table."""
    t = {x: x * x // 4 for x in range(SQUARE_LO, SQUARE_HI + 1)}
    for a in range(-128, 128):
        for b in range(0, 439):
            assert (t[a + b] - t[a - b]) & 0xFFFF == (a * b) & 0xFFFF, (a, b)
    for c in range(-128, 128):
        for amp in range(0, 254):
            assert t[c + amp] - t[c - amp] == c * amp, (c, amp)


def main() -> int:
    out = os.path.join(HERE, "include")
    os.makedirs(out, exist_ok=True)
    quarter_square_holds()
    pad = fm.stretched(fm.PRESETS["pad"], STRETCH)
    freqs = tuple(fm.NOTES[ROOT] * 2 ** (n / 12) for n in fm.CHORDS[QUALITY])
    loop = fm.looped_chord(pad, freqs, RATE, SLICE)
    hold = loop.start + loop.length
    total = len(loop.samples)
    assert total == hold + pad.release, (total, hold, pad.release)

    # The three notes, and the peak of their sum: what pass 1 finds on the device.
    notes = [fm.render(pad, f, hold, RATE, fm.ALIGN) for f in freqs]
    sums = [sum(v) for v in zip(*notes)]
    peak = max(abs(v) for v in sums)
    scaled = [max(-128, min(127, v * 127 // peak)) for v in sums]
    levels = fm.quantize(scaled, "round")
    data = fm.pack_file(loop, RATE)
    assert data == fm.PACK_HEADER.pack(
        fm.PACK_MAGIC, loop.start, loop.length, total, RATE, round(loop.root_freq * 1000)
    ) + fm.pack_bytes(levels), "the bake's model is not pack_file"
    assert float(RATE) == fm.wave_rate(RATE)[1], "the register cannot play the stored rate"

    with open(os.path.join(out, "chord.bin"), "wb") as f:
        f.write(data)
    with open(os.path.join(out, "expect.bin"), "wb") as f:
        f.write(fm.pack_bytes(levels))

    cases = b"".join(case_bytes(pad, f, hold) for f in freqs)
    assert len(cases) == 3 * 43, len(cases)
    pitches = [pitch_register(RATE * 2 ** (s / 12)) for s in PATTERN]
    for s, (reg, _, (tac, tma), real) in zip(PATTERN, pitches):
        want = RATE * 2 ** (s / 12)
        cents = 1200 * math.log2(real / want)
        assert abs(cents) < 15, (s, cents)
        block = round(32 * CPU_T_CYCLES / real)
        sample_t = CPU_T_CYCLES / real
        assert abs(block - (256 - tma) * dict(TIMER_CLOCKS)[tac]) < sample_t / 2, (s, block, tac, tma)

    for i in range(3):
        with open(os.path.join(out, f"cases{i}.bin"), "wb") as f:
            f.write(cases[i * 43:(i + 1) * 43])
    with open(os.path.join(out, "sine.bin"), "wb") as f:
        f.write(bytes(v & 0xFF for v in fm.SINE))
    with open(os.path.join(out, "square-neg.bin"), "wb") as f:
        f.write(square_words(range(SQUARE_LO, 0)))
    with open(os.path.join(out, "square-pos.bin"), "wb") as f:
        f.write(square_words(range(0, SQUARE_HI + 1)))
    assert os.path.getsize(os.path.join(out, "square-pos.bin")) == 638 * 2

    defs = [
        "; Generated by spikes/s21/make_data.py. Do not edit.",
        f"DEF CHORD_START EQU {loop.start}",
        f"DEF CHORD_SLICE EQU {loop.length}",
        f"DEF CHORD_TOTAL EQU {total}",
        f"DEF CHORD_RATE EQU {RATE}",
        f"DEF CHORD_ROOT_MHZ EQU {round(loop.root_freq * 1000)}",
        f"DEF CHORD_PEAK EQU {peak}",
        f"DEF CHORD_STORED EQU {len(data)}",
        f"DEF CHORD_HASH EQU ${fnv1a16(CHORD_PATCH):04X}",
        f"DEF CHORD_REC_LEN EQU {43}",
        f"DEF STEP_FRAMES EQU {STEP_FRAMES}",
        f"DEF NOTE_SLICES EQU {NOTE_SLICES}",
        "",
    ]
    with open(os.path.join(out, "chord.inc"), "w") as f:
        f.write("\n".join(defs))
    data_inc = [
        "; Generated by spikes/s21/make_data.py. Do not edit. (Inside a SECTION.)",
        "ChordCases:",
        *[f"    INCBIN \"cases{i}.bin\"" for i in range(3)],
        "",
        "; The packed file's LDP1 header, as the model writes it.",
        "ChordHeader:",
        "    db \"LDP1\"",
        "    dw CHORD_START, CHORD_SLICE, CHORD_TOTAL, CHORD_RATE",
        "    dl CHORD_ROOT_MHZ",
        "",
        "; A pattern step: NR33, NR34 (trigger set), TAC, TMA.",
        "PitchTable:",
    ]
    for s, (n33, n34, (tac, tma), _) in zip(PATTERN, pitches):
        data_inc.append(f"    db ${n33:02X}, ${n34:02X}, ${tac:02X}, ${tma:02X}    ; {s:+d} semitones")
    with open(os.path.join(out, "chorddata.inc"), "w") as f:
        f.write("\n".join(data_inc) + "\n")

    print(f"chord: {total} samples, prefix {loop.start}, slice {loop.length}, "
          f"tail {total - hold}, {len(data)} B stored, root {loop.root_freq:.2f} Hz")
    print(f"peak of the three notes' sum: {peak}; levels {min(levels)}..{max(levels)}")
    print(f"hash ${fnv1a16(CHORD_PATCH):04X}")
    for s, (n33, n34, (tac, tma), real) in zip(PATTERN, pitches):
        block = (256 - tma) * dict(TIMER_CLOCKS)[tac]
        print(f"  {s:+3d} semitones: NR33=${n33:02X} NR34=${n34:02X} TAC=${tac:02X} "
              f"TMA={tma} ({block} T a block, {real:.1f} Hz)")
    print(f"wrote {out}/chord.inc, chorddata.inc, chord.bin, expect.bin, cases0-2.bin, "
          f"sine.bin, square-neg.bin, square-pos.bin")
    return 0


if __name__ == "__main__":
    sys.exit(main())
