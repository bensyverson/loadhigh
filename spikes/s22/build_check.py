"""S23: the ROM's record builder must give the integer model's records (records.py), byte for byte.

Run: python3 -B -I spikes/s22/build_check.py [RANDOM_CASES]

Builds the ROM, boots it in RunMode 8 (wait for wBGo), and for each case writes wBPatch, wBTonic, wBNotes and wBOffs,
sets wBGo, runs until wBDone, then compares wBErr and wBRecs with `records.model_records` (an error code with the
model's `BuildError`). The cases: the pad and pluck16 chords against make_data's cases0-2.bin, then RANDOM_CASES (default
60) random instruments, tonics and offsets, including ones the builder must refuse.
Exit 0 when every case agrees.
"""
import os
import random
import re
import subprocess
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.abspath(os.path.join(HERE, "..", ".."))
sys.path.insert(0, HERE)
sys.path.insert(0, os.path.join(ROOT, "scripts"))
import fm_instruments as fm  # noqa: E402
import make_data  # noqa: E402
import records  # noqa: E402

GB = os.environ.get("LDH_GBCLI", os.path.join(ROOT, "..", "gbcli", "target-p9", "debug", "gbcli"))
ROM = os.path.join(HERE, "build", "s22.gb")
SESSION = f"s22build-{os.getpid()}"


def gb(*args: str) -> subprocess.CompletedProcess:
    return subprocess.run([GB, *args, "--session", SESSION], cwd=ROOT, capture_output=True, text=True)


def csv(data: bytes) -> str:
    return ",".join(str(b) for b in data)


def device(inst: fm.Instrument, tonic: int, offsets: tuple[int, ...], slice_len: int = records.SLICE, preview: bool = False) -> list[bytes] | int:
    """The ROM's answer: the records, or its error code."""
    offs = bytes(o & 0xFF for o in offsets).ljust(3, b"\0")
    gb("write", f"wBPatch={csv(records.patch_bytes(inst))}", f"wBTonic={tonic - records.NOTE_LO}", f"wBNotes={len(offsets)}",
       f"wBOffs={csv(offs)}", f"wBSlice={slice_len & 255},{slice_len >> 8}", f"wBPreview={int(preview)}", "wBDone=0", "wBGo=1")
    run = gb("run", "--until", "[wBDone]", "--frames", "60")
    if not re.search(r"^stop predicate", run.stdout, re.M):
        raise RuntimeError("the builder did not finish: " + run.stdout.strip().splitlines()[0])
    err = int(re.search(r"value=(\d+)", gb("read", "[wBErr]").stdout).group(1))
    if err:
        return err
    rows = gb("view", "memory", "wBRecs", str(records.RECORD_LEN * len(offsets))).stdout
    data = bytes(int(h, 16) for line in rows.splitlines() if line.startswith("  $") for h in line.split()[1:])
    rows = gb("view", "memory", "wContour", str(records.CONTOUR_STEPS)).stdout
    contour = bytes(int(h, 16) for line in rows.splitlines() if line.startswith("  $") for h in line.split()[1:])
    if contour != records.contour(inst.voices[0].amp):
        return "contour"
    data = data[:records.RECORD_LEN * len(offsets)]
    return [data[i:i + records.RECORD_LEN] for i in range(0, len(data), records.RECORD_LEN)]


def model(inst, tonic, offsets, table, slice_len=records.SLICE):
    try:
        return records.model_records(inst, tonic, offsets, table, slice_len)
    except records.BuildError as e:
        return e.code


def random_case(rng: random.Random):
    ratios = ((1, 1), (2, 1), (3, 2), (7, 2), (1, 2), (5, 3), (4, 1))
    voices = []
    for _ in range(rng.choice((1, 2))):
        env = lambda: fm.Env(rng.randrange(1, 4000), rng.randrange(1, 4000), rng.randrange(256), rng.randrange(1, 9000))
        voices.append(fm.Voice(rng.choice(ratios), rng.randrange(256), env(), env(), rng.choice((0, 0, rng.randrange(-12, 13)))))
    inst = fm.Instrument("r", tuple(voices), 600)
    tonic = rng.randrange(records.NOTE_LO, records.NOTE_HI - 12)
    offsets = tuple(rng.randrange(-14, 20) for _ in range(rng.randrange(1, 4)))
    return inst, tonic, offsets, rng.choice((records.SLICE, records.SLICE, 256, 1024))


def edge_cases():
    """Hand-made: the lowest and highest notes, a detuned pair at the bottom (the nudge), and each length limit."""
    def inst(ratio=(1, 1), detunes=(0,), amp=fm.Env(40, 800, 100, 600), idx=fm.Env(1, 300, 50, 200)):
        return fm.Instrument("e", tuple(fm.Voice(ratio, 90, amp, idx, d) for d in detunes), 600)

    pad = fm.stretched(fm.PRESETS["pad"], make_data.STRETCH)
    out = [("audition pad C4 triad", pad, 60, (0, 4, 7), 256),
           ("audition pluck16 C2", make_data.PLUCK16, 36, (0,), 256),
           ("audition bell 2 notes", fm.PRESETS["bell"], 60, (0, 7), 256),
           ("C4 triad, 256 slice", inst(ratio=(2, 1), detunes=(-6, 6)), 60, (0, 4, 7), 256),
           ("C1 triad, 256 slice", inst(detunes=(-6, 6)), 24, (0, 7, 12), 256),
           ("C1 detuned pair", inst(detunes=(-6, 6)), 24, (0, 7, 12)),
           ("C1 sharp, flat 12", inst(detunes=(12, -12)), 24, (0,)),
           ("top note", inst(), records.NOTE_HI, (0, -12)),
           ("top note, 2:1", inst(ratio=(2, 1)), records.NOTE_HI - 12, (0, 12)),
           ("note below the table", inst(), 24, (-1,)),
           ("note above the table", inst(), records.NOTE_HI, (1,)),
           ("settle past 16 bits", inst(amp=fm.Env(40000, 30000, 100, 600)), 60, (0,)),
           ("settle 65535 - 8192 + 1", inst(amp=fm.Env(40000, 17344, 100, 600)), 60, (0,)),
           ("release past the total", inst(idx=fm.Env(1, 300, 50, 60000)), 60, (0,)),
           ("longest that fits", inst(amp=fm.Env(30000, 22000, 100, 600)), 60, (0,)),
           ("one-voice 7:2 bell", inst(ratio=(7, 2)), 60, (0, 4, 7))]
    return out


def main(argv: list[str]) -> int:
    n_random = int(argv[0]) if argv else 60
    subprocess.run([GB, "build", HERE], cwd=ROOT, capture_output=True, check=True)
    boot = subprocess.run([GB, "run", ROM, "--session", SESSION, "--from", "boot", "--patch", "RunMode=$08", "--frames", "40"],
                          cwd=ROOT, capture_output=True, text=True)
    if boot.returncode:
        print("boot failed:", boot.stderr.strip().splitlines()[:1])
        return 3
    table = records.note_table()
    pad = fm.stretched(fm.PRESETS["pad"], make_data.STRETCH)
    cases = [(f"{name} chord", inst, 60, (0, 4, 7), records.SLICE) for name, inst in (("pad", pad), ("pluck16", make_data.PLUCK16))]
    cases += edge_cases()
    rng = random.Random(23)
    cases += [(f"random {i}", *random_case(rng)) for i in range(n_random)]
    cases = [(c[0], *c[1:4], c[4] if len(c) > 4 else records.SLICE) for c in cases]
    bad = 0
    for label, inst, tonic, offsets, slice_len in cases:
        preview = label.startswith("audition")      # the timbre preview: settled envelopes in the records, the real ADSR in the contour
        want = model(records.preview_patch(inst) if preview else inst, tonic, offsets, table, slice_len)
        got = device(inst, tonic, offsets, slice_len, preview)
        if want != got:
            bad += 1
            print(f"DIFF {label}: tonic {tonic} offsets {offsets} slice {slice_len}: model {want if isinstance(want, int) else 'records'}, "
                  f"device {got if isinstance(got, (int, str)) else 'records'}")
            if isinstance(want, list) and isinstance(got, list):
                for a, b in zip(want, got):
                    print("  model ", a.hex(), "\n  device", b.hex())
    for name, files in (("pad", "include"), ("pluck16", "../../local/s22/pluck16/include")):
        want = [open(os.path.join(HERE, files, f"cases{i}.bin"), "rb").read() for i in range(3)]
        inst = pad if name == "pad" else make_data.PLUCK16
        print(f"{name}: device == shipped cases0-2.bin: {device(inst, 60, (0, 4, 7)) == want}")
        bad += device(inst, 60, (0, 4, 7)) != want
    print(f"{len(cases)} cases, {bad} differing")
    subprocess.run([GB, "sessions", "rm", SESSION], cwd=ROOT, capture_output=True)
    return 1 if bad else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
