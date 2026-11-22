"""Writes the S17 ROM's packed sample files into spikes/s17/include/.

Run: python3 -B -I spikes/s17/make_data.py
"""

import math
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
SCRIPTS = os.path.join(HERE, "..", "..", "scripts")
sys.path.insert(0, SCRIPTS)
import fm_instruments as fm  # noqa: E402

RATE = 8192
TONE_HZ = 1024
TONE_SECONDS = 0.5


def write_tone(path: str) -> None:
    total = round(TONE_SECONDS * RATE)
    signal = [round(127 * math.sin(2 * math.pi * TONE_HZ * i / RATE)) for i in range(total)]
    loop = fm.Looped(signal, start=0, length=total, freq=TONE_HZ, root_freq=TONE_HZ)
    data = fm.pack_file(loop, RATE)
    with open(path, "wb") as f:
        f.write(data)
    print(f"tone: {TONE_HZ} Hz, {total} samples, {len(data)} B -> {path}")


def main() -> int:
    out = os.path.join(HERE, "include")
    os.makedirs(out, exist_ok=True)
    write_tone(os.path.join(out, "tone.bin"))
    fm.main(["--pack", os.path.join(out, "chord.bin"), "--rate", str(RATE),
             "--stretch", "0.4", "--slice", "8192"])
    for name in ("tone.bin", "chord.bin"):
        print(f"{name}: {os.path.getsize(os.path.join(out, name))} B")
    return 0


if __name__ == "__main__":
    sys.exit(main())
