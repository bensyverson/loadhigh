"""Prints std.sound's PERIODS table: the pulse period for each semitone from C2 to C8.

period = round(2048 - 131072 / f), f = 440 * 2 ** ((n - 33) / 12), n = 0 at C2.
Run: python3 -B -I scripts/sound_periods.py
"""

ROW = 12


def period(n: int) -> int:
    f = 440.0 * 2.0 ** ((n - 33) / 12.0)
    return round(2048 - 131072 / f)


def main() -> None:
    values = [period(n) for n in range(73)]
    for start in range(0, len(values), ROW):
        print(", ".join(str(v) for v in values[start : start + ROW]) + ",")
    gaps = [b - a for a, b in zip(values, values[1:])]
    print("largest gap", max(gaps), "smallest gap", min(gaps))


if __name__ == "__main__":
    main()
