"""S23: the integer model of the record builder must give the PC reference's records, byte for byte.

Run: python3 -B -I spikes/s22/records_check.py

Checks (1) the pad and pluck16 chords against make_data's cases0-2.bin (the shipped records), (2) every note C1..C8 x
every detune -12..+12 x ratios 1:1, 2:1, 3:2, 7:2, 1:2, 5:3 for one and two voices against the float reference, errors included,
(3) the grid rule: hold and total are multiples of 16, and (4) that the table in include/notes.bin is the one records.py makes.
Exit 0 when all agree.
"""
import os
import random
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
sys.path.insert(0, os.path.join(HERE, "..", "..", "scripts"))
import fm_instruments as fm  # noqa: E402
import make_data  # noqa: E402
import records  # noqa: E402


def outcome(fn):
    try:
        return fn()
    except records.BuildError as e:
        return e.code


def main() -> int:
    table = records.note_table()
    bad = 0
    path = os.path.join(HERE, "include", "notes.bin")
    if not os.path.exists(path) or open(path, "rb").read() != table:
        print("include/notes.bin is not records.note_table(): run records.py")
        bad += 1
    pad = fm.stretched(fm.PRESETS["pad"], make_data.STRETCH)
    for name, inst, files in (("pad", pad, "include"), ("pluck16", make_data.PLUCK16, "../../local/s22/pluck16/include")):
        want = [open(os.path.join(HERE, files, f"cases{i}.bin"), "rb").read() for i in range(3)]
        got = records.model_records(inst, 60, (0, 4, 7), table)
        print(f"{name}: model == cases0-2.bin: {got == want}")
        bad += got != want
    rng = random.Random(23)
    checked = errors = 0
    for ratio in ((1, 1), (2, 1), (3, 2), (7, 2), (1, 2), (5, 3)):
        for detune in records.CENTS:
            for two in (False, True):
                voices = [fm.Voice(ratio, 100, fm.Env(40, 800, 100, 600), fm.Env(1, 300, 50, 200), detune)]
                if two:
                    voices.append(fm.Voice((2, 1), 60, fm.Env(rng.randrange(1, 3000), rng.randrange(1, 3000), 90, rng.randrange(1, 5000)),
                                           fm.Env(1, 100, 20, 100), -detune))
                inst = fm.Instrument("t", tuple(voices), 600)
                for n in range(records.NOTE_LO, records.NOTE_HI + 1):
                    ref = outcome(lambda: records.reference_records(inst, n, (0,)))
                    mod = outcome(lambda: records.model_records(inst, n, (0,), table))
                    checked += 1
                    errors += isinstance(ref, int)
                    if ref != mod:
                        bad += 1
                        if bad < 10:
                            print("DIFF", ratio, detune, two, n, ref, mod)
    print(f"{checked} cases against the float reference ({errors} refusals), differences: {bad}")
    for slice_len in records.SLICES[:-1]:           # the audition's short slices, on the grid every note repeats at
        for inst in (pad, make_data.PLUCK16, fm.PRESETS["bell"]):
            for n in range(records.NOTE_LO, records.NOTE_HI + 1):
                ref = outcome(lambda: records.reference_records(inst, n, (0,), slice_len))
                mod = outcome(lambda: records.model_records(inst, n, (0,), table, slice_len))
                bad += ref != mod
                if ref != mod and bad < 10:
                    print("DIFF slice", slice_len, inst.name, n, ref, mod)
    print(f"short slices checked, differences so far: {bad}")
    for inst in (pad, make_data.PLUCK16, fm.PRESETS["lead"], fm.PRESETS["bell"]):
        hold, total = records.lengths(inst)
        assert hold % 16 == 0 and total % 16 == 0 and hold < total, (inst.name, hold, total)
    print("exit", 1 if bad else 0)
    return 1 if bad else 0


if __name__ == "__main__":
    sys.exit(main())
