"""S17e step 1 in SameBoy: which phases land, and which byte does a landed write replace?

Run: python3 -B -I spikes/s17e/emu_map.py

The writer puts $FF at wave RAM byte 0 once a block (16,384 T), at a phase of
RunDelay * 16 + RunFine * 4 T after the trigger, for every phase to 4,096 T (the
channel moves on a byte every 1,020 T at x = 1793; `--x1792` maps s17e's ROM, x = 1792), the DAC is
stopped by a CPU write after four frames and wave RAM is read back. A byte that
differs from the table was replaced by a landed write. If the landed byte moves
with the delay, a write replaces the byte the channel is fetching; if it is
always byte 0, the address written.
"""

import os
import subprocess
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.abspath(os.path.join(HERE, "..", ".."))
GB = os.environ.get("LDH_GBCLI", os.path.join(ROOT, "..", "gbcli", "target-p9", "debug", "gbcli"))
ROM = os.path.join(HERE, "..", "s17d", "build", "s17d.gb" if "--x1792" not in sys.argv else "s17e.gb")
if "--x1792" in sys.argv:
    ROM = os.path.join(HERE, "build", "s17e.gb")
OUT = os.path.join(ROOT, "local", "s17e")
TAG = f"s17emap-{os.getpid()}"
TABLE = bytes.fromhex("8EFE8202" * 4)
FRAMES = 4
SPAN = 4096  # T from the trigger: four byte periods


def sh(args: list[str]) -> str:
    return subprocess.run(args, cwd=ROOT, capture_output=True, text=True, check=True).stdout


def wave_after(delay: int, fine: int) -> bytes:
    session = f"{TAG}-{delay}-{fine}"
    sh([GB, "run", ROM, "--session", session, "--from", "boot",
        "--patch", "RunProbe=$01", "--patch", f"RunDelay=${delay:02X}", "--patch", f"RunFine=${fine:02X}",
        "--frames", str(FRAMES)])
    sh([GB, "write", "$FF1A=$00", "--session", session])
    for line in sh([GB, "view", "memory", "$FF30", "16", "--session", session]).splitlines():
        if line.strip().startswith("$FF30 "):
            return bytes.fromhex("".join(line.split()[1:17]))
    raise RuntimeError("no wave RAM line")


def main() -> int:
    os.makedirs(OUT, exist_ok=True)
    lines = [f"S17e emulator map: gbcli {GB}, ROM {os.path.relpath(ROM, ROOT)}, {FRAMES} frames a phase",
             "phase T = RunDelay*16 + RunFine*4 after the trigger; bytes = wave RAM bytes that differ "
             "from the table, with their new values", ""]
    landed = []
    for t in range(0, SPAN, 4):
        got = wave_after(t // 16, (t % 16) // 4)
        changed = [(i, got[i]) for i in range(16) if got[i] != TABLE[i]]
        if changed:
            landed.append((t, changed))
    lines.append(f"{len(landed)} of {SPAN // 4} phases landed")
    for t, changed in landed:
        lines.append(f"  {t:5d} T: " + ", ".join(f"byte {i} -> ${v:02X}" for i, v in changed))
    text = "\n".join(lines)
    print(text)
    with open(os.path.join(OUT, "emu-map.txt"), "w") as f:
        f.write(text + "\n")
    return 0


if __name__ == "__main__":
    sys.exit(main())
