"""Renders FM + ADSR instruments the way a Game Boy could, so you can listen first.

Run: python3 -B -I scripts/fm_instruments.py [--out DIR] [--rate HZ] [--ctrl N]

Every voice is two sine oscillators in integer math: a carrier whose phase is
pushed by a modulator (frequency modulation), each a 16-bit phase accumulator
read through one 256-entry signed-byte sine table, with the loudness and the
modulation depth shaped by ADSR envelopes (attack, decay, sustain, release).
Nothing here uses a float except fixing the phase increments, so a ROM routine
could reproduce the same samples bit for bit.

The mix is then cut to 4 bits, the wave channel's resolution, three ways:
"round", "dither" (triangular noise before rounding), "dither_low" (a quarter
of that noise, which leaves silence silent), "shaped" (each sample's rounding
error carried into the next) and "hybrid" (plain rounding while the sound is
loud, error carried only in a quiet tail). A quiet tail has only one or
two 4-bit levels, so the quantizer decides how a pad's fade sounds.

WAVs go to DIR (default local/fm/, gitignored): the 4-bit renders at the
playback rate as 8-bit files, and a 16-bit "before the 4-bit cut" file beside
each. The cycle model's constants are guesses, labeled so; gbcli measures the
real routine later.
"""

import math
import os
import struct
import sys
import wave
from array import array
from dataclasses import dataclass

RATE = 8000
M_CYCLES_PER_SECOND = 1_048_576  # 4,194,304 Hz / 4

SINE = [round(127 * math.sin(2 * math.pi * i / 256)) for i in range(256)]

QUANTIZERS = ("round", "dither", "shaped", "dither_low", "hybrid")

# Below this magnitude "hybrid" stops rounding plainly and carries its error.
QUIET = 24


def phase_inc(freq: float, rate: int = RATE) -> int:
    """The 16-bit phase step per sample for a pitch."""
    return round(freq * 65536 / rate)


@dataclass(frozen=True)
class Env:
    """Attack, decay and release in samples; sustain is a level 0..255."""

    attack: int
    decay: int
    sustain: int
    release: int


def _held_level(env: Env, n: int) -> int:
    if n < env.attack:
        return 255 * n // env.attack
    n -= env.attack
    if n < env.decay:
        return 255 - (255 - env.sustain) * n // env.decay
    return env.sustain


def env_level(env: Env, n: int, hold: int) -> int:
    """The envelope's level 0..255 at sample n, the key lifted at sample hold."""
    if n < hold:
        return _held_level(env, n)
    gone = n - hold
    if gone >= env.release:
        return 0
    return _held_level(env, hold) * (env.release - gone) // env.release


@dataclass(frozen=True)
class Voice:
    ratio: tuple[int, int]  # modulator frequency : carrier frequency
    index: int  # modulation depth at full envelope, 0..255
    amp: Env
    idx: Env
    detune_cents: int = 0


@dataclass(frozen=True)
class Instrument:
    name: str
    voices: tuple[Voice, ...]
    release: int  # the tail's length in samples


def _snap(inc: int, unit: int) -> int:
    return max(unit, (inc + unit // 2) // unit * unit)


def _car_inc(v: Voice, freq: float, rate: int, align: int) -> int:
    """A voice's carrier step; with `align` it lands on a grid every modulator step shares."""
    car = phase_inc(freq * 2 ** (v.detune_cents / 1200), rate)
    if align == 1:
        return car
    unit = align * v.ratio[1]
    snapped = _snap(car, unit)
    if v.detune_cents:  # a grid step is wider than a few cents, so keep the pair from merging
        root = _snap(phase_inc(freq, rate), unit)
        if snapped == root:
            snapped += unit if v.detune_cents > 0 else -unit
    return snapped


def voice_incs(inst: Instrument, freq: float, rate: int = RATE, align: int = 1) -> list[tuple[int, int]]:
    """(carrier, modulator) phase steps for each voice."""
    out = []
    for v in inst.voices:
        car = _car_inc(v, freq, rate, align)
        out.append((car, car * v.ratio[0] // v.ratio[1]))
    return out


def render(inst: Instrument, freq: float, hold: int, rate: int = RATE, align: int = 1) -> list[int]:
    """Signed samples -128..127, `hold` samples held plus the release tail.

    `align` > 1 snaps every phase step to a multiple of it, so the wave repeats every
    65536 / align samples (see `looped_note`)."""
    total = hold + inst.release
    mix = [0] * total
    for v, (car, mod) in zip(inst.voices, voice_incs(inst, freq, rate, align)):
        cp = mp = 0
        for n in range(total):
            idx = v.index * env_level(v.idx, n, hold) >> 8
            amp = env_level(v.amp, n, hold)
            amp = amp * amp >> 8
            m = SINE[mp >> 8]
            c = SINE[((cp + m * idx * 2) & 0xFFFF) >> 8]
            mix[n] += c * amp >> 8
            cp = (cp + car) & 0xFFFF
            mp = (mp + mod) & 0xFFFF
    count = len(inst.voices)
    return [max(-128, min(127, s // count)) for s in mix]


def stretched(inst: Instrument, factor: float) -> Instrument:
    """The same instrument with every length in samples multiplied; levels don't change."""

    def env(e: Env) -> Env:
        k = lambda n: max(1, round(n * factor))
        return Env(k(e.attack), k(e.decay), e.sustain, k(e.release))

    voices = tuple(
        Voice(v.ratio, v.index, env(v.amp), env(v.idx), v.detune_cents) for v in inst.voices
    )
    return Instrument(inst.name, voices, max(1, round(inst.release * factor)))


def scaled(inst: Instrument, rate: int) -> Instrument:
    """The instrument at another sample rate: a given time takes proportionally fewer samples."""
    return stretched(inst, rate / RATE)


ALIGN = 8  # steps that are multiples of 8 repeat every 65536 / 8 = 8192 samples
LOOP_SLICE = 65536 // ALIGN


def settle_samples(inst: Instrument) -> int:
    """Samples until every envelope has reached its sustain and stopped moving."""
    return max(e.attack + e.decay for v in inst.voices for e in (v.amp, v.idx))


@dataclass(frozen=True)
class Looped:
    """A note stored as prefix, one repeating slice, and tail: samples[start:start+length] loops."""

    samples: list[int]
    start: int
    length: int
    freq: float  # the requested pitch
    root_freq: float  # the pitch the snapped steps actually give


def _slice_align(slice_len: int) -> int:
    if slice_len <= 0 or LOOP_SLICE % slice_len:
        raise ValueError(f"a slice of {slice_len} samples must divide {LOOP_SLICE}")
    return 65536 // slice_len


def _root_freq(inst: Instrument, freq: float, rate: int, align: int) -> float:
    return _snap(phase_inc(freq, rate), align * inst.voices[0].ratio[1]) * rate / 65536


def looped_note(inst: Instrument, freq: float, rate: int = RATE, slice_len: int = LOOP_SLICE) -> Looped:
    """Renders attack and decay, one exactly repeating sustain slice, and the release.

    Every phase step is snapped to a multiple of 8 so the slice repeats after 8,192
    samples; the pitch error that causes is for the wave voice's frequency register to undo."""
    align = _slice_align(slice_len)
    start = settle_samples(inst)
    samples = render(inst, freq, start + slice_len, rate, align)
    return Looped(samples, start, slice_len, freq, _root_freq(inst, freq, rate, align))


def looped_chord(inst: Instrument, freqs: tuple[float, ...], rate: int = RATE, slice_len: int = LOOP_SLICE) -> Looped:
    """A looped note per pitch, summed and normalized to full range, as one stored sample.

    Its pitch is the first note's; the register can only correct the whole chord by one
    ratio, so the intervals keep the snapping error `interval_errors` reports."""
    align = _slice_align(slice_len)
    start = settle_samples(inst)
    notes = [render(inst, f, start + slice_len, rate, align) for f in freqs]
    return Looped(mix_signals(notes, normalize=True), start, slice_len, freqs[0], _root_freq(inst, freqs[0], rate, align))


def interval_errors(inst: Instrument, freqs: tuple[float, ...], rate: int = RATE, slice_len: int = LOOP_SLICE) -> list[int | float]:
    """Cents each note above the first sits off its true interval, from snapping to the loop's grid."""
    align = _slice_align(slice_len)
    root = _root_freq(inst, freqs[0], rate, align)
    return [
        1200 * math.log2(_root_freq(inst, f, rate, align) / root * freqs[0] / f) for f in freqs[1:]
    ]


def unroll(loop: Looped, repeats: int) -> list[int]:
    """The note as a player sounds it: the slice played `repeats` times before the tail."""
    end = loop.start + loop.length
    return loop.samples[: loop.start] + loop.samples[loop.start : end] * repeats + loop.samples[end:]


def mix_signals(signals: list[list[int]], normalize: bool = False) -> list[int]:
    """Sums renders of different lengths (a chord).

    By default each is scaled down by the count, which costs a chord about a bit and a half
    of the 4-bit range; `normalize` scales the sum so its loudest sample reaches full range."""
    n = max(len(s) for s in signals)
    out = [0] * n
    for s in signals:
        for i, v in enumerate(s):
            out[i] += v
    if normalize:
        peak = max(abs(v) for v in out)
        if peak == 0:
            return out
        return [max(-128, min(127, v * 127 // peak)) for v in out]
    return [max(-128, min(127, v // len(signals))) for v in out]


def _round_level(v: int) -> int:
    return max(0, min(15, (v + 136) >> 4))


def quantize(signal: list[int], mode: str) -> list[int]:
    """Cuts signed samples to the 4-bit levels 0..15; silence is level 8."""
    if mode not in QUANTIZERS:
        raise ValueError(f"unknown quantizer {mode!r}")
    out = []
    state = 0xACE1
    err = 0
    for v in signal:
        if mode == "round":
            out.append(_round_level(v))
        elif mode in ("dither", "dither_low"):
            noise = 0
            for _ in range(2 if mode == "dither" else 1):
                state ^= (state << 7) & 0xFFFF
                state ^= state >> 9
                state ^= (state << 8) & 0xFFFF
                noise += (state & 15) - 8 if mode == "dither" else ((state & 7) - 4)
            out.append(_round_level(v + noise))
        else:
            if mode == "hybrid" and abs(v) >= QUIET:
                err = 0
                out.append(_round_level(v))
                continue
            want = v + err
            q = _round_level(want)
            err = want - (q * 16 - 128)
            out.append(q)
    return out


def snr_db(ref: list[int], levels: list[int]) -> float:
    """Signal to quantization-error power, in dB, against the 4-bit levels' values."""
    sig = sum(r * r for r in ref)
    noise = sum((r - (q * 16 - 128)) ** 2 for r, q in zip(ref, levels))
    if noise == 0:
        return math.inf
    return 10 * math.log10(max(sig, 1) / noise)


# T-cycles a sample, measured on the Game Boy (S18, 2026-11-21): gbcli measure
# over spikes/s18's BlockTop..BlockTop span, spikes/s18/run.py. A voice's
# per-sample work, both of a voice's envelope steps (one every ctrl samples),
# and the quantizer, the packing and the loop. These replace guesses that were
# 3 to 4 times low; the same figures at 1, 2 and 4 voices fit within 1.5%.
COST = {
    "voice": 1661,
    "env": 2570,
    "tail": 593,
}

T_CYCLES_PER_M_CYCLE = 4


def cycles_per_sample(inst: Instrument, ctrl: int = 8) -> int:
    """M-cycles a sample costs, from the constants S18 measured."""
    c = COST
    t = len(inst.voices) * (c["voice"] + c["env"] / ctrl) + c["tail"]
    return round(t / T_CYCLES_PER_M_CYCLE)


def bake_cycles(inst: Instrument, samples: int, ctrl: int = 8) -> int:
    """Estimated M-cycles to render `samples` samples."""
    return cycles_per_sample(inst, ctrl) * samples


def _e(attack, decay, sustain, release):
    return Env(attack, decay, sustain, release)


PRESETS = {
    # warm, slow, two detuned pairs; the tone darkens faster than it fades
    "pad": Instrument(
        "pad",
        (
            Voice((1, 1), 70, _e(4800, 4000, 200, 12000), _e(6000, 6000, 100, 8000), -6),
            Voice((2, 1), 45, _e(4800, 4000, 200, 12000), _e(6000, 6000, 80, 8000), 6),
        ),
        12000,
    ),
    # bright, settles quickly
    "lead": Instrument("lead", (Voice((1, 1), 160, _e(40, 1200, 180, 600), _e(1, 1600, 70, 400)),), 600),
    # a non-integer ratio rings like metal
    "bell": Instrument("bell", (Voice((7, 2), 220, _e(8, 9000, 0, 800), _e(1, 6000, 0, 400)),), 800),
    "pluck": Instrument("pluck", (Voice((2, 1), 200, _e(4, 2400, 20, 500), _e(1, 1200, 10, 300)),), 500),
    "bass": Instrument("bass", (Voice((1, 1), 120, _e(16, 3000, 150, 800), _e(1, 2400, 40, 600)),), 800),
}

NOTES = {"C3": 130.81, "C4": 261.63, "E4": 329.63, "G4": 392.00, "C5": 523.25}
HOLD_SECONDS = {"pad": 2.5, "lead": 0.5, "bell": 0.1, "pluck": 0.1, "bass": 0.6}
PITCHES = {
    "pad": ("C3", "C4"),
    "lead": ("C4", "C5"),
    "bell": ("C4", "C5"),
    "pluck": ("C4",),
    "bass": ("C3",),
}


def write_wav4(path: str, levels: list[int], rate: int) -> None:
    with wave.open(path, "wb") as w:
        w.setnchannels(1)
        w.setsampwidth(1)
        w.setframerate(rate)
        w.writeframes(bytes(v * 17 for v in levels))


def write_wav16(path: str, signal: list[int], rate: int) -> None:
    data = array("h", (v * 256 for v in signal))
    if sys.byteorder == "big":
        data.byteswap()
    with wave.open(path, "wb") as w:
        w.setnchannels(1)
        w.setsampwidth(2)
        w.setframerate(rate)
        w.writeframes(data.tobytes())


# A packed sample opens with this header, then two 4-bit levels a byte (the high
# nibble first, as the wave RAM plays them). The ROM streams the payload and
# needs the prefix/slice/tail layout to loop it: samples[0:start] is the attack
# and decay, samples[start:start+length] the repeating slice, and the rest the
# release. All the sample counts are in samples, not bytes.
PACK_MAGIC = b"LDP1"
PACK_HEADER = struct.Struct("<4sHHHHI")  # magic, start, slice, total, rate, root mHz


def pack_bytes(levels: list[int]) -> bytes:
    """Two 4-bit levels a byte, the first in the high nibble, as the wave RAM holds them."""
    if len(levels) % 2:
        raise ValueError(f"a packed sample needs an even count of levels, not {len(levels)}")
    return bytes((levels[i] << 4) | levels[i + 1] for i in range(0, len(levels), 2))


def pack_file(loop: Looped, rate: int) -> bytes:
    """A looped sample as the S17 ROM reads it: header, then the round-quantized bytes."""
    levels = quantize(loop.samples, "round")
    header = PACK_HEADER.pack(
        PACK_MAGIC, loop.start, loop.length, len(levels), rate, round(loop.root_freq * 1000)
    )
    return header + pack_bytes(levels)


def unpack_header(data: bytes) -> tuple[int, int, int, int, int]:
    """The layout a packed file names: start, slice, total (samples), rate, root mHz."""
    if len(data) < PACK_HEADER.size:
        raise ValueError("too short for a packed sample's header")
    magic, start, slice_, total, rate, root_mhz = PACK_HEADER.unpack_from(data)
    if magic != PACK_MAGIC:
        raise ValueError(f"not a packed sample: {magic!r}")
    if total % 2:
        raise ValueError(f"a packed sample's {total} samples are not a whole byte count")
    return start, slice_, total, rate, root_mhz


def _pack_chord(path: str, rate: int, quality: str, stretch: float, slice_len: int) -> None:
    pad = stretched(PRESETS["pad"], stretch)
    freqs = tuple(NOTES["C4"] * 2 ** (n / 12) for n in CHORDS[quality])
    loop = looped_chord(pad, freqs, rate, slice_len)
    data = pack_file(loop, rate)
    with open(path, "wb") as f:
        f.write(data)
    tail = len(loop.samples) - loop.start - loop.length
    print(
        f"packed {quality} x{stretch} at {rate} Hz: prefix {loop.start} samples, "
        f"slice {loop.length} ({(loop.length + 31) // 32} wave-RAM reloads), tail {tail}, "
        f"total {len(loop.samples)} samples ({len(data)} B); root {loop.root_freq:.2f} Hz"
    )
    print(f"wrote {os.path.normpath(path)}")



def shifted_rate(rate: int, semitones: int) -> int:
    """The playback rate that transposes a stored sample by `semitones`.

    The wave channel's frequency register sets how fast its samples play, so this is the
    whole of a hardware pitch shift: no per-sample work, and no filtering either."""
    return round(rate * 2 ** (semitones / 12))


WAVE_CLOCK = 2_097_152  # wave samples a second at register 0; the channel plays this / (2048 - x)


def wave_rate(target: float) -> tuple[int, float]:
    """The wave voice's frequency register for a sample rate, and the rate it really gives."""
    reg = max(0, min(2047, 2048 - round(WAVE_CLOCK / target)))
    return reg, WAVE_CLOCK / (2048 - reg)


def hold_resample(levels: list[int], src_rate: float, semitones: float, out_rate: int) -> list[int]:
    """What the wave voice plays when a stored sample is shifted: each output sample repeats
    or skips source samples (zero-order hold), with no filtering, so the stair-step stays."""
    step = round(2 ** (semitones / 12) * src_rate * 65536 / out_rate)
    out = []
    pos = 0
    end = len(levels) << 16
    while pos < end:
        out.append(levels[pos >> 16])
        pos += step
    return out


def _flag(argv: list[str], name: str, default: str) -> str:
    return argv[argv.index(name) + 1] if name in argv else default


def _report(label: str, inst: Instrument, signal: list[int], rate: int, ctrl: int, out: str) -> None:
    keep = len(signal) // 4
    cells = [f"{label:<11}", f"{len(signal) / rate:5.2f} s", f"{len(signal) // 2:6d} B"]
    for mode in QUANTIZERS:
        levels = quantize(signal, mode)
        write_wav4(os.path.join(out, f"{label}-4bit-{mode}.wav"), levels, rate)
        whole = snr_db(signal, levels)
        tail = snr_db(signal[-keep:], levels[-keep:])
        cells.append(f"{whole:5.1f}/{tail:5.1f}")
    write_wav16(os.path.join(out, f"{label}-before4bit.wav"), signal, rate)
    cycles = cycles_per_sample(inst, ctrl)
    cells.append(f"{cycles:4d}  {cycles * rate / M_CYCLES_PER_SECOND:4.2f}x")
    print("  ".join(cells))


SHIFTS = (-12, -6, -3, 3, 6, 12)
SHIFT_OUT_RATE = 44100


def _looped_and_shifts(out: str, ctrl: int) -> None:
    print("\nlooped pad: stored bytes and bake M-cycles against an unlooped render (2.5 s and 8 s held)")
    for rate in (8000, 4000):
        inst = scaled(PRESETS["pad"], rate)
        for note in ("C3", "C4"):
            loop = looped_note(inst, NOTES[note], rate)
            reg, play = wave_rate(rate * NOTES[note] / loop.root_freq)
            cents = 1200 * math.log2(play / rate * loop.root_freq / NOTES[note])
            levels = quantize(unroll(loop, 3), "round")
            write_wav4(os.path.join(out, f"pad-{note}-loop-{rate // 1000}k.wav"), levels, round(play))
            cells = [f"{rate} Hz {note}", f"root {loop.root_freq:7.2f} Hz (reg {reg}, {cents:+.1f} cents left)"]
            cells.append(f"stored {len(loop.samples) // 2} B, {bake_cycles(inst, len(loop.samples), ctrl) / 1e6:.1f} Mcyc")
            for secs in (2.5, 8):
                n = round(secs * rate) + inst.release
                cells.append(f"unlooped {secs} s {n // 2} B, {bake_cycles(inst, n, ctrl) / 1e6:.1f} Mcyc")
            print("  ".join(cells))
    print("shift demos: zero-order hold at the wave voice's register grid, written at 44100 Hz")
    for rate in (8000, 4000):
        inst = scaled(PRESETS["pad"], rate)
        hold = round(HOLD_SECONDS["pad"] * rate)
        notes = [render(inst, NOTES[n], hold, rate) for n in ("C4", "E4", "G4")]
        levels = quantize(mix_signals(notes, normalize=True), "round")
        for semis in SHIFTS:
            _, play = wave_rate(shifted_rate(rate, semis))
            name = f"pad-chord-{rate // 1000}k-shift{semis:+d}.wav"
            write_wav4(os.path.join(out, name), hold_resample(levels, play, 0, SHIFT_OUT_RATE), SHIFT_OUT_RATE)


CHORDS = {"major": (0, 4, 7), "minor": (0, 3, 7), "sus4": (0, 5, 7), "seventh": (0, 4, 7, 10)}
PAD_STRETCHES = (1.0, 0.5, 0.4)  # of the preset's envelope lengths
SRAM_SAMPLE_BYTES = 30 * 1024  # a 32 KB cartridge less one song and the instrument tables


def _chord_fit(out: str, ctrl: int) -> None:
    rate = RATE
    shorts = {
        name: len(render(PRESETS[name], NOTES[PITCHES[name][0]], round(HOLD_SECONDS[name] * rate), rate)) // 2
        for name in ("bass", "lead", "bell", "pluck")
    }
    print(f"\nlooped chords at C4, 8 kHz: bytes, bake M-cycles (guessed), worst interval error in cents")
    print(f"short sounds: {shorts}, {sum(shorts.values())} B together; sample budget {SRAM_SAMPLE_BYTES} B")
    for stretch in PAD_STRETCHES:
        pad = stretched(PRESETS["pad"], stretch)
        cells = []
        sizes = {}
        for quality, steps in CHORDS.items():
            freqs = tuple(NOTES["C4"] * 2 ** (n / 12) for n in steps)
            loop = looped_chord(pad, freqs, rate)
            errs = interval_errors(pad, freqs, rate)
            sizes[quality] = len(loop.samples) // 2
            _, play = wave_rate(rate * freqs[0] / loop.root_freq)
            levels = quantize(unroll(loop, 3), "round")
            write_wav4(os.path.join(out, f"chord-{quality}-x{stretch}.wav"), levels, round(play))
            cycles = bake_cycles(pad, len(loop.samples), ctrl) * len(steps)
            cells.append(f"{quality} {sizes[quality]} B {cycles / 1e6:.1f} Mcyc ({max(abs(e) for e in errs):.1f} c)")
        three = sum(sizes[q] for q in ("major", "minor", "seventh"))
        total = three + sum(shorts.values())
        print(f"envelopes x{stretch}: " + "; ".join(cells))
        print(f"  three chords (major, minor, seventh) {three} B; with the short sounds {total} B, {SRAM_SAMPLE_BYTES - total:+d} B spare")


def main(argv: list[str]) -> int:
    if "--help" in argv or "-h" in argv:
        print(__doc__)
        return 0
    rate = int(_flag(argv, "--rate", str(RATE)))
    ctrl = int(_flag(argv, "--ctrl", "8"))
    default_out = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "local", "fm")
    out = _flag(argv, "--out", default_out)
    if "--pack" in argv:
        path = argv[argv.index("--pack") + 1]
        _pack_chord(
            path,
            rate,
            _flag(argv, "--quality", "major"),
            float(_flag(argv, "--stretch", "0.4")),
            int(_flag(argv, "--slice", str(LOOP_SLICE))),
        )
        return 0
    os.makedirs(out, exist_ok=True)
    print(f"rate {rate} Hz, envelopes every {ctrl} samples; SNR dB whole/tail per quantizer")
    heads = ["file", "length", "4-bit", *QUANTIZERS, "cycles/sample, x real time"]
    print("  ".join(heads))
    for name, inst in PRESETS.items():
        hold = round(HOLD_SECONDS[name] * rate)
        for note in PITCHES[name]:
            _report(f"{name}-{note}", inst, render(inst, NOTES[note], hold, rate), rate, ctrl, out)
    pad = PRESETS["pad"]
    hold = round(HOLD_SECONDS["pad"] * rate)
    notes = [render(pad, NOTES[n], hold, rate) for n in ("C4", "E4", "G4")]
    _report("pad-chord", pad, mix_signals(notes), rate, ctrl, out)
    loud = mix_signals(notes, normalize=True)
    _report("pad-chord-norm", pad, loud, rate, ctrl, out)
    _looped_and_shifts(out, ctrl)
    _chord_fit(out, ctrl)
    print(f"cost model constants, in T-cycles a sample, measured by S18 (spikes/s18/run.py): {COST}")
    print(f"wrote {os.path.normpath(out)}")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
