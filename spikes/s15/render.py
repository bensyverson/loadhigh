"""Builds spike S15's audition ROM, renders it to WAV, and checks each handle.

Run: python3 -B -I spikes/s15/render.py [OUT_DIR]

OUT_DIR (default /Users/ben/git/loadhigh/local/s15-audition, gitignored) gets
00-audition.wav (the whole audition), one WAV and one piano roll per
segment (NN-name.wav, NN-name.png), and handles.txt, the per-segment
summary printed here. The ROM is copied to spikes/s15/s15-audition.gb.
gbcli is $GBCLI or ../gbcli's debug build.

Each segment's WAV is one gbcli run from the session's head until wSeg
names the next segment (wDone for the last), so the cuts fall on the step
that starts the next creature and each WAV ends with its beat of silence.
"""

import json
import os
import shutil
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
PROJECT = HERE / "audition"
ROM = PROJECT / "build" / "audition.gb"
REPO = HERE.parent.parent
GBCLI = os.environ.get("GBCLI", str(REPO.parents[0] / "gbcli" / "target" / "debug" / "gbcli"))
if not Path(GBCLI).exists():  # in a worktree, ../gbcli is beside the main checkout
    GBCLI = "/Users/ben/git/gbcli/target/debug/gbcli"
DEFAULT_OUT = Path("/Users/ben/git/loadhigh/local/s15-audition")
FPS = 59.7275

SEGMENTS = [
    "froggy", "big-miss-amelia", "sophia", "breadcat", "huggy", "zoey",
    "floppy", "cinnamon", "snowy", "sunny", "beijo",
    "stripey", "chocolate", "jizo", "ketchup",
    "band-a", "band-b",
]

NR10, NR12, NR14, NR22, NR24 = 0xFF10, 0xFF12, 0xFF14, 0xFF17, 0xFF19
NR13, NR23, NR32, NR33, NR34 = 0xFF13, 0xFF18, 0xFF1C, 0xFF1D, 0xFF1E
NR42, NR43, NR44 = 0xFF21, 0xFF22, 0xFF23


def gbcli(*args: str) -> dict:
    out = subprocess.run(
        [GBCLI, *args, "--json", "--dir", str(PROJECT)],
        cwd=PROJECT, capture_output=True, text=True, check=False,
    )
    if out.returncode != 0:
        sys.exit(f"gbcli {' '.join(args)} failed:\n{out.stdout}\n{out.stderr}")
    return json.loads(out.stdout)


def summarize(log: list[dict]) -> str:
    """The handles' register writes in one segment's audio log."""
    def vals(addr: int) -> list[int]:
        return [w["value"] for w in log if w["addr"] == addr]

    def triggers(addr: int) -> int:
        return sum(1 for v in vals(addr) if v & 0x80)

    def retunes(addr_hi: int) -> int:
        return sum(1 for v in vals(addr_hi) if not v & 0x80)

    parts = []
    if triggers(NR14):
        sweeps = sorted({f"${v:02X}" for v in vals(NR10)})
        parts.append(
            f"pulse1 notes={triggers(NR14)} env={sorted({f'${v:02X}' for v in vals(NR12) if v})} "
            f"NR10={sweeps} retunes={retunes(NR14)}"
        )
    if triggers(NR24):
        parts.append(
            f"pulse2 notes={triggers(NR24)} env={sorted({f'${v:02X}' for v in vals(NR22) if v})} "
            f"retunes={retunes(NR24)}"
        )
    if triggers(NR34):
        levels = [{0x20: "full", 0x40: "half", 0x60: "quarter"}.get(v, f"${v:02X}") for v in vals(NR32)]
        firsts = levels[:6]
        parts.append(
            f"wave notes={triggers(NR34)} NR32 writes={len(levels)} first={firsts} retunes={retunes(NR34)}"
        )
    if triggers(NR44):
        parts.append(
            f"noise hits={triggers(NR44)} NR43={sorted({f'${v:02X}' for v in vals(NR43)})} "
            f"NR42={sorted({f'${v:02X}' for v in vals(NR42) if v})}"
        )
    return "; ".join(parts)


def main() -> None:
    out_dir = Path(sys.argv[1]) if len(sys.argv) > 1 else DEFAULT_OUT
    out_dir.mkdir(parents=True, exist_ok=True)
    shutil.rmtree(PROJECT / "build", ignore_errors=True)
    shutil.rmtree(PROJECT / ".gbcli", ignore_errors=True)
    (PROJECT / ".gbcli").mkdir()
    subprocess.run([GBCLI, "build"], cwd=PROJECT, check=True, capture_output=True)
    shutil.copy(ROM, HERE / "s15-audition.gb")

    gbcli("run", str(ROM), "--session", "s15-whole", "--until", "[wDone] == 1",
          "--frames", "6000", "--wav", str(out_dir / "00-audition.wav"), "--wall-guard", "600")

    lines = []
    start = 0
    for i, name in enumerate(SEGMENTS):
        until = f"[wSeg] == {i + 1}" if i + 1 < len(SEGMENTS) else "[wDone] == 1"
        stem = f"{i + 1:02d}-{name}"
        res = gbcli(
            "run", str(ROM), "--session", "s15-cut", "--until", until, "--frames", "1200",
            "--audio-log", "--wav", str(out_dir / f"{stem}.wav"),
            "--piano", str(out_dir / f"{stem}.png"), "--scale", "4",
        )["result"]
        end = res["stop"]["time"]["frame"]
        (PROJECT / "build" / f"{stem}.json").write_text(json.dumps(res["audio"]["log"]))
        line = (f"{stem:20s} frames {start:5d}-{end:5d}  starts {start / FPS:5.1f} s  "
                f"{summarize(res['audio']['log'])}")
        print(line)
        lines.append(line)
        start = end
    (out_dir / "handles.txt").write_text("\n".join(lines) + "\n")


if __name__ == "__main__":
    main()
