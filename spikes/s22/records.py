"""S23: the case records the device builds from a patch, as the PC reference and as the device's integer model.

`reference_records` is the PC's float arithmetic (fm_instruments) for a tonic, signed semitone offsets and an
instrument; `model_records` is the same answer from integers and the ROM's note table alone, the steps the
device's `BuildRecords` takes; `python3 -B -I spikes/s22/records.py --out DIR` writes the table.

The table (`notes.bin`): one 16-bit phase increment for each detune in -12..+12 cents (rows) and each note C1..C8
(columns), made by the PC's own formula, `fm.phase_inc(freq * 2^(cents / 1200))`, so no step of the device's
compounds a rounding the PC did not make.

The grid rule (the block kernel needs whole 16-sample blocks): settle is the longest attack + decay of any
envelope, rounded UP to 16; hold = settle + the 8,192-sample slice; the release is the longest release of any
envelope, rounded UP to 16; total = hold + release. Rounding up only holds the sustain a few samples longer; no
envelope's own lengths change.
"""
import math
import os
import struct
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(HERE, "..", "..", "scripts"))
import fm_instruments as fm  # noqa: E402

RATE = 8192
SLICE = 8192
SLICES = (256, 512, 1024, 2048, 4096, 8192)   # the loop slices the builder snaps for (align 256 down to 8)
GRID = 16
NOTE_LO = 24                    # MIDI C1
NOTE_HI = 108                   # MIDI C8
NOTES = NOTE_HI - NOTE_LO + 1   # 85 columns
CENTS = range(-12, 13)          # the detunes the UI allows
RECORD_LEN = 43

OK, ERR_RANGE, ERR_MOD, ERR_CAR, ERR_LENGTH = 0, 1, 2, 3, 4


class BuildError(Exception):
    def __init__(self, code: int):
        super().__init__(code)
        self.code = code


def midi_freq(n: int) -> float:
    return 440.0 * 2 ** ((n - 69) / 12)


def note_table() -> bytes:
    out = bytearray()
    for c in CENTS:
        for n in range(NOTE_LO, NOTE_HI + 1):
            out += struct.pack("<H", fm.phase_inc(midi_freq(n) * 2 ** (c / 1200), RATE))
    return bytes(out)


def ceil_grid(n: int) -> int:
    return (n + GRID - 1) // GRID * GRID


def align_of(slice_len: int) -> int:
    """The phase-step grid a looped slice needs: steps that are multiples of this repeat every slice_len samples."""
    if slice_len not in SLICES:
        raise BuildError(ERR_RANGE)
    return 65536 // slice_len


def lengths(inst: fm.Instrument, slice_len: int = SLICE) -> tuple[int, int]:
    """(hold, total) by the grid rule."""
    envs = [e for v in inst.voices for e in (v.amp, v.idx)]
    hold = ceil_grid(max(e.attack + e.decay for e in envs)) + slice_len
    total = hold + ceil_grid(max(e.release for e in envs))
    if total >= 65536:
        raise BuildError(ERR_LENGTH)
    return hold, total


def env_words(env: fm.Env) -> bytes:
    return struct.pack("<HHBH", env.attack, env.decay, env.sustain, env.release)


def pack(inst: fm.Instrument, incs: list[tuple[int, int]], hold: int, total: int) -> bytes:
    out = bytearray(struct.pack("<BHH", len(inst.voices), total, hold))
    voices, incs = list(inst.voices), list(incs)
    if len(voices) == 1:        # a one-voice instrument's second voice is a copy, which RunVoice2 = 0 silences
        voices, incs = voices * 2, incs * 2
    for v, (car, mod) in zip(voices, incs):
        out += struct.pack("<HHB", car, mod, v.index) + env_words(v.amp) + env_words(v.idx)
    assert len(out) == RECORD_LEN
    return bytes(out)


def patch_bytes(inst: fm.Instrument) -> bytes:
    """What the device's wBPatch holds: the voice count, then each voice's ratio, index, detune and two envelopes (a
    one-voice patch is 19 bytes long; the device copies the first voice over the second)."""
    out = bytearray([len(inst.voices)])
    for v in inst.voices:
        out += bytes([v.ratio[0], v.ratio[1], v.index, v.detune_cents & 0xFF]) + env_words(v.amp) + env_words(v.idx)
    return bytes(out.ljust(37, b"\0"))


def reference_records(inst: fm.Instrument, tonic: int, offsets: tuple[int, ...], slice_len: int = SLICE) -> list[bytes]:
    """The PC's records: float frequencies through fm.voice_incs, and the grid rule's hold and total."""
    align = align_of(slice_len)
    hold, total = lengths(inst, slice_len)
    out = []
    for off in offsets:
        n = tonic + off
        if not NOTE_LO <= n <= NOTE_HI:
            raise BuildError(ERR_RANGE)
        incs = fm.voice_incs(inst, midi_freq(n), RATE, align)
        if any(mod >= 65536 for _, mod in incs):
            raise BuildError(ERR_MOD)
        if any(not 8 <= car < 65536 for car, _ in incs):
            raise BuildError(ERR_CAR)
        out.append(pack(inst, incs, hold, total))
    return out


def model_records(inst: fm.Instrument, tonic: int, offsets: tuple[int, ...], table: bytes, slice_len: int = SLICE) -> list[bytes]:
    """The device's steps: table lookup, a divide to the grid, products, a nudge for a detuned pair."""
    align = align_of(slice_len)
    shift = align.bit_length() - 1
    hold, total = lengths(inst, slice_len)

    def lookup(cents: int, n: int) -> int:
        return struct.unpack_from("<H", table, ((cents + 12) * NOTES + (n - NOTE_LO)) * 2)[0]

    def steps(inc: int, den: int) -> int:           # inc / (align den), rounded to nearest, at least 1: a shift, then a divide
        return max(1, ((inc + (den << (shift - 1))) >> shift) // den)

    out = []
    for off in offsets:
        n = tonic + off
        if not NOTE_LO <= n <= NOTE_HI:
            raise BuildError(ERR_RANGE)
        incs = []
        for v in inst.voices:
            num, den = v.ratio
            q = steps(lookup(v.detune_cents, n), den)
            if v.detune_cents and q == steps(lookup(0, n), den):
                q += 1 if v.detune_cents > 0 else -1
                if q < 1:
                    raise BuildError(ERR_CAR)
            car, mod = (q * den) << shift, (q * num) << shift
            if mod >= 65536:
                raise BuildError(ERR_MOD)
            if car >= 65536:
                raise BuildError(ERR_CAR)
            incs.append((car, mod))
        out.append(pack(inst, incs, hold, total))
    return out


def main(argv: list[str]) -> int:
    out = argv[argv.index("--out") + 1] if "--out" in argv else os.path.join(HERE, "include")
    os.makedirs(out, exist_ok=True)
    data = note_table()
    assert len(data) == len(CENTS) * NOTES * 2
    with open(os.path.join(out, "notes.bin"), "wb") as f:
        f.write(data)
    print(f"wrote {out}/notes.bin: {len(CENTS)} detunes x {NOTES} notes, {len(data)} bytes")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))


def bake_levels(inst: fm.Instrument, tonic: int, offsets: tuple[int, ...], slice_len: int = SLICE) -> bytes:
    """What a bake of the built records must store: the notes rendered on the slice's grid, summed, scaled by the exact
    peak of the sum, rounded to 4 bits and packed two to a byte (make_data.py's pipeline, for any patch and slice)."""
    align = align_of(slice_len)
    hold, total = lengths(inst, slice_len)
    notes = [fm.render(inst, midi_freq(tonic + o), hold, RATE, align) for o in offsets]
    sums = [sum(v) for v in zip(*notes)]
    peak = max(abs(v) for v in sums)
    scaled = [max(-128, min(127, v * 127 // peak)) for v in sums]
    return fm.pack_bytes(fm.quantize(scaled, "round"))


# The audition's placeholder envelope: the wave voice's volume (NR32 has four levels) stepped through the patch's amp
# ADSR, one level every 128 samples (15.6 ms), 128 steps (2 s). Computed on the device with additions only: each segment
# has a fixed 8.8 rate, so a level is an accumulator; the code is the amplitude (level squared, as the render does)
# against thresholds a quarter of the way between the volume's four levels on a linear scale.
CONTOUR_STEPS = 128
CONTOUR_STEP = 128              # samples a step
CONTOUR_GATE = 16               # steps the sustain is held after the decay (a placeholder "key held")
CONTOUR_CODES = (0x20, 0x40, 0x60, 0x00)        # NR32 for 100%, 50%, 25%, mute
CONTOUR_THRESHOLDS = (182, 90, 32)


def contour_steps(samples: int) -> int:
    return min(127, max(1, (samples + CONTOUR_STEP - 1) // CONTOUR_STEP))


def contour(amp: fm.Env) -> bytes:
    a, d, r = contour_steps(amp.attack), contour_steps(amp.decay), contour_steps(amp.release)
    s = amp.sustain
    gate = a + d + CONTOUR_GATE
    rate_a, rate_d, rate_r = 65280 // a, ((255 - s) * 256) // d, (s * 256) // r
    out, level = bytearray(), 0
    for i in range(CONTOUR_STEPS):
        if i < a:
            level += rate_a
        elif i < a + d:
            level = (65280 if i == a else level) - rate_d
        elif i < gate:
            level = s * 256
        else:
            level = max(0, (s * 256 if i == gate else level) - rate_r)
        lv = min(255, level >> 8)
        loud = lv * lv >> 8
        out.append(0x20 if loud >= 182 else 0x40 if loud >= 90 else 0x60 if loud >= 32 else 0x00)
    return bytes(out)


def preview_patch(inst: fm.Instrument) -> fm.Instrument:
    """The audition's timbre preview: every envelope cut to a 16-sample attack, decay and release and held at its full
    level. The bake scales a sample by its own peak, so a sustained level well under the attack's (a pluck's amp sustain is
    20 of 255) would leave the loop nearly flat, and the patch's index at full is the timbre the user is setting. The
    placeholder envelope, from the real amp ADSR, shapes the loudness."""
    full = lambda: fm.Env(GRID, GRID, 255, GRID)
    voices = tuple(fm.Voice(v.ratio, v.index, full(), full(), v.detune_cents) for v in inst.voices)
    return fm.Instrument(inst.name, voices, GRID)
