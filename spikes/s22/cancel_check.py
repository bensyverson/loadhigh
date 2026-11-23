"""S23's bake modal: the B button cancels a bake at the next block and leaves the arena as it was.

Run: python3 -B -I spikes/s22/cancel_check.py

Bakes the chord flat out (the modal bake, RunShare 0) twice from boot. With no key it must publish (wBakeDone 1, one
directory entry). With B pressed at frame 100 it must stop with wCancelled 1 and wBakeDone 0, leave the directory at
count 0 with the next-free pointer where an empty arena has it, and stay idle (wStatus $52) without publishing later.
Exit 0 when both runs behave.
"""
import os
import re
import struct
import subprocess
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.abspath(os.path.join(HERE, "..", ".."))
GB = os.environ.get("LDH_GBCLI", os.path.join(ROOT, "..", "gbcli", "target-p9", "debug", "gbcli"))
ROM = os.path.join(HERE, "build", "s22.gb")
SAV = os.path.join(ROOT, "local", "s22", "cancel.sav")
DIR_LINEAR = 0x7E00
ARENA_START = 0x2000
BAKE_FRAMES = 700


def run(session: str, *args: str) -> str:
    return subprocess.run([GB, *args, "--session", session], cwd=ROOT, capture_output=True, text=True).stdout


def value(session: str, expr: str) -> int:
    return int(re.search(r"value=(\d+)", run(session, "read", expr)).group(1))


def bake(name: str, keys: str | None, until: str) -> dict:
    session = f"s22cancel-{name}-{os.getpid()}"
    args = ["run", ROM, "--from", "boot", "--patch", "RunMode=$01", "--patch", "RunShare=$00", "--patch", "RunPeak=$01",
            "--until", until, "--frames", str(BAKE_FRAMES), "--wall-guard", "900"]
    if keys:
        args += ["--keys", keys]
    out = run(session, *args)
    later = run(session, "run", "--frames", "60")             # idle: nothing may publish after the stop
    os.makedirs(os.path.dirname(SAV), exist_ok=True)
    run(session, "sav", SAV)
    sav = open(SAV, "rb").read()
    count, next_free = sav[DIR_LINEAR + 5], struct.unpack_from("<H", sav, DIR_LINEAR + 6)[0]
    result = {"stopped": bool(re.search(r"^stop predicate", out, re.M)), "done": value(session, "[wBakeDone]"),
              "cancelled": value(session, "[wCancelled]"), "status": value(session, "[wStatus]"), "count": count,
              "next": next_free}
    subprocess.run([GB, "sessions", "rm", session], cwd=ROOT, capture_output=True)
    return result


def main() -> int:
    subprocess.run([GB, "build", HERE], cwd=ROOT, capture_output=True, check=True)
    control = bake("ctl", None, "[wBakeDone]")
    cancelled = bake("b", "B@100 -B@110", "[wCancelled]")
    print("no key:    ", control)
    print("B at 100:  ", cancelled)
    ok = (control["stopped"] and control["done"] == 1 and control["cancelled"] == 0 and control["count"] == 1
          and cancelled["stopped"] and cancelled["done"] == 0 and cancelled["cancelled"] == 1 and cancelled["count"] == 0
          and cancelled["next"] == ARENA_START and cancelled["status"] == 0x52)
    print("ok" if ok else "FAILED")
    return 0 if ok else 1


if __name__ == "__main__":
    sys.exit(main())
