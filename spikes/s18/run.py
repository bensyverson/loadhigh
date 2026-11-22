"""S18: runs the ROM's renders against the PC model and measures the cycles.

Run: python3 -B -I spikes/s18/run.py [--out DIR]

For each case it runs the ROM with Ctrl = 1 (an envelope step every sample,
which is the model's own arithmetic), reads the packed buffer back and
compares it byte for byte with `fm_instruments.quantize(render(...))`, then
measures the cycles a sample with `gbcli measure` at Ctrl 1, 8 and 16 and
prints what that means for a chord bake on a DMG.
"""

import os
import subprocess
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.abspath(os.path.join(HERE, "..", ".."))
sys.path.insert(0, os.path.join(ROOT, "scripts"))
import fm_instruments as fm  # noqa: E402

GB = os.environ.get("LDH_GBCLI", os.path.join(ROOT, "..", "gbcli", "target", "debug", "gbcli"))
ROM = os.path.join(HERE, "build", "s18.gb")
OUT = os.path.join(ROOT, "local", "s18")
TAG = f"s18run-{os.getpid()}"

def sh(args: list[str]) -> str:
    return subprocess.run(args, cwd=ROOT, capture_output=True, text=True, check=True).stdout


def run_case(case: int, ctrl: int, frames: int = 6000) -> str:
    session = f"{TAG}-c{case}-{ctrl}"
    sh([GB, "run", ROM, "--session", session, "--from", "boot",
        "--patch", f"RunCase=${case:02X}", "--patch", f"RunCtrl=${ctrl:02X}",
        "--frames", str(frames)])
    return session


def case_list():
    import importlib.util

    spec = importlib.util.spec_from_file_location("s18_make_data", os.path.join(HERE, "make_data.py"))
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module.CASES


def main() -> int:
    os.makedirs(OUT, exist_ok=True)
    sh([GB, "build", HERE])
    lines = []
    for i, (name, inst, freq, hold) in enumerate(case_list()):
        session = run_case(i, 1)
        want = open(os.path.join(HERE, "include", f"expect{i}.bin"), "rb").read()
        got_path = os.path.join(OUT, f"case{i}.bin")
        sh([GB, "view", "memory", "wBuf", str(len(want)), "--session", session, "--out", got_path])
        got = open(got_path, "rb").read()
        diff = [k for k, (a, b) in enumerate(zip(got, want)) if a != b]
        if diff:
            k = diff[0]
            line = (f"{name}: {len(diff)} of {len(want)} bytes differ, the first at {k}: "
                    f"${got[k]:02X} for ${want[k]:02X}")
        else:
            line = f"{name}: byte-identical to quantize(render(...)), {len(want)} B"
        print(line)
        lines.append(line)
    print("\ncycles a sample, gbcli measure over BlockTop..BlockTop, 32 iterations")
    table = {}
    for i, (name, inst, freq, hold) in enumerate(case_list()):
        for ctrl in (1, 8, 16):
            session = run_case(i, ctrl, frames=2)
            out = sh([GB, "measure", "BlockTop..BlockTop", "--session", session, "--iterations", "32"])
            row = [ln for ln in out.splitlines() if ln.startswith("t ")][0]
            mean = float(row.split("mean=")[1])
            table[(i, ctrl)] = mean
            line = f"{name:<8} ctrl {ctrl:>2}: {row.strip()}  ({mean / 4:.0f} M-cycles)"
            print(line)
            lines.append(line)
    # What the figures mean for the bake: the model's own sample counts.
    pad = fm.stretched(fm.PRESETS["pad"], 0.4)
    for ctrl in (8, 16):
        loop = fm.looped_chord(pad, tuple(fm.NOTES["C4"] * 2 ** (n / 12) for n in (0, 4, 7)), 8000)
        samples = len(loop.samples)
        # the table is T-cycles, four to an M-cycle
        per_note = table[(0, ctrl)] * samples / 4
        three = 3 * per_note / fm.M_CYCLES_PER_SECOND
        line = (f"a looped 3-note chord at stretch 0.4, ctrl {ctrl}: {samples} samples a note, "
                f"{3 * per_note / 1e6:.1f} M-cycles, {three:.0f} s of CPU ({three / 60:.1f} min)")
        print(line)
        lines.append(line)
    lead = fm.PRESETS["lead"]
    samples = len(fm.render(lead, fm.NOTES["C4"], round(fm.HOLD_SECONDS["lead"] * 8000)))
    for ctrl in (8, 16):
        seconds = table[(2, ctrl)] * samples / 4 / fm.M_CYCLES_PER_SECOND
        line = f"a lead short note at C4, ctrl {ctrl}: {samples} samples, {seconds:.1f} s of CPU"
        print(line)
        lines.append(line)
    with open(os.path.join(OUT, "report.txt"), "w") as f:
        f.write("\n".join(lines) + "\n")
    print(f"\nwrote {os.path.join(OUT, 'report.txt')}")
    return 0


def case_list():
    """make_data.py's cases, in its order, without running its main()."""
    import importlib.util

    spec = importlib.util.spec_from_file_location("s18_make_data", os.path.join(HERE, "make_data.py"))
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module.CASES


if __name__ == "__main__":
    sys.exit(main())
