"""S17f's second sample: a sine whose ideal buzz at the block rate is near zero.

Run: python3 -B -I spikes/s17f/make_data.py

The pad's own content reads -25 dB at the block rate even as an ideal gap-free
waveform, so it cannot show a gate. A 1,003.9 Hz sine (500 cycles in 4,096 samples
at 8,224 Hz, the rate of x = 1793) loops without a seam and has no block-rate
content, so a gate or a missed write shows against a floor near -60 dB or below.
"""
import math
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(HERE, "..", "..", "scripts"))
import fm_instruments as fm  # noqa: E402

RATE = 8224
TOTAL = 4096
CYCLES = 500


def main() -> int:
    signal = [round(127 * math.sin(2 * math.pi * CYCLES * i / TOTAL)) for i in range(TOTAL)]
    hz = CYCLES * RATE / TOTAL
    data = fm.pack_file(fm.Looped(signal, start=0, length=TOTAL, freq=hz, root_freq=hz), RATE)
    with open(os.path.join(HERE, "include", "sine.bin"), "wb") as f:
        f.write(data)
    print(f"sine.bin: {len(data)} B, {hz:.1f} Hz at {RATE} Hz, {TOTAL} samples a loop")
    return 0


if __name__ == "__main__":
    sys.exit(main())
