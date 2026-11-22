"""S17f: writes the DMG's ROMs (patched copies of build/s17f.gb) to local/s17f/dmg/.

Run: python3 -B -I spikes/s17f/dmg_roms.py

  s17f-auto.gb         the calibration take: sine stream, 12 (delay, pad) settings, 2 s each
                       with a 100 ms silence between; record about 30 s
  s17f-work.gb         the work take: sine stream at that setting, 12 work levels (0 to 54 units of
                       16 T a slice), 2 s each with a 100 ms silence; record about 30 s
  s17f-sine.gb         the sine stream at SameBoy's setting (delay 13, pad 0), no work
  s17f-sine-work50.gb  the same with 50 units (800 T) of busy work in every slice
  s17f-sine-work52.gb  52 units (832 T): clean in SameBoy since the cheaper wrap
  s17f-sine-work54.gb  54 units (864 T): the first marginal level in SameBoy (-46.6 dB)
  s17f-pad.gb          the chord pad streamed at that setting
"""
import os
import subprocess

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.abspath(os.path.join(HERE, "..", ".."))
GB = os.environ.get("LDH_GBCLI", os.path.join(ROOT, "..", "gbcli", "target-p9", "debug", "gbcli"))
OUT = os.path.join(ROOT, "local", "s17f", "dmg")
NAMES = ("RunDelay", "RunPad", "RunWork", "RunSample", "RunAuto")
CASES = {
    "auto": {"RunDelay": 13, "RunPad": 0, "RunSample": 1, "RunAuto": 1},
    "sine": {"RunDelay": 13, "RunPad": 0, "RunSample": 1},
    "sine-work50": {"RunDelay": 13, "RunPad": 0, "RunWork": 50, "RunSample": 1},
    "sine-work52": {"RunDelay": 13, "RunPad": 0, "RunWork": 52, "RunSample": 1},
    "sine-work54": {"RunDelay": 13, "RunPad": 0, "RunWork": 54, "RunSample": 1},
    "pad": {"RunDelay": 13, "RunPad": 0},
}


def main() -> int:
    subprocess.run([GB, "build", HERE], cwd=ROOT, capture_output=True, check=True)
    os.makedirs(OUT, exist_ok=True)
    rom = open(os.path.join(HERE, "build", "s17f.gb"), "rb").read()
    syms = {}
    for line in open(os.path.join(HERE, "build", "s17f.sym")):
        parts = line.split()
        if len(parts) == 2 and parts[1] in NAMES:
            syms[parts[1]] = int(parts[0].split(":")[1], 16)
    for label, patch in CASES.items():
        data = bytearray(rom)
        for name in NAMES:
            data[syms[name]] = patch.get(name, 0)
        path = os.path.join(OUT, f"s17f-{label}.gb")
        open(path, "wb").write(data)
        print(path)
    return 0


raise SystemExit(main())
