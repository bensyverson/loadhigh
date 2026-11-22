"""S21: finds each pitch's landing delay and pad for the halt-paced stream, in SameBoy.

Run: python3 -B -I spikes/s21/calibrate.py [PITCH ...]     # default: all of them

The halt-paced stream lands its writes at one phase of a byte (S17e), and the phase
depends on the code between the trigger and the timer's start, so it is found by search.
One bake (RunMode 7, checkpoint `baked`) gives the SRAM image; each trial restores it,
patches the pitch, delay and pad, runs a few blocks held in the loop, stops at the
pitch's first slice, and compares wave RAM with the stream's last 16 bytes (the best
rotation: the stream is that many bytes late, which is no audible fault). 16 of 16 is a
landing. Writes include/landing.inc with the first landing per pitch and rebuilds.
"""
import os
import subprocess
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.abspath(os.path.join(HERE, "..", ".."))
sys.path.insert(0, HERE)
import make_data  # noqa: E402

GB = os.environ.get("LDH_GBCLI", os.path.join(ROOT, "..", "gbcli", "target-p9", "debug", "gbcli"))
ROM = os.path.join(HERE, "build", "s21.gb")
OUT = os.path.join(ROOT, "local", "s21")
TAG = f"s21cal-{os.getpid()}"
BAKE = f"{TAG}-bake"


def sh(args, check=True):
    return subprocess.run(args, cwd=ROOT, capture_output=True, text=True, check=check).stdout


def view(session, addr, n):
    for line in sh([GB, "view", "memory", addr, str(n), "--session", session, "--allow-uninit"]).splitlines():
        parts = line.split()
        if parts and parts[0].startswith("$") and len(parts) > 1 and parts[0] != "memory":
            return bytes.fromhex("".join(parts[1:1 + n]))
    raise RuntimeError(f"no bytes at {addr}")


def read(session, expr):
    for line in sh([GB, "read", expr, "--session", session, "--allow-uninit"]).splitlines():
        if line.startswith("read"):
            return int(line.split("value=")[1].split()[0])
    raise RuntimeError(expr)


def bake_image():
    """Bakes once into a session and returns the SRAM image."""
    os.makedirs(OUT, exist_ok=True)
    sh([GB, "run", ROM, "--session", BAKE, "--from", "boot", "--patch", "RunMode=$07", "--patch", "RunShare=$02",
        "--until", "[wBakeDone]", "--frames", "40000", "--checkpoint", "baked"])
    sav = os.path.join(OUT, "baked.sav")
    sh([GB, "sav", sav, "--session", BAKE])
    return open(sav, "rb").read()


def attempt(image, pitch, delay, pad, frames=12):
    sh([GB, "run", "--session", BAKE, "--at", "baked", "--patch", "RunPat=$00", "--patch", f"RunPitch=${pitch:02X}",
        "--patch", "RunSlices=$FF", "--patch", f"P{pitch}Delay=${delay:02X}", "--patch", f"P{pitch}Pad=${pad:02X}",
        "--frames", str(frames)])
    sh([GB, "run", "--session", BAKE, "--to", f"S{pitch}_0", "--frames", "6"], check=False)
    hl = int(sh([GB, "read", "hl", "--session", BAKE]).split("value=")[1].split()[0])  # before the write: it uses HL
    bank = read(BAKE, "[wBank]")
    sh([GB, "write", "$FF1A=$00", "--session", BAKE])
    wave = view(BAKE, "$FF30", 16)
    lin = bank * 0x2000 + (hl - 0xA000)
    block = image[lin - 16:lin]
    best = (0, 0)
    for r in range(16):
        score = sum(1 for j in range(16) if wave[(r + j) % 16] == block[j])
        if score > best[0]:
            best = (score, r)
    return best


def main(argv):
    semis, _, ns = make_data.stream_pitches()
    todo = [int(a) for a in argv] or list(range(len(semis)))
    image = bake_image()
    found = {}
    for i in todo:
        byte_t = 4 * ns[i]
        hits = []
        for delay in range(0, byte_t // 8 + 5):
            for pad in range(4):
                if attempt(image, i, delay, pad)[0] == 16:
                    hits.append((delay, pad))
        print(f"pitch {i} ({semis[i]:+d} semitones, n {ns[i]}): {len(hits)} landings: {hits[:5]}", flush=True)
        if hits:
            found[i] = hits[0]
    path = os.path.join(HERE, "include", "landing.inc")
    cur = {}
    for line in open(path):
        if line.startswith("DEF P") and "_DELAY" in line:
            cur.setdefault(int(line.split("_")[0][5:]), [13, 0])[0] = int(line.split()[-1])
        if line.startswith("DEF P") and "_PAD" in line:
            cur.setdefault(int(line.split("_")[0][5:]), [13, 0])[1] = int(line.split()[-1])
    for i, (d, p) in found.items():
        cur[i] = [d, p]
    with open(path, "w") as f:
        f.write("; the calibrated landing per pitch (calibrate.py rewrites this)\n")
        for i in sorted(cur):
            f.write(f"DEF P{i}_DELAY EQU {cur[i][0]}\nDEF P{i}_PAD EQU {cur[i][1]}\n")
    subprocess.run([GB, "build", HERE], cwd=ROOT, capture_output=True, check=True)
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
