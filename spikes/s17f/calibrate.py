"""S17f: does the halt-paced stream land every byte, and at which RunDelay/RunPad?

Run: python3 -B -I spikes/s17f/calibrate.py            # the search: 64 delays x 4 pads
     python3 -B -I spikes/s17f/calibrate.py DELAY PAD [WORK]   # one setting, verbose

Each setting runs the ROM for a while, stops at Slice0 (a block boundary: the
block just written is complete), stops the DAC with a CPU write (gbcli write
NR30=0), and reads wave RAM and the stream pointer back. The stream's last 16
bytes are what wave RAM should hold, rotated by the byte the first write landed
on (the stream is then that many bytes late, which is no audible fault). The
score is the bytes that match at the best rotation: 16 means every write landed.
"""

import os
import subprocess
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.abspath(os.path.join(HERE, "..", ".."))
GB = os.environ.get("LDH_GBCLI", os.path.join(ROOT, "..", "gbcli", "target-p9", "debug", "gbcli"))
ROM = os.path.join(HERE, "build", "s17f.gb")
OUT = os.path.join(ROOT, "local", "s17f")
TAG = f"s17f-{os.getpid()}"
FRAMES = 40


def sh(args: list[str], check: bool = True) -> str:
    r = subprocess.run(args, cwd=ROOT, capture_output=True, text=True, check=check)
    return r.stdout


def view(session: str, addr: str, n: int) -> bytes:
    for line in sh([GB, "view", "memory", addr, str(n), "--session", session]).splitlines():
        parts = line.split()
        if parts and parts[0].startswith("$") and len(parts) > 1 and parts[0] != "memory":
            if len(bytes.fromhex("".join(parts[1:1 + n]))) == n:
                return bytes.fromhex("".join(parts[1:1 + n]))
    raise RuntimeError(f"no bytes at {addr}")


def attempt(delay: int, pad: int, work: int = 0, frames: int = FRAMES, verbose: bool = False) -> tuple[int, int, int]:
    """(best score, rotation, stream pointer) for one setting."""
    session = f"{TAG}-{delay}-{pad}-{work}"
    sh([GB, "run", ROM, "--session", session, "--from", "boot",
        "--patch", f"RunDelay=${delay:02X}", "--patch", f"RunPad=${pad:02X}", "--patch", f"RunWork=${work:02X}",
        "--frames", str(frames)])
    sh([GB, "run", "--session", session, "--to", "Slice0", "--frames", "6"], check=False)
    sh([GB, "write", "$FF1A=$00", "--session", session])
    wave = view(session, "$FF30", 16)
    ptr = int(sh([GB, "read", "hl", "--session", session]).split("value=")[1].split()[0])
    end = int.from_bytes(view(session, "$C004", 2), "little")  # wLoopEnd
    rom = open(ROM, "rb").read()
    if ptr == int.from_bytes(view(session, "$C002", 2), "little"):  # the block ended at the loop's end
        ptr = end
    block = rom[ptr - 16:ptr]  # bank 1 sits at $4000 in the ROM file as well
    best = (0, 0)
    for r in range(16):
        score = sum(1 for j in range(16) if wave[(r + j) % 16] == block[j])
        if score > best[0]:
            best = (score, r)
    if verbose:
        print(f"wave  {wave.hex(' ')}\nblock {block.hex(' ')}\nptr ${ptr:04X}, best {best[0]}/16 at rotation {best[1]}")
    return best[0], best[1], ptr


def main(argv: list[str]) -> int:
    os.makedirs(OUT, exist_ok=True)
    if argv:
        d, p = int(argv[0]), int(argv[1])
        w = int(argv[2]) if len(argv) > 2 else 0
        attempt(d, p, w, verbose=True)
        return 0
    hits = []
    lines = []
    for delay in range(64):
        for pad in range(4):
            score, rot, ptr = attempt(delay, pad)
            lines.append(f"delay {delay:2d} pad {pad}: {score:2d}/16 rotation {rot:2d} ptr ${ptr:04X}")
            if score == 16:
                hits.append((delay, pad, rot))
    lines.append("")
    lines.append(f"settings landing all 16 bytes: {len(hits)} of 256: {hits}")
    text = "\n".join(lines)
    with open(os.path.join(OUT, "calibrate.txt"), "w") as f:
        f.write(text + "\n")
    print("\n".join(l for l in lines if "16/16" in l or l.startswith("settings")))
    best = sorted(((int(l.split(':')[1].split('/')[0]), l) for l in lines if ": " in l and "/16" in l), reverse=True)[:5]
    print("top scores:")
    for _, l in best:
        print(" ", l)
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
