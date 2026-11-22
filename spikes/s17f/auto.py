"""S17f: the auto-calibration take (RunAuto=1): which of 12 settings streams cleanly?

Run: python3 -B -I spikes/s17f/auto.py                 # SameBoy's take
     python3 -B -I spikes/s17f/auto.py --take FILE.wav   # Ben's DMG recording of the take

The ROM steps through AutoTable's 12 (RunDelay, RunPad) settings, 2 s each, with
a short silence between them (the DAC is off while the table reloads), and
repeats. The analysis splits the recording at the silences and prints each
segment's buzz at 257.0 Hz of the sine stream: about -53 dB is a clean stream (the
ideal's own floor is -52), a missed byte is far above it. The first cartridge
segment after the boot chime is step 0.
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
STEPS = [(d, p) for d in (14, 15, 16) for p in range(4)]
WORK = [0, 10, 20, 30, 36, 40, 44, 46, 48, 50, 52, 54]


def segments(samples, rate, frame=0.02, quiet_db=-45.0, min_gap=0.03, min_len=0.5):
    """(start s, end s) of each stretch of sound longer than min_len, split at silences."""
    n = int(frame * rate)
    loud = []
    for i in range(0, len(samples) - n, n):
        rms = math.sqrt(sum(x * x for x in samples[i:i + n]) / n)
        loud.append(20 * math.log10(rms) > quiet_db if rms > 0 else False)
    out, start, quiet = [], None, 0
    for k, on in enumerate(loud):
        if on:
            if start is None:
                start = k
            quiet = 0
        elif start is not None:
            quiet += 1
            if quiet * frame >= min_gap:
                end = k - quiet + 1
                if (end - start) * frame >= min_len:
                    out.append((start * frame, end * frame))
                start, quiet = None, 0
    if start is not None and (len(loud) - start) * frame >= min_len:
        out.append((start * frame, len(loud) * frame))
    return out


WORKTAKE = "--work" in sys.argv


def report(path):
    samples, rate = wav_probe.read_wav(path)
    segs = segments(samples, rate)
    print(f"{len(segs)} segments in {len(samples) / rate:.1f} s")
    for k, (a, b) in enumerate(segs):
        w = wav_probe.select(samples, rate, a + 0.3, min(1.0, b - a - 0.4))
        buzz = wav_probe.buzz_db(w, rate, 257.0)
        d, p = STEPS[k % 12]
        what = f"work {WORK[k % 12]:2d} units ({16 * WORK[k % 12]} T)?" if WORKTAKE else f"delay {d} pad {p}?"
        print(f"  segment {k:2d} {a:6.2f}-{b:6.2f} s  (step {k % 12}: {what})  buzz {buzz:+6.1f} dB")


def main(argv):
    os.makedirs(OUT, exist_ok=True)
    argv = [a for a in argv if a != "--work"]
    if argv[:1] == ["--take"]:
        hp = os.path.join(OUT, "take-hp.wav")
        src = argv[1]
        dest = os.path.join(OUT, "take-pcm.wav")
        subprocess.run(["afconvert", "-f", "WAVE", "-d", "LEI16@49344", "-r", "49344", src, dest], check=True)
        wav_highpass.main([dest, hp])
        report(hp)
        return 0
    subprocess.run([GB, "build", HERE], cwd=ROOT, capture_output=True, check=True)
    rom = os.path.join(HERE, "build", "s17f.gb")
    subprocess.run([GB, "run", rom, "--session", f"s17fauto-{os.getpid()}", "--from", "boot",
                    "--patch", "RunSample=$01", "--patch", f"RunAuto=${2 if WORKTAKE else 1:02X}", "--patch", "RunDelay=$0F",
                    "--patch", "RunPad=$02", "--frames", "1700",
                    "--wav", os.path.join(OUT, "auto.wav"), "--channels", "each"],
                   cwd=ROOT, capture_output=True, check=True)
    hp = os.path.join(OUT, "auto-wave-hp.wav")
    wav_highpass.main([os.path.join(OUT, "auto-wave.wav"), hp])
    report(hp)
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
