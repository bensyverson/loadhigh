"""Measures the buzz a wave-channel reload makes: amplitude modulation at the reload rate.

Run: python3 -B -I scripts/wav_probe.py IN.wav [--frame HZ] [--start S --seconds S]
                                          [--harmonics N] [--json]

A streamed sample reloads wave RAM (16 bytes, 32 samples) at a fixed rate, so
a flaw at each reload repeats at that rate. The buzz figure is the share of
the signal's *amplitude envelope* that sits on the reload rate and its first
harmonics, as a level in dB (0 dB = a 100% modulation, -inf = none). The
envelope is the rectified signal, and the spectrum is a Goertzel through a Hann
window summed over the three bins a tone occupies, so a steady tone of any
pitch reads as no buzz, while a gap, a click or a phase jump at each reload
does not.

`--raw` also reports the share of the *signal's own* energy on the reload grid.
That figure is a supporting one: a 32-sample loop (a static wave table) puts
all of its energy on the grid by construction, so it is no floor for a control.

The floor comes from a control with no reloads: a static 32-sample table whose
content repeats every 8 samples plays as a steady tone, and the envelope figure
on it is the measurement's floor.

The report also gives the largest sample-to-sample step within four samples of
a reload boundary against the largest in a block's interior; that catches a one
sample gap which a low harmonic can miss.
"""

import array
import json
import math
import sys
import wave


def read_wav(path: str) -> tuple[list[float], int]:
    """A 16-bit PCM WAV as mono floats in -1..1, and its sample rate."""
    with wave.open(path, "rb") as w:
        params = w.getparams()
        if params.sampwidth != 2:
            raise ValueError("wav_probe: only 16-bit PCM")
        data = array.array("h", w.readframes(params.nframes))
    if sys.byteorder == "big":
        data.byteswap()
    channels = params.nchannels
    mono = [
        sum(data[i : i + channels]) / channels / 32768.0
        for i in range(0, len(data) - channels + 1, channels)
    ]
    return mono, params.framerate


def select(samples: list[float], rate: int, start: float | None, seconds: float | None) -> list[float]:
    """A slice of the signal, in seconds; either bound may be None."""
    lo = 0 if start is None else round(start * rate)
    hi = len(samples) if seconds is None else round((start or 0.0) * rate + seconds * rate)
    if lo < 0 or hi > len(samples) or hi <= lo:
        raise ValueError(f"wav_probe: window {lo}..{hi} is not inside {len(samples)} samples")
    return samples[lo:hi]


def _hann(n: int) -> list[float]:
    if n < 2:
        return [1.0] * n
    return [0.5 - 0.5 * math.cos(2 * math.pi * i / n) for i in range(n)]


def _power(windowed: list[float], rate: int, freq: float) -> float:
    """|X_freq|^2 of an already windowed signal, by Goertzel."""
    coeff = 2 * math.cos(2 * math.pi * freq / rate)
    s1 = s2 = 0.0
    for v in windowed:
        s0 = v + coeff * s1 - s2
        s2, s1 = s1, s0
    return s1 * s1 + s2 * s2 - coeff * s1 * s2


def _windowed(samples: list[float]) -> tuple[list[float], float]:
    window = _hann(len(samples))
    return [x * w for x, w in zip(samples, window)], sum(window)


def tone_amplitude(samples: list[float], rate: int, freq: float) -> float:
    """The amplitude of a tone at freq, through a Hann window (exact on a bin)."""
    windowed, gain = _windowed(samples)
    if gain == 0:
        return 0.0
    return 2 * math.sqrt(max(0.0, _power(windowed, rate, freq))) / gain


def peak_frequency(samples: list[float], rate: int, lo: float, hi: float, step: float = 4.0) -> float:
    """The strongest tone between lo and hi: a coarse scan, then 0.25 Hz steps around it."""
    windowed, gain = _windowed(samples)
    if gain == 0:
        return lo
    signed = lambda f: math.sqrt(max(0.0, _power(windowed, rate, f)))
    best = (signed(lo), lo)
    f = lo
    while f <= hi:
        a = signed(f)
        if a > best[0]:
            best = (a, f)
        f += step
    centre = best[1]
    f = centre - step
    while f <= centre + step:
        a = signed(f)
        if a > best[0]:
            best = (a, f)
        f += 0.25
    return best[1]


def _grid_power(windowed: list[float], rate: int, frame_rate: float, harmonics: int) -> float:
    """Sum of |X|^2 over the three bins around each frame-rate harmonic."""
    n = len(windowed)
    step = rate / n
    power = 0.0
    for h in range(1, harmonics + 1):
        f = frame_rate * h
        if f >= rate / 2:
            break
        for k in (f - step, f, f + step):
            power += _power(windowed, rate, k)
    return power


def raw_share(samples: list[float], rate: int, frame_rate: float, harmonics: int = 8) -> float:
    """The share of the signal's own energy on the frame-rate grid, 0..1."""
    windowed = [x * w for x, w in zip(samples, _hann(len(samples)))]
    total = sum(v * v for v in windowed)
    if total <= 0.0:
        return 0.0
    return max(0.0, 2 * _grid_power(windowed, rate, frame_rate, harmonics) / (len(samples) * total))


def raw_share_db(samples: list[float], rate: int, frame_rate: float, harmonics: int = 8) -> float:
    share = raw_share(samples, rate, frame_rate, harmonics)
    return -math.inf if share <= 0.0 else 10 * math.log10(share)


def buzz_power(samples: list[float], rate: int, frame_rate: float, harmonics: int = 3) -> float:
    """The share of the amplitude envelope that sits on the frame-rate grid."""
    n = len(samples)
    if n < 2:
        return 0.0
    window = _hann(n)
    envelope = [abs(x) * w for x, w in zip(samples, window)]
    gain = sum(window)
    mean = sum(envelope) / gain if gain else 0.0
    if mean <= 0.0:
        return 0.0
    window_sq = sum(w * w for w in window)
    if window_sq <= 0.0:
        return 0.0
    # the modulation's mean power is 2*sum(|X|^2)/N, the window's gain removed
    modulation = 2 * _grid_power(envelope, rate, frame_rate, harmonics) / n / window_sq
    return max(0.0, modulation / (mean * mean))


def buzz_db(samples: list[float], rate: int, frame_rate: float, harmonics: int = 3) -> float:
    """buzz_power as a level in dB (0 = all of the level, -inf = none)."""
    share = buzz_power(samples, rate, frame_rate, harmonics)
    return -math.inf if share <= 0.0 else 10 * math.log10(share)


def boundary_steps(samples: list[float], rate: int, frame_rate: float) -> tuple[float, float]:
    """The largest step within four samples of a block boundary, and in a block's interior."""
    block_f = rate / frame_rate
    block = round(block_f)
    if block < 4 or abs(block_f - block) > 0.01:
        raise ValueError(f"wav_probe: {rate} Hz over {frame_rate:g} Hz is not a block of samples")
    near = 0.0
    interior = 0.0
    for n in range(1, len(samples)):
        step = abs(samples[n] - samples[n - 1])
        if min(n % block, block - (n % block)) <= 4:
            near = max(near, step)
        else:
            interior = max(interior, step)
    return near, interior


def _flag(argv: list[str], name: str, default: str) -> str:
    if name in argv:
        return argv[argv.index(name) + 1]
    return default


def main(argv: list[str]) -> int:
    if not argv or "--help" in argv or "-h" in argv:
        print(__doc__)
        return 2
    path = argv[0]
    frame = float(_flag(argv, "--frame", "256"))
    harmonics = int(_flag(argv, "--harmonics", "3"))
    start = _flag(argv, "--start", "")
    seconds = _flag(argv, "--seconds", "")
    samples, rate = read_wav(path)
    window = select(samples, rate, float(start) if start else None, float(seconds) if seconds else None)
    rms = math.sqrt(sum(v * v for v in window) / len(window)) if window else 0.0
    report = {
        "file": path,
        "rate": rate,
        "seconds": len(window) / rate,
        "rms_dbfs": 20 * math.log10(rms) if rms else -math.inf,
        "frame": frame,
        "harmonics": harmonics,
        "buzz_share": buzz_power(window, rate, frame, harmonics),
        "buzz_db": buzz_db(window, rate, frame, harmonics),
        "step_near_reload": boundary_steps(window, rate, frame)[0],
        "step_widest": boundary_steps(window, rate, frame)[1],
    }
    if "--peak" in argv:
        report["frequency"] = peak_frequency(
            window, rate, float(_flag(argv, "--peak-lo", "100")), float(_flag(argv, "--peak-hi", "2000"))
        )
    report["step_ratio"] = (
        report["step_near_reload"] / report["step_widest"] if report["step_widest"] else 0.0
    )
    if "--raw" in argv:
        report["raw_share_db"] = raw_share_db(window, rate, frame)
    if "--json" in argv:
        print(json.dumps(report))
        return 0
    print(f"{path}: {rate} Hz, {report['seconds']:.3f} s, rms {report['rms_dbfs']:.1f} dBFS")
    print(f"  buzz at {frame:g} Hz x{harmonics}: {report['buzz_db']:+.1f} dB of the level "
          f"(share {report['buzz_share']:.3g})")
    if "frequency" in report:
        print(f"  tone {report['frequency']:.1f} Hz")
    if "raw_share_db" in report:
        print(f"  raw energy on the grid: {report['raw_share_db']:+.1f} dB")
    print(f"  step near a reload {report['step_near_reload']:.4f} vs widest "
          f"{report['step_widest']:.4f} (x{report['step_ratio']:.2f})")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
