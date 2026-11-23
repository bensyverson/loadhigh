"""S22: the bake's time across the levers, one run each (SameBoy).

Run: python3 -B -I spikes/s22/matrix.py

Runs bake.py for every (budget, peak, ctrl) cell below and prints a table: the frame the bake
finished at (60 frames a second), the lag frames and
how many levels differ from the model. The lag is the bake's own (bake.py skips the boot's first 30 frames): 0 is the
criterion, so a cell with lag is a budget too high (budget 0 is flat out, the modal bake: lag by design).
"""
import os
import re
import subprocess
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.abspath(os.path.join(HERE, "..", ".."))
CELLS = [(200, 1, 1), (200, 1, 2), (200, 1, 4), (200, 1, 8), (200, 1, 16),
         (200, 0, 1), (200, 0, 8), (230, 1, 1), (215, 1, 8), (0, 1, 1), (0, 1, 16), (0, 0, 1), (0, 1, 16, 1), (0, 0, 16, 1),
         (0, 1, 16, 1, 1), (0, 1, 16, 1, 2), (0, 0, 16, 1, 1), (0, 0, 16, 1, 2),
         (0, 0, 16, 1, 3, 0), (0, 0, 16, 1, 1, 0),
         (0, 0, 16, 1, 3, 1, 16)]

# The pluck16 chord (make_project.py pluck16): one voice a note, a total that is not a whole number of SRAM blocks.
PLUCK = "local/s22/pluck16"
PLUCK_CELLS = [(0, 1, 1, 0, 3, 0), (0, 0, 16, 1, 3, 0), (0, 0, 16, 1, 3, 0, 16)]


def run_cells(cells: list[tuple], project: str | None) -> None:
    env = dict(os.environ)
    if project:
        env["S22_PROJECT"] = project
    print(f"-- {project or 'the pad chord'}: budget peak ctrl | frames seconds | lag | levels off model")
    for cell in cells:
        budget, peak, ctrl = cell[:3]
        kernel = cell[3] if len(cell) > 3 else 0
        notes = cell[4] if len(cell) > 4 else 3
        voice2 = cell[5] if len(cell) > 5 else 1
        stride = cell[6] if len(cell) > 6 else 1
        out = subprocess.run([sys.executable, "-B", "-I", os.path.join(HERE, "bake.py"), str(budget), str(peak), str(ctrl), str(kernel),
                              str(notes), str(voice2), str(stride)], capture_output=True, text=True, env=env).stdout
        frames = re.search(r"frame (\d+);", out)
        lag = re.search(r"lag=(\d+)", out)
        diff = re.search(r"levels differing (\d+) of (\d+)", out)
        exact = "bytes differing from chord.bin: 0 " in out
        golden = "the Ctrl 16 golden: 0 " in out
        f = int(frames.group(1)) if frames else 0
        tag = ""
        if kernel and golden:
            tag = f" [block kernel, {notes} notes{'' if voice2 else ', one voice'}{f', stride {stride}' if stride > 1 else ''}: matches the Ctrl 16 golden]"
        print(f"{budget:6} {'preset' if peak else 'measured':8} {ctrl:2} | {f:6} {f / 60:7.1f} | {lag.group(1) if lag else '?':>3} | "
              f"{'0 (byte-identical)' if exact else (diff.group(1) if diff else '?')}{tag}")


def main() -> int:
    run_cells(CELLS, None)
    if os.path.isdir(os.path.join(ROOT, PLUCK)):
        run_cells(PLUCK_CELLS, PLUCK)
    return 0


if __name__ == "__main__":
    sys.exit(main())
