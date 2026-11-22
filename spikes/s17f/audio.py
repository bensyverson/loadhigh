"""S17f: the halt-paced stream's audio against the gated stream's, in SameBoy.

Run: python3 -B -I spikes/s17f/audio.py

Renders the wave channel of the halt-paced stream (RunDelay 15, RunPad 2) playing
a sine (no block-rate content: the ideal reads near -60 dB or below) with no work,
with 50 units of work a slice, and two broken controls (a slice that overruns, a
write at the wrong phase), and the pad; prints the buzz at the block rate
(257.0 Hz) per half second, beside the ideal gap-free waveform's. Writes local/s17f/*.wav and the clips
local/fm/s17f-*.wav.
"""
import math
import os
import subprocess
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.abspath(os.path.join(HERE, "..", ".."))
sys.path.insert(0, os.path.join(ROOT, "scripts"))
import wav_highpass  # noqa: E402
import wav_probe  # noqa: E402

GB = os.environ.get("LDH_GBCLI", os.path.join(ROOT, "..", "gbcli", "target-p9", "debug", "gbcli"))
OUT = os.path.join(ROOT, "local", "s17f")
FM = os.path.join(ROOT, "local", "fm")
TAG = f"s17faudio-{os.getpid()}"
FRAMES = 360


def sh(a):
    return subprocess.run(a, cwd=ROOT, capture_output=True, text=True, check=True).stdout


def render(label, rom, patches):
    args = [GB, "run", rom, "--session", f"{TAG}-{label}", "--from", "boot"]
    for p in patches:
        args += ["--patch", p]
    sh(args + ["--frames", str(FRAMES), "--wav", os.path.join(OUT, f"{label}.wav"), "--channels", "each"])
    hp = os.path.join(OUT, f"{label}-wave-hp.wav")
    wav_highpass.main([os.path.join(OUT, f"{label}-wave.wav"), hp])
    return hp


def series(path, hz):
    s, r = wav_probe.read_wav(path)
    out, t = [], 1.0
    while t + 0.5 <= len(s) / r:
        out.append(wav_probe.buzz_db(wav_probe.select(s, r, t, 0.5), r, hz))
        t += 0.5
    return out


def clip(path, dst, start=1.0, seconds=2.0):
    s, r = wav_probe.read_wav(path)
    w = wav_probe.select(s, r, start, seconds)
    import wave
    with wave.open(dst, "wb") as f:
        f.setnchannels(1); f.setsampwidth(2); f.setframerate(r)
        f.writeframes(b"".join(int(max(-32768, min(32767, round(v * 32767)))).to_bytes(2, "little", signed=True) for v in w))


def ideal(path, label):
    """The buzz of the file's own gap-free waveform, windows as in the renders (from 1.0 s)."""
    data = open(path, "rb").read()[16:]
    vals = []
    for b in data:
        vals += [(b >> 4) - 7.5, (b & 15) - 7.5]
    rate = 8224
    out = []
    t = 1.0
    while int((t + 0.5) * rate) <= len(vals):
        w = vals[int(t * rate):int((t + 0.5) * rate)]
        m = sum(w) / len(w)
        out.append(wav_probe.buzz_db([x - m for x in w], rate, rate / 32))
        t += 0.5
    print(f"{'ideal ' + label:<17} buzz at 257 Hz per 0.5 s: " + " ".join(f"{x:+6.1f}" for x in out))


def main():
    os.makedirs(OUT, exist_ok=True)
    os.makedirs(FM, exist_ok=True)
    sh([GB, "build", HERE])
    f = os.path.join(HERE, "build", "s17f.gb")
    c = os.path.join(HERE, "..", "s17c", "build", "s17c.gb")
    cases = [
        ("sine-work0", f, ["RunSample=$01", "RunDelay=$0F", "RunPad=$02", "RunWork=$00"], 257.0),
        ("sine-work50", f, ["RunSample=$01", "RunDelay=$0F", "RunPad=$02", "RunWork=$32"], 257.0),
        ("sine-late-work57", f, ["RunSample=$01", "RunDelay=$0F", "RunPad=$02", "RunWork=$39"], 257.0),
        ("sine-wrongphase", f, ["RunSample=$01", "RunDelay=$0F", "RunPad=$00", "RunWork=$00"], 257.0),
        ("pad-work0", f, ["RunSample=$00", "RunDelay=$0F", "RunPad=$02", "RunWork=$00"], 257.0),
    ]
    for label, rom, patches, hz in cases:
        hp = render(label, rom, patches)
        v = series(hp, hz)
        print(f"{label:<14} buzz at {hz:.0f} Hz per 0.5 s: " + " ".join(f"{x:+6.1f}" for x in v))
        clip(hp, os.path.join(FM, f"s17f-{label}.wav"))
    rom = open(f, "rb").read()
    for name, off, n in (("sine", None, None), ("pad", None, None)):
        pass
    ideal(os.path.join(HERE, "include", "sine.bin"), "sine")
    ideal(os.path.join(HERE, "include", "pad8k.bin"), "pad")


main()
