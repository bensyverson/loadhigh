"""Runs every S17 case in gbcli, probes the audio and prints the finding's table.

Run: python3 -B -I spikes/s17/run.py [--out DIR]
Writes the WAVs and report.txt to local/s17 (gitignored).
"""

import json
import os
import subprocess
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.abspath(os.path.join(HERE, "..", ".."))
sys.path.insert(0, os.path.join(ROOT, "scripts"))
import wav_highpass  # noqa: E402
import wav_probe  # noqa: E402

GB = os.environ.get("LDH_GBCLI", os.path.join(ROOT, "..", "gbcli", "target", "debug", "gbcli"))
ROM = os.path.join(HERE, "build", "s17.gb")
OUT = os.path.join(ROOT, "local", "s17")
TAG = f"s17run-{os.getpid()}"

# mode, pitch, sample, reload rate (Hz), label
CASES = [
    (0, 0, 0, 256.0, "static-tone"),
    (1, 0, 0, 256.0, "timer-tone"),
    (1, 1, 0, 341.3333, "timer-tone-up5"),
    (1, 2, 0, 192.7529, "timer-tone-down5"),
    (1, 3, 0, 256.0, "timer-fit-tone"),
    (2, 0, 0, 256.0, "poll-tone"),
    (1, 0, 1, 256.0, "timer-pad"),
    (2, 0, 1, 256.0, "poll-pad"),
]


def sh(args: list[str], **kw) -> subprocess.CompletedProcess:
    return subprocess.run(args, cwd=ROOT, capture_output=True, text=True, check=True, **kw)


def run_case(mode: int, pitch: int, sample: int, frames: int, label: str, session: str,
             delay: int = 0) -> tuple[str, str]:
    cmd = [
        GB, "run", ROM, "--session", session, "--from", "boot",
        "--patch", f"RunMode=${mode:02X}", "--patch", f"RunPitch=${pitch:02X}",
        "--patch", f"RunSample=${sample:02X}", "--patch", f"RunDelay=${delay:02X}",
        "--frames", str(frames),
        "--wav", os.path.join(OUT, f"{label}.wav"), "--channels", "each",
    ]
    out = sh(cmd).stdout
    raw = os.path.join(OUT, f"{label}-wave.wav")
    hp = os.path.join(OUT, f"{label}-wave-hp.wav")
    wav_highpass.main([raw, hp])
    return out, hp


def probe(hp: str, frame: float, start: float, seconds: float, peak: bool) -> dict:
    samples, rate = wav_probe.read_wav(hp)
    window = wav_probe.select(samples, rate, start, seconds)
    row = {
        "buzz_db": wav_probe.buzz_db(window, rate, frame),
        "raw_db": wav_probe.raw_share_db(window, rate, frame),
        "steps": wav_probe.boundary_steps(window, rate, frame),
    }
    if peak:
        row["peak"] = wav_probe.peak_frequency(window, rate, 600, 1600)
    return row


def main(argv: list[str]) -> int:
    out = os.path.join(ROOT, "local", "s17")
    if "--out" in argv:
        out = argv[argv.index("--out") + 1]
    globals()["OUT"] = out
    os.makedirs(OUT, exist_ok=True)
    sh([GB, "build", HERE])
    lines = []
    for mode, pitch, sample, frame, label in CASES:
        session = f"{TAG}-{label}"
        _, hp = run_case(mode, pitch, sample, 360 if sample else 240, label, session)
        row = probe(hp, frame, 1.0 if sample else 0.2, 1.0, peak=True)
        near, interior = row["steps"]
        line = (
            f"{label:<18} mode {mode} pitch {pitch} sample {sample}: "
            f"buzz {row['buzz_db']:+6.1f} dB, raw {row['raw_db']:+7.1f} dB, "
            f"step x{near / interior if interior else 0:.2f}, tone {row['peak']:.1f} Hz"
        )
        print(line)
        lines.append(line)
    # the timer reload's cycles, at each pitch
    for p, name, period in ((0, "0", 16384), (1, "+5", 12288), (2, "-5", 21760)):
        s = f"{TAG}-m{p}"
        run_case(1, p, 0, 2, f"measure-{p}", s)
        m = sh([GB, "measure", "$0050..MainLoop", "--session", s, "--iterations", "16"])
        mean = [ln for ln in m.stdout.splitlines() if ln.startswith("t ")][0]
        cycles = float(mean.split("mean=")[1])
        cpu = 100 * cycles / period
        line = f"timer reload {name:>2}: {mean.strip()}  CPU {cpu:.2f}% of a {period} T block"
        print(line)
        lines.append(line)
    # the reload's position in the waveform moves the buzz: sweep the start delay
    for sample, name, frames, start in ((0, "tone", 240, 0.2), (1, "pad", 360, 1.0)):
        vals = []
        for d in range(0, 256, 32):
            label = f"phase-{name}-{d}"
            _, hp = run_case(1, 0, sample, frames, label, f"{TAG}-{label}", delay=d)
            vals.append(probe(hp, 256.0, start, 1.0, peak=False)["buzz_db"])
        line = (
            f"timer {name} at start delays 0..224: buzz {min(vals):+.1f} to {max(vals):+.1f} dB "
            f"(the retrigger fixes the gap's position, so it does not move)"
        )
        print(line)
        lines.append(line)
    # the poll's write body and block period
    run_case(2, 0, 0, 2, "measure-poll", f"{TAG}-measure-poll")
    for span in ("PollReload..PollLoop", "PollReload..PollReload"):
        m = sh([GB, "measure", span, "--session", f"{TAG}-measure-poll", "--iterations", "16"])
        line = f"poll {span}: " + [ln for ln in m.stdout.splitlines() if ln.startswith("t ")][0]
        print(line)
        lines.append(line)
    # the active sweep: count the log's writes and read wave RAM back
    _, _ = run_case(3, 0, 0, 3, "active-tone", f"{TAG}-active")
    log = json.loads(sh([
        GB, "run", ROM, "--session", f"{TAG}-active-log", "--from", "boot",
        "--patch", "RunMode=$03", "--patch", "RunPitch=$00", "--patch", "RunSample=$00",
        "--patch", "RunDelay=$00", "--frames", "3", "--audio-log", "--json",
    ]).stdout)
    effects = {}
    for row in log["result"]["audio"]["log"]:
        effects[row.get("effect")] = effects.get(row.get("effect"), 0) + 1
    view = sh([GB, "view", "memory", "$C010", "16", "--session", f"{TAG}-active"])
    line = f"active sweep: effects {effects}"
    print(line)
    lines.append(line)
    line = "  wave RAM after the sweep: " + view.stdout.splitlines()[-2].strip()
    print(line)
    lines.append(line)
    with open(os.path.join(OUT, "report.txt"), "w") as f:
        f.write("\n".join(lines) + "\n")
    print(f"wrote {os.path.join(OUT, 'report.txt')}")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
