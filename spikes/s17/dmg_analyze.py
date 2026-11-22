"""S17b: reads Ben's DMG recordings of the S17 ROMs and reports the reload buzz.

Run: python3 -B -I spikes/s17/dmg_analyze.py [--out DIR]

The three recordings are of s17-static-tone.gb (the floor: no reloads),
s17-timer-tone.gb and s17-timer-pad.gb, played on Ben's DMG through an audio
interface at 48 kHz, 32-bit float, mono. They open with the boot ROM's jingle,
so every window is taken from the back half, after the cartridge's sound
starts (the RMS trace below shows where that is).

wav_probe wants 16-bit PCM and a sample rate that is a whole number of samples
per 256 Hz block, so each file is converted to 16-bit at 49,152 Hz (192 samples
a block) with afconvert; the converted copies are written beside the originals
(gitignored). The figures are `buzz at 256 Hz x3`, the same measure the S17
finding used, and the last column is SameBoy's figure for the same ROM.
"""

import math
import os
import subprocess
import sys
import wave

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.abspath(os.path.join(HERE, "..", ".."))
sys.path.insert(0, os.path.join(ROOT, "scripts"))
import wav_probe  # noqa: E402

DMG = os.path.join(ROOT, "local", "s17", "dmg")
OUT = os.path.join(ROOT, "local", "fm")
RATE = 49152              # 192 samples a 256 Hz block

# the recording, the ROM it plays, and SameBoy's figure for that ROM
CASES = [
    ("dmg-static-tone", "s17-static-tone.gb", None),
    ("dmg-timer-tone", "s17-timer-tone.gb", -25.4),
    ("dmg-timer-pad", "s17-timer-pad.gb", -26.0),
]

# Each recording starts at a different moment: the boot jingle, then the ROM.
WINDOWS = [(10.0, 4.0), (12.0, 2.0), (14.0, 2.0)]


def pcm16(path: str) -> str:
    """A 16-bit mono WAV at RATE, converted with afconvert when needed."""
    dest = os.path.join(DMG, os.path.basename(path).replace(".wav", "") + f"-pcm{RATE}.wav")
    if os.path.exists(dest):
        return dest
    try:
        with wave.open(path, "rb") as w:
            if w.getsampwidth() == 2 and w.getframerate() == RATE:
                return path
    except wave.Error:
        pass                    # WAVE_FORMAT_EXTENSIBLE float, which `wave` cannot read
    subprocess.run(
        ["afconvert", "-f", "WAVE", "-d", f"LEI16@{RATE}", "-r", str(RATE), path, dest],
        check=True,
    )
    return dest


def rms_trace(samples: list[float], rate: int) -> str:
    cells = []
    for t in range(int(len(samples) / rate)):
        w = samples[t * rate : (t + 1) * rate]
        cells.append(f"{t}:{1000 * math.sqrt(sum(v * v for v in w) / len(w)):.0f}")
    return " ".join(cells)


def square_melody(rate: int, seconds: float, freqs: list[float], db: float) -> list[float]:
    """A 50% pulse melody and noise hats, to sit beside the pad in a mixdown.

    A listening aid, not measurement: the pulse and noise voices are what the
    music app runs under a pad, so the ear can say whether the reload's wobble
    survives them. The level is the melody's RMS in dB against 1.0."""
    import random

    n = int(rate * seconds)
    out = [0.0] * n
    step = n // len(freqs)
    for i, f in enumerate(freqs):
        lo = i * step
        hi = lo + int(step * 0.85)
        for k in range(lo, min(hi, n)):
            phase = (k - lo) * f / rate
            env = min(1.0, (k - lo) / (0.004 * rate)) * min(1.0, max(0.0, (hi - k) / (0.01 * rate)))
            out[k] += (1.0 if phase % 1.0 < 0.5 else -1.0) * env * 0.25
    rng = random.Random(7)
    for beat in range(0, n, int(rate * 0.5)):
        length = int(0.03 * rate)
        for k in range(beat, min(beat + length, n)):
            out[k] += 0.12 * (rng.random() * 2 - 1) * (1 - (k - beat) / length)
    rms = math.sqrt(sum(v * v for v in out) / n)
    gain = 10 ** (db / 20) / max(rms, 1e-9)
    return [v * gain for v in out]


def write_wav(path: str, samples: list[float], rate: int) -> None:
    with wave.open(path, "wb") as f:
        f.setnchannels(1)
        f.setsampwidth(2)
        f.setframerate(rate)
        f.writeframes(
            b"".join(
                int(max(-1.0, min(1.0, v)) * 32767).to_bytes(2, "little", signed=True)
                for v in samples
            )
        )


def main(argv: list[str]) -> int:
    out = OUT
    if "--out" in argv:
        out = argv[argv.index("--out") + 1]
    os.makedirs(out, exist_ok=True)
    print("rms in a 1 s window, x1000, to show where each ROM starts")
    rows = []
    for name, rom, sameboy in CASES:
        path = pcm16(os.path.join(DMG, name + ".wav"))
        samples, rate = wav_probe.read_wav(path)
        print(f"  {name} ({rom}, {len(samples) / rate:.1f} s): {rms_trace(samples, rate)}")
        figures = []
        peaks = []
        for start, secs in WINDOWS:
            w = wav_probe.select(samples, rate, start, secs)
            figures.append(wav_probe.buzz_db(w, rate, 256.0, 3))
            peaks.append(wav_probe.peak_frequency(w, rate, 200, 1400))
        best = wav_probe.select(samples, rate, 10.0, 4.0)
        rows.append((name, best, figures, peaks, sameboy, rate))
        # a listenable copy: the same window at a level a person can hear
        gain = 0.5 / max(abs(v) for v in best)
        with wave.open(os.path.join(out, f"s17b-dmg-{name.replace('dmg-', '')}.wav"), "wb") as f:
            f.setnchannels(1)
            f.setsampwidth(2)
            f.setframerate(rate)
            f.writeframes(
                b"".join(
                    int(max(-1.0, min(1.0, v * gain)) * 32767).to_bytes(2, "little", signed=True)
                    for v in best
                )
            )
    print("\nbuzz at 256 Hz x3, from the back half of each recording")
    print(f"  {'recording':<18} {'window':>10}  {'buzz':>7}   {'peak':>7}  {'SameBoy':>8}")
    for name, _, figures, peaks, sameboy, _ in rows:
        for (start, secs), f, p in zip(WINDOWS, figures, peaks):
            sb = f"{sameboy:+.1f}" if sameboy is not None and (start, secs) == WINDOWS[0] else ""
            label = f"{start:g}+{secs:g}"
            print(f"  {name:<18} {label:>10}  {f:+7.1f} dB  {p:7.1f} Hz  {sb:>8}")
    # Two mixdowns for the ear: the pad under a melody at its own level and
    # 6 dB louder, which is what the question is about.
    pad_samples, pad_rate = wav_probe.read_wav(pcm16(os.path.join(DMG, "dmg-timer-pad.wav")))
    pad = wav_probe.select(pad_samples, pad_rate, 10.0, 4.0)
    peak = max(abs(v) for v in pad)
    pad = [v / peak * 0.5 for v in pad]
    pad_db = 20 * math.log10(math.sqrt(sum(v * v for v in pad) / len(pad)))
    notes = [523.25, 659.25, 783.99, 659.25, 523.25, 587.33, 659.25, 523.25]
    for db, name in ((pad_db, "mix"), (pad_db + 6, "mix-loud")):
        melody = square_melody(pad_rate, len(pad) / pad_rate, notes, db)
        write_wav(os.path.join(out, f"s17b-dmg-pad-{name}.wav"), [a + b for a, b in zip(pad, melody)], pad_rate)
        print(f"  s17b-dmg-pad-{name}.wav: the pad, and a pulse melody whose RMS is "
              f"{db - pad_db:+.1f} dB against the pad's")
    floor = rows[0][2][0]
    for name, _, figures, _, sameboy, _ in rows[1:]:
        print(
            f"\n{name}: {figures[0]:+.1f} dB against a {floor:+.1f} dB floor "
            f"({figures[0] - floor:.1f} dB above it), SameBoy {sameboy:+.1f} dB"
        )
    print(f"\nwrote listenable copies to {out}/s17b-dmg-*.wav (the emulator's S17 renders are s17-*.wav)")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
