"""S22: the scaling table must be monotonic and clamp at both ends, over every sum the notes can make.

Run: python3 -B -I spikes/s22/table_check.py [STRIDE]

Bakes with the block kernel and a measured peak, then reads `ScaleTable` (2 * wRange + 1 entries) and checks that
every entry is the model's `clamp((floor(127 s / peak) + 136) >> 4, 0, 15)`, levels never decrease with the sum, that the lowest sum reads level 0 and the highest level 15. With a peak that is
only an estimate the table runs past +-peak, where `ScaleQuant` once wrapped a large negative value to level 15.
Exit 0 when the table is sound.
"""
import math
import os
import re
import subprocess
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.abspath(os.path.join(HERE, "..", ".."))
GB = os.environ.get("LDH_GBCLI", os.path.join(ROOT, "..", "gbcli", "target-p9", "debug", "gbcli"))
ROM = os.path.join(HERE, "build", "s22.gb")
SESSION = f"s22table-{os.getpid()}"


def run(*args: str) -> str:
    return subprocess.run([GB, *args], cwd=ROOT, capture_output=True, text=True).stdout


def main(argv: list[str]) -> int:
    stride = int(argv[0]) if argv else 1
    subprocess.run([GB, "build", HERE], cwd=ROOT, capture_output=True, check=True)
    boot = subprocess.run([GB, "run", ROM, "--session", SESSION, "--from", "boot", "--patch", "RunMode=$01",
                           "--patch", "RunShare=$00", "--patch", "RunPeak=$00", "--patch", "RunCtrl=$10",
                           "--patch", "RunKernel=$01", "--patch", f"RunStride=${stride:02X}", "--frames", "30"],
                          cwd=ROOT, capture_output=True, text=True)
    if boot.returncode:
        print("the patched boot failed:", boot.stderr.strip().splitlines()[:1])
        return 3
    run("run", "--session", SESSION, "--until", "[wBakeDone]", "--frames", "60000", "--wall-guard", "900")
    got = re.search(r"value=(\d+)", run("read", "u16[wRange]", "--session", SESSION))
    rng = int(got.group(1))
    exprs = [f"[ScaleTable+{i}]" for i in range(2 * rng + 1)]
    out = run("read", *exprs, "--session", SESSION)
    table = [int(v) for v in re.findall(r"value=(\d+)", out)]
    assert len(table) == 2 * rng + 1, (len(table), 2 * rng + 1)
    peak = int(re.search(r"value=(\d+)", run("read", "u16[wPeak]", "--session", SESSION)).group(1))
    model = [min(15, max(0, (math.floor(127 * (i - rng) / peak) + 136) >> 4)) for i in range(2 * rng + 1)]
    wrong = [i for i in range(len(table)) if table[i] != model[i]]
    print(f"{len(wrong)} entries differ from the model's level of each sum (peak {peak})")
    for i in wrong[:6]:
        print(f"  sum {i - rng}: ROM {table[i]}, model {model[i]}")
    bad = [i for i in range(1, len(table)) if table[i] < table[i - 1]]
    print(f"range +-{rng}, first {table[0]}, last {table[-1]}, {len(bad)} places where the level falls")
    ok = table[0] == 0 and table[-1] == 15 and not bad and not wrong
    print("table sound" if ok else "TABLE BROKEN")
    return 0 if ok else 1


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
