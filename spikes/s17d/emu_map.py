"""S17d: which write phases does gbcli's SameBoy land on a playing wave channel?

Run: python3 -B -I spikes/s17d/emu_map.py [FINE_STEP]   (default 1: all 255 phases)

For each RunFine k (4 T a unit, from the trigger) the ROM writes $FF to wave RAM
byte 0 once a block, at a phase fixed by k. After a few frames the DAC is turned
off by a CPU write (`gbcli write NR30=0`, no frame run, so the probe cannot touch
wave RAM again) and wave RAM is read back: a byte that is not the table's own was
changed by a write that landed on the byte the channel was reading. Byte 0 is
the probe's own target, so a landing there reads as $FF, the table's byte 0 being
$8E.

This is the emulator's answer, not the DMG's: it shows how SameBoy models the
window, so the DMG's recording has a map to be read against.
"""

import os
import subprocess
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.abspath(os.path.join(HERE, "..", ".."))
GB = os.environ.get("LDH_GBCLI", os.path.join(ROOT, "..", "gbcli", "target-p9", "debug", "gbcli"))
ROM = os.path.join(HERE, "build", "s17d.gb")
OUT = os.path.join(ROOT, "local", "s17d")
TAG = f"s17dmap-{os.getpid()}"
TABLE = bytes.fromhex("8EFE8202" * 4)
FRAMES = 4


def sh(args: list[str]) -> str:
    return subprocess.run(args, cwd=ROOT, capture_output=True, text=True, check=True).stdout


def wave_after(fine: int, delay: int = 0, step: int = 0, frames: int = FRAMES) -> bytes:
    """Wave RAM after the probe ran `frames` frames at this phase, the DAC then stopped."""
    session = f"{TAG}-{fine}-{delay}-{step}"
    sh([GB, "run", ROM, "--session", session, "--from", "boot",
        "--patch", "RunProbe=$01", "--patch", f"RunStep=${step:02X}",
        "--patch", f"RunDelay=${delay:02X}", "--patch", f"RunFine=${fine:02X}",
        "--frames", str(frames)])
    sh([GB, "write", "$FF1A=$00", "--session", session])
    for line in sh([GB, "view", "memory", "$FF30", "16", "--session", session]).splitlines():
        if line.strip().startswith("$FF30 "):
            return bytes.fromhex("".join(line.split()[1:17]))
    raise RuntimeError("no wave RAM line")


def main(argv: list[str]) -> int:
    stride = int(argv[0]) if argv else 1
    os.makedirs(OUT, exist_ok=True)
    landed = []
    lines = [f"S17d emulator map: gbcli {GB}, {FRAMES} frames a phase, RunFine step {stride} (4 T a unit)",
             "k = RunFine; changed = wave RAM bytes that differ from the table (byte 0 reads $FF "
             "if hit: its own target)", ""]
    for k in range(0, 255, stride):
        got = wave_after(k)
        changed = [i for i in range(16) if got[i] != TABLE[i] and not (i == 0 and got[0] == 0xFF and False)]
        hit = bool(changed)
        if hit:
            landed.append(k)
        lines.append(f"k={k:3d} ({4 * k:4d} T): " + (f"LANDED bytes {changed}" if hit else "-"))
    lines.append("")
    lines.append(f"phases that landed: {len(landed)} of {len(range(0, 255, stride))}: {landed}")
    text = "\n".join(lines)
    print(text)
    with open(os.path.join(OUT, "emu-map.txt"), "w") as f:
        f.write(text + "\n")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
