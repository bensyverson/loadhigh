"""Writes the block kernel's row tables: every product the voice render needs, by phase byte.

Run: python3 -B -I spikes/s22/make_rows.py

Within a 16-sample block an envelope is constant, so a voice's amplitude and index are constants and
each of its two multiplies is a lookup into a row of a table keyed by the multiplier:

  include/rows-amp.bin  256 rows (amp 0..255) of 256 bytes: (sine[p] * amp) >> 8, the carrier's value, plus 128
                        (so a note's two voices sum in a byte).
                        64 rows to a 16 KB bank, so amp a is bank 2 + a // 64, page 64 + a % 64.
  include/rows-mod.bin  256 rows (idx 0..255) of 512 bytes: sine[p] * 2 idx mod 2^16 (the modulator's
                        product, added to the carrier's phase), the low bytes then the high bytes.
                        32 rows to a bank, so idx i is bank 6 + i // 32, low page 64 + 2 (i % 32).

Both are exactly what the ROM's quarter-square product returns, so the block kernel is byte-identical
to the per-sample one. They are derived from include/sine.bin, so they are not committed.
"""
import os

HERE = os.path.dirname(os.path.abspath(__file__))
INC = os.path.join(HERE, "include")


def sine() -> list[int]:
    return [b - 256 if b > 127 else b for b in open(os.path.join(INC, "sine.bin"), "rb").read()]


def amp_rows(s: list[int]) -> bytes:
    return bytes((((s[p] * amp) >> 8) + 128) & 0xFF for amp in range(256) for p in range(256))


def mod_rows(s: list[int]) -> bytes:
    out = bytearray()
    for idx in range(256):
        prod = [(s[p] * 2 * idx) & 0xFFFF for p in range(256)]
        out += bytes(v & 0xFF for v in prod) + bytes(v >> 8 for v in prod)
    return bytes(out)


def main(argv: list[str]) -> int:
    inc = argv[0] if argv else INC
    s = sine()
    assert len(s) == 256
    open(os.path.join(inc, "rows-amp.bin"), "wb").write(amp_rows(s))
    open(os.path.join(inc, "rows-mod.bin"), "wb").write(mod_rows(s))
    return 0


if __name__ == "__main__":
    import sys
    raise SystemExit(main(sys.argv[1:]))
