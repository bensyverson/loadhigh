"""S17c: the reload's gate at 8 kHz beside 4 kHz, measured and given to Ben.

Run: python3 -B -I spikes/s17c/run.py

Writes local/s17c/report.txt (the figures) and four 1-second clips in local/fm/:
s17c-tone-8k-gate256.wav, s17c-tone-4k-gate128.wav and the pad's pair, all cut
from the same window with no gain applied, so an A/B compares the gate and the
top end, not the level.

The gate is the DAC-off window around each 32-sample reload: 256 times a second
at 8,192 Hz and 128 at 4,096 Hz, with the same 348 T hole either way, so it is
half the fraction of a block at 4 kHz. The floor at each rate is the static
table (no reloads) at that rate.
"""

import math
import os
import subprocess
import sys
import wave

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.abspath(os.path.join(HERE, "..", ".."))
sys.path.insert(0, os.path.join(ROOT, "scripts"))
import wav_highpass  # noqa: E402
import wav_probe  # noqa: E402

GB = os.environ.get("LDH_GBCLI", os.path.join(ROOT, "..", "gbcli", "target-p9", "debug", "gbcli"))
ROM = os.path.join(HERE, "build", "s17c.gb")
OUT = os.path.join(ROOT, "local", "s17c")
FM = os.path.join(ROOT, "local", "fm")
TAG = f"s17c-{os.getpid()}"

# mode, pitch, sample, gate Hz, window start s, frames, label
CASES = [
    (0, 0, 0, 256.0, 0.25, 240, "static-tone-8k"),
    (1, 0, 0, 256.0, 0.25, 240, "timer-tone-8k"),
    (0, 4, 2, 128.0, 0.25, 240, "static-tone-4k"),
    (1, 4, 2, 128.0, 0.25, 240, "timer-tone-4k"),
    (1, 0, 1, 256.0, 1.00, 360, "timer-pad-8k"),
    (1, 4, 3, 128.0, 1.00, 360, "timer-pad-4k"),
]
CLIPS = {  # what Ben hears: the streamed ones, one second each, same window
    "timer-tone-8k": "s17c-tone-8k-gate256.wav",
    "timer-tone-4k": "s17c-tone-4k-gate128.wav",
    "timer-pad-8k": "s17c-pad-8k-gate256.wav",
    "timer-pad-4k": "s17c-pad-4k-gate128.wav",
}


def sh(args: list[str]) -> subprocess.CompletedProcess:
    return subprocess.run(args, cwd=ROOT, capture_output=True, text=True, check=True)


def run_case(mode: int, pitch: int, sample: int, frames: int, label: str) -> str:
    """Renders one case; returns the high-passed wave channel's WAV."""
    sh([GB, "run", ROM, "--session", f"{TAG}-{label}", "--from", "boot",
        "--patch", f"RunMode=${mode:02X}", "--patch", f"RunPitch=${pitch:02X}",
        "--patch", f"RunSample=${sample:02X}", "--patch", "RunDelay=$00",
        "--frames", str(frames),
        "--wav", os.path.join(OUT, f"{label}.wav"), "--channels", "each"])
    raw = os.path.join(OUT, f"{label}-wave.wav")
    hp = os.path.join(OUT, f"{label}-wave-hp.wav")
    wav_highpass.main([raw, hp])
    return hp


def _amp(window: list[float], rate: int, freq: float) -> float:
    """A tone's amplitude through a Hann window (exact on a bin)."""
    hann = wav_probe._hann(len(window))
    gain = sum(hann)
    power = wav_probe._power([x * h for x, h in zip(window, hann)], rate, freq)
    return 2 * math.sqrt(max(0.0, power)) / gain


def write_clip(src: str, start: float, seconds: float, dst: str) -> tuple[float, float]:
    """One second of a WAV as a 16-bit mono clip; returns (RMS dBFS, peak Hz)."""
    samples, rate = wav_probe.read_wav(src)
    window = wav_probe.select(samples, rate, start, seconds)
    rms = math.sqrt(sum(v * v for v in window) / len(window))
    with wave.open(dst, "wb") as w:
        w.setnchannels(1)
        w.setsampwidth(2)
        w.setframerate(rate)
        w.writeframes(b"".join(
            int(max(-32768, min(32767, round(v * 32767)))).to_bytes(2, "little", signed=True)
            for v in window
        ))
    return (20 * math.log10(rms) if rms else -math.inf,
            wav_probe.peak_frequency(window, rate, 200, 1500))


def main() -> int:
    os.makedirs(OUT, exist_ok=True)
    os.makedirs(FM, exist_ok=True)
    sh([GB, "build", HERE])
    lines: list[str] = []

    def emit(text: str) -> None:
        print(text)
        lines.append(text)

    emit(f"S17c report — gbcli {GB}; the wave channel alone, gbcli's WAV at 32,768 Hz, "
         f"high-passed by scripts/wav_highpass.py")
    emit("")
    rows = {}
    for mode, pitch, sample, gate, start, frames, label in CASES:
        hp = run_case(mode, pitch, sample, frames, label)
        samples, rate = wav_probe.read_wav(hp)
        window = wav_probe.select(samples, rate, start, 1.0)
        near, interior = wav_probe.boundary_steps(window, rate, gate)
        rows[label] = {
            "buzz": wav_probe.buzz_db(window, rate, gate),
            "raw": wav_probe.raw_share_db(window, rate, gate),
            "peak": wav_probe.peak_frequency(window, rate, 200, 1500),
            "step": near / interior if interior else 0.0,
            "rms": 20 * math.log10(math.sqrt(sum(v * v for v in window) / len(window)) or 1),
        }
        r = rows[label]
        emit(f"{label:<16} gate {gate:5.0f} Hz: buzz {r['buzz']:+6.1f} dB, raw {r['raw']:+7.1f} dB, "
             f"tone {r['peak']:7.1f} Hz, step x{r['step']:.2f}, RMS {r['rms']:+.1f} dBFS")
    emit("")
    emit("the gate, against each rate's own no-reload floor:")
    for sound in ("tone", "pad"):
        for rate, gate in (("8k", 256.0), ("4k", 128.0)):
            key = f"timer-{sound}-{rate}"
            floor = rows[f"static-tone-{rate}"]["buzz"]
            emit(f"  {sound:<4} {rate}: {rows[key]['buzz']:+6.1f} dB at {gate:3.0f} Hz "
                 f"against the static tone's {floor:+6.1f} dB floor")
    emit("")
    emit("the gate's first three sideband pairs below the tone, in dB re the tone "
         "(the buzz's own spectral strength):")
    for rate, f, gate in (("8k", 1024.0, 256.0), ("4k", 512.0, 128.0)):
        s, sr = wav_probe.read_wav(os.path.join(OUT, f"timer-tone-{rate}-wave-hp.wav"))
        w = wav_probe.select(s, sr, 0.25, 1.0)
        fund = _amp(w, sr, f)
        cells = []
        for k in (1, 2, 3):
            pair = [_amp(w, sr, f + sign * k * gate) for sign in (-1, 1)]
            cells.append(f"k{k} {20 * math.log10(max(pair) / fund):+6.1f}")
        emit(f"  tone {rate}: tone {f:.0f} Hz, gate {gate:.0f} Hz — " + ", ".join(cells))
    emit("")
    emit("the clips Ben hears (local/fm/, the same 1.0 s window and the same gain):")
    for key, name in CLIPS.items():
        mode, pitch, sample, gate, start, frames, _ = next(c for c in CASES if c[6] == key)
        hp = os.path.join(OUT, f"{key}-wave-hp.wav")
        rms, peak = write_clip(hp, start, 1.0, os.path.join(FM, name))
        emit(f"  {name:<26} {key:<15} {peak:7.1f} Hz, RMS {rms:+.1f} dBFS")
    emit("")
    emit("to listen for: the 8 kHz files carry the gate at 256 Hz (a tone an octave above the")
    emit("4 kHz one's 128 Hz) and a top end to 4 kHz; the 4 kHz files have half the top end.")
    emit("What should differ is the top end; what the ear must judge is whether the 128 Hz gate")
    emit("is quieter/harder to hear than the 256 Hz one. The two tones are 1,024 Hz and 512 Hz,")
    emit("eight samples a cycle at each rate, so the pitch difference is by design.")
    with open(os.path.join(OUT, "report.txt"), "w") as f:
        f.write("\n".join(lines) + "\n")
    print(f"wrote {os.path.join(OUT, 'report.txt')}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
