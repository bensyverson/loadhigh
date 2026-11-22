"""S17d: the wave RAM write window probe, rendered in gbcli and measured.

Run: python3 -B -I spikes/s17d/run.py

gbcli's SameBoy lands a CPU write on a playing wave channel at one phase in 255
(emu_map.py), so here the sweep and fine-0360 read like the marker and the other
fixed phases like the plain tone's floor: that is the instrument check, not the
answer. The answer is Ben's DMG: record the same builds (the ROMs in
local/s17d/dmg/) and run
`python3 -B -I spikes/s17d/run.py --take DIR` on the folder of WAVs.

Writes local/s17d/report.txt, and the ROMs for the DMG to local/s17d/dmg/.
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
ROM = os.path.join(HERE, "build", "s17d.gb")
OUT = os.path.join(ROOT, "local", "s17d")
DMG = os.path.join(OUT, "dmg")
TAG = f"s17d-{os.getpid()}"

BLOCK_T = 16320
BLOCK_HZ = 4194304 / BLOCK_T  # 257.0 Hz
FRAMES = 240                  # 4 s: the sweep takes 255 blocks, about 1 s
WINDOW = 0.5                  # s, a window of the buzz-in-time table
HOP = 0.5

# label, marker, probe, step, delay (16 T units), fine (4 T units)
# fine-0360 is the one phase SameBoy lands (emu_map.py): the fixed-phase control
CASES = [
    ("plain", 0, 0, 0, 0, 0),
    ("marker", 1, 0, 0, 0, 0),
    ("sweep", 0, 1, 1, 0, 0),
    ("delay-0000", 0, 1, 0, 0, 0),
    ("delay-0256", 0, 1, 0, 16, 0),
    ("delay-0512", 0, 1, 0, 32, 0),
    ("delay-0768", 0, 1, 0, 48, 0),
    ("fine-0360", 0, 1, 0, 0, 90),
]


def sh(args: list[str]) -> subprocess.CompletedProcess:
    return subprocess.run(args, cwd=ROOT, capture_output=True, text=True, check=True)


def patch_args(marker: int, probe: int, step: int, delay: int, fine: int) -> list[str]:
    out: list[str] = []
    for name, value in (("RunMarker", marker), ("RunProbe", probe), ("RunStep", step),
                        ("RunDelay", delay), ("RunFine", fine)):
        out += ["--patch", f"{name}=${value:02X}"]
    return out


def render(label: str, marker: int, probe: int, step: int, delay: int, fine: int) -> str:
    sh([GB, "run", ROM, "--session", f"{TAG}-{label}", "--from", "boot",
        *patch_args(marker, probe, step, delay, fine), "--frames", str(FRAMES),
        "--wav", os.path.join(OUT, f"{label}.wav"), "--channels", "each"])
    hp = os.path.join(OUT, f"{label}-wave-hp.wav")
    wav_highpass.main([os.path.join(OUT, f"{label}-wave.wav"), hp])
    return hp


def buzz_series(path: str) -> list[float]:
    """The buzz at the block rate in each half second of a WAV, skipping the first 0.25 s."""
    samples, rate = wav_probe.read_wav(path)
    seconds = len(samples) / rate
    out = []
    start = 0.25
    while start + WINDOW <= seconds:
        out.append(wav_probe.buzz_db(wav_probe.select(samples, rate, start, WINDOW), rate, BLOCK_HZ))
        start += HOP
    return out


def row(label: str, series: list[float]) -> str:
    return f"{label:<14} " + " ".join(f"{v:+6.1f}" for v in series)


def verdict(plain: list[float], series: list[float]) -> str:
    """Landed if any half second reads 10 dB above the plain tone's loudest."""
    floor = max(plain)
    peak = max(series)
    return f"{'LANDED' if peak > floor + 10 else 'no landing'} (peak {peak:+.1f} dB, floor {floor:+.1f} dB)"


def report(series_by_label: dict[str, list[float]], lines: list[str]) -> None:
    n = max(len(s) for s in series_by_label.values())
    lines.append(f"buzz at {BLOCK_HZ:.1f} Hz (the block rate), dB, per {WINDOW} s window from 0.25 s")
    lines.append(f"{'':<14} " + " ".join(f"{0.25 + i * HOP:5.2f}s" for i in range(n)))
    for label, series in series_by_label.items():
        lines.append(row(label, series))
    lines.append("")
    plain = series_by_label["plain"]
    marker = series_by_label.get("marker")
    if marker is not None:
        lines.append(f"control: the marker reads {max(marker):+.1f} dB against the plain tone's "
                     f"{max(plain):+.1f} dB, so a landed write is {max(marker) - max(plain):.1f} dB "
                     f"above the floor here")
    for label, series in series_by_label.items():
        if label not in ("plain", "marker"):
            lines.append(f"{label:<14} {verdict(plain, series)}")


RATE = 49344  # 192 samples a 257.0 Hz block, so wav_probe's grid is whole


def pcm16(path: str, folder: str) -> str:
    """A 16-bit mono WAV at RATE (the interface's 32-bit float files, via afconvert)."""
    pcm = os.path.join(folder, "pcm")
    os.makedirs(pcm, exist_ok=True)
    dest = os.path.join(pcm, os.path.basename(path).split("-1-")[-1])
    if not os.path.exists(dest):
        subprocess.run(["afconvert", "-f", "WAVE", "-d", f"LEI16@{RATE}", "-r", str(RATE), path, dest],
                       check=True)
    return dest


def find(folder: str, label: str) -> str | None:
    """DIR/<label>.wav, or the interface's NNNNNN_NNNN-1-<label>.wav (the newest)."""
    exact = os.path.join(folder, f"{label}.wav")
    if os.path.exists(exact):
        return exact
    hits = sorted(f for f in os.listdir(folder) if f.endswith(f"-1-{label}.wav"))
    return os.path.join(folder, hits[-1]) if hits else None


def take(folder: str) -> int:
    """Reads Ben's recordings: a WAV per case (see `find`); a sweep that holds the chime shows it as quiet windows."""
    series = {}
    for label, *_ in CASES:
        path = find(folder, label)
        if path is None:
            print(f"missing {label}")
            continue
        hp = os.path.join(folder, "pcm", f"{label}-hp.wav")
        wav_highpass.main([pcm16(path, folder), hp])
        series[label] = buzz_series(hp)
    if "plain" not in series:
        print("no plain recording: nothing to compare against")
        return 1
    lines: list[str] = []
    report(series, lines)
    print("\n".join(lines))
    return 0


def main(argv: list[str]) -> int:
    if argv[:1] == ["--take"]:
        return take(argv[1])
    os.makedirs(OUT, exist_ok=True)
    os.makedirs(DMG, exist_ok=True)
    sh([GB, "build", HERE])
    lines = [f"S17d report: gbcli {GB}; the wave channel alone, high-passed by scripts/wav_highpass.py",
             "SameBoy lands a write at one phase in 255 (emu_map.py): the sweep and fine-0360 should land "
             "here, the other fixed phases not. This run checks the instrument, not the DMG.", ""]
    series = {}
    for label, marker, probe, step, delay, fine in CASES:
        series[label] = buzz_series(render(label, marker, probe, step, delay, fine))
    report(series, lines)
    lines.append("")
    lines.append("the DMG's ROMs (patched copies of build/s17d.gb), one per case:")
    rom = open(ROM, "rb").read()
    syms = {}
    for line in open(os.path.join(HERE, "build", "s17d.sym")):
        parts = line.split()
        if len(parts) == 2 and parts[1] in ("RunMarker", "RunProbe", "RunStep", "RunDelay", "RunFine"):
            bank, addr = parts[0].split(":")
            syms[parts[1]] = int(addr, 16)
    for label, marker, probe, step, delay, fine in CASES:
        data = bytearray(rom)
        for name, value in (("RunMarker", marker), ("RunProbe", probe), ("RunStep", step),
                            ("RunDelay", delay), ("RunFine", fine)):
            data[syms[name]] = value
        # the header checksum covers $0134-$014C only, so the config bytes need no fixing
        path = os.path.join(DMG, f"s17d-{label}.gb")
        with open(path, "wb") as f:
            f.write(data)
        lines.append(f"  {path}")
    text = "\n".join(lines)
    print(text)
    with open(os.path.join(OUT, "report.txt"), "w") as f:
        f.write(text + "\n")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
