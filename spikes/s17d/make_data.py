"""Writes S17d's one packed sample: the same 1,024 Hz tone S17 and S17c play.

Run: python3 -B -I spikes/s17d/make_data.py

The probe's recordings are compared with the plain tone's floor, so the tone is
byte for byte the one S17c's static case plays; this script asserts it.
"""

import math
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(HERE, "..", "..", "scripts"))
import fm_instruments as fm  # noqa: E402

TONE_HZ = 1024
RATE = 8192
SECONDS = 0.5


def tone() -> bytes:
    total = round(SECONDS * RATE)
    signal = [round(127 * math.sin(2 * math.pi * TONE_HZ * i / RATE)) for i in range(total)]
    return fm.pack_file(fm.Looped(signal, start=0, length=total, freq=TONE_HZ, root_freq=TONE_HZ), RATE)


def main() -> int:
    out = os.path.join(HERE, "include")
    os.makedirs(out, exist_ok=True)
    data = tone()
    with open(os.path.join(out, "tone8k.bin"), "wb") as f:
        f.write(data)
    theirs = os.path.join(HERE, "..", "s17c", "include", "tone8k.bin")
    if os.path.exists(theirs):
        same = open(theirs, "rb").read() == data
        print(f"tone8k.bin == s17c/include/tone8k.bin: {same}")
        assert same
    table = " ".join(f"{b:02X}" for b in data[16:32])
    print(f"tone8k.bin: {len(data)} B; the wave table is {table}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
