"""S17f: is the stream gap-free at other pitches? The buzz at the block rate, in SameBoy.

Run: python3 -B -I spikes/s17f/pitch_audio.py

For each (X, RunDelay, RunPad) that pitches.py found: builds that pitch, renders the sine
stream and a wrong-phase control (RunDelay + 2), and prints the buzz at the block rate
(4,194,304 / (64 n) Hz, n = 2048 - X) per half second. Gap-free reads near -55 dB; missed
writes read -35 or louder. Leaves include/pitch.inc at 1793.
"""
import os
import subprocess
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.abspath(os.path.join(HERE, "..", ".."))
sys.path.insert(0, HERE)
sys.path.insert(0, os.path.join(ROOT, "scripts"))
import make_pitch  # noqa: E402
import wav_highpass  # noqa: E402
import wav_probe  # noqa: E402

GB = os.environ.get("LDH_GBCLI", os.path.join(ROOT, "..", "gbcli", "target-p9", "debug", "gbcli"))
OUT = os.path.join(ROOT, "local", "s17f")
CASES = [(1793, 13, 0), (1795, 12, 1), (1791, 12, 3), (1789, 13, 2), (1919, 29, 0), (1537, 45, 0), (1025, 109, 0)]


def render(label, delay, pad):
    wav = os.path.join(OUT, f"{label}.wav")
    subprocess.run([GB, "run", os.path.join(HERE, "build", "s17f.gb"), "--session", f"s17fp-{os.getpid()}-{label}",
                    "--from", "boot", "--patch", "RunSample=$01", "--patch", f"RunDelay=${delay:02X}",
                    "--patch", f"RunPad=${pad:02X}", "--frames", "360", "--wav", wav, "--channels", "each"],
                   cwd=ROOT, capture_output=True, check=True)
    hp = os.path.join(OUT, f"{label}-wave-hp.wav")
    wav_highpass.main([os.path.join(OUT, f"{label}-wave.wav"), hp])
    s, r = wav_probe.read_wav(hp)
    return s, r


def main():
    os.makedirs(OUT, exist_ok=True)
    for x, delay, pad in CASES:
        n = 2048 - x
        hz = 4194304 / (64 * n)
        open(os.path.join(HERE, "include", "pitch.inc"), "w").write(make_pitch.render(x))
        subprocess.run([GB, "build", HERE], cwd=ROOT, capture_output=True, check=True)
        for tag, d in (("ok", delay), ("wrong", delay + 2)):
            s, r = render(f"s17fp-{x}-{tag}", d, pad)
            v, t = [], 1.0
            while t + 0.5 <= len(s) / r:
                v.append(wav_probe.buzz_db(wav_probe.select(s, r, t, 0.5), r, hz))
                t += 0.5
            print(f"x={x} n={n} {hz:6.1f} Hz {tag:<5}: " + " ".join(f"{b:+6.1f}" for b in v), flush=True)
    open(os.path.join(HERE, "include", "pitch.inc"), "w").write(make_pitch.render(1793))
    subprocess.run([GB, "build", HERE], cwd=ROOT, capture_output=True, check=True)


main()
