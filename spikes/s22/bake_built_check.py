"""S23/S22: the bake of the records the device builds must be what the shipped bake stores.

Run: python3 -B -I spikes/s22/bake_built_check.py

For each case, boots RunMode 9 (build from wBPatch, wBTonic, wBNotes, wBOffs and wBSlice, then bake the records,
measured peak, exact: RunStride 1, Ctrl 16 as shipped), waits for the publish, and checks the slot in SRAM: the header
(LDP1, the loop's start, slice, total, rate); the block kernel's payload equal byte for byte to the per-sample kernel's
(RunKernel 0) on the same records; for the pad, equal to the shipped golden `chord-ctrl16-measured.bin`; and the error
against the PC model (`records.bake_levels`, Ctrl 1) in 4-bit levels, which Ctrl 16 makes nonzero by design (at most 1 for the
pad). The audition-sized cases are also baked at Ctrl 1 on the device, which must equal the model exactly. Cases: the pad and pluck16 chords, then audition-sized ones (a 256-sample slice, settled envelopes, one to three notes,
one or two voices).
Exit 0 when every case agrees.
"""
import os
import re
import struct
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
SAV = os.path.join(ROOT, "local", "s22", "built.sav")
SRAM_OFFSET = 0x2000


def gb(session: str, *args: str) -> str:
    return subprocess.run([GB, *args, "--session", session], cwd=ROOT, capture_output=True, text=True).stdout


def csv(data: bytes) -> str:
    return ",".join(str(b) for b in data)


def bake_on_device(name: str, inst, tonic: int, offsets: tuple[int, ...], slice_len: int, kernel: int = 1, ctrl: int = 16) -> bytes:
    """The slot the ROM leaves in SRAM: header and payload."""
    session = f"s22b-{sum(map(ord, name))}-{os.getpid()}"
    boot = subprocess.run([GB, "run", ROM, "--session", session, "--from", "boot", "--patch", "RunMode=$09", "--patch", "RunPeak=$00",
                           "--patch", "RunStride=$01", "--patch", "RunShare=$00", "--patch", f"RunKernel=${kernel:02X}", "--patch", f"RunCtrl=${ctrl:02X}", "--frames", "40"], cwd=ROOT, capture_output=True, text=True)
    if boot.returncode:
        raise RuntimeError("boot failed: " + boot.stderr.strip())
    offs = bytes(o & 0xFF for o in offsets).ljust(3, b"\0")
    gb(session, "write", f"wBPatch={csv(records.patch_bytes(inst))}", f"wBTonic={tonic - records.NOTE_LO}", f"wBNotes={len(offsets)}",
       f"wBOffs={csv(offs)}", f"wBSlice={slice_len & 255},{slice_len >> 8}", "wBPreview=0", "wBakeDone=0", "wBGo=1")
    out = gb(session, "run", "--until", "[wBakeDone]", "--frames", "6000", "--wall-guard", "900")
    if not re.search(r"^stop predicate", out, re.M):
        raise RuntimeError("the bake did not finish: " + out.strip().splitlines()[0])
    os.makedirs(os.path.dirname(SAV), exist_ok=True)
    gb(session, "sav", SAV)
    sav = open(SAV, "rb").read()
    subprocess.run([GB, "sessions", "rm", session], cwd=ROOT, capture_output=True)
    return sav[SRAM_OFFSET:SRAM_OFFSET + 16 + records.lengths(inst, slice_len)[1] // 2]


def cases():
    pad = fm.stretched(fm.PRESETS["pad"], make_data.STRETCH)
    settled = lambda amp_s, idx_s: (fm.Env(16, 16, amp_s, 16), fm.Env(16, 16, idx_s, 16))
    def voice(ratio, index, detune, amp_s=180, idx_s=100):
        amp, idx = settled(amp_s, idx_s)
        return fm.Voice(ratio, index, amp, idx, detune)
    out = [("pad", pad, 60, (0, 4, 7), 8192, True),
           ("pluck16", make_data.PLUCK16, 60, (0, 4, 7), 8192, False)]
    for label, voices, tonic, offsets in (("preview 1 note 2 voices", (voice((1, 1), 70, -6), voice((2, 1), 45, 6)), 60, (0,)),
                                           ("preview triad 1 voice", (voice((2, 1), 120, 0),), 60, (0, 4, 7)),
                                           ("preview 2 notes 2 voices low", (voice((1, 1), 70, -6), voice((3, 2), 90, 6)), 36, (0, 7))):
        out.append((label, fm.Instrument("p", voices, 16), tonic, offsets, 256, False))
    return out


def main() -> int:
    subprocess.run([GB, "build", HERE], cwd=ROOT, capture_output=True, check=True)
    bad = 0
    for label, inst, tonic, offsets, slice_len, golden in cases():
        slot = bake_on_device(label.replace(" ", ""), inst, tonic, offsets, slice_len)
        hold, total = records.lengths(inst, slice_len)
        want_levels = records.bake_levels(inst, tonic, offsets, slice_len)
        start, slice_got, total_got, rate = struct.unpack_from("<HHHH", slot, 4)
        ok = slot[:4] == b"LDP1" and (start, slice_got, total_got, rate) == (hold - slice_len, slice_len, total, 8192)
        slow = bake_on_device(label.replace(" ", "") + "-ps", inst, tonic, offsets, slice_len, kernel=0)
        ok = ok and slot == slow
        if golden:
            ref = open(os.path.join(HERE, "include", "chord-ctrl16-measured.bin"), "rb").read()
            ok = ok and slot[16:] == ref[16:]
        if not golden and slice_len == 256:     # the audition-sized bakes are short: at Ctrl 1 the device is the PC model
            exact = bake_on_device(label.replace(" ", "") + "-c1", inst, tonic, offsets, slice_len, kernel=0, ctrl=1)
            ok = ok and exact[16:] == want_levels
            print(f"{'':30} Ctrl 1 on the device == the PC model: {exact[16:] == want_levels}")
        err = max(abs(n - m) for a, b in zip(slot[16:], want_levels) for n, m in ((a >> 4, b >> 4), (a & 15, b & 15)))
        ok = ok and (err <= 1 or not golden)
        print(f"{label:30} {'ok' if ok else 'DIFFERS'}: block kernel == per-sample kernel {slot == slow}; "
              f"{sum(a != b for a, b in zip(slot[16:], want_levels))} of {len(want_levels)} bytes off the model, max {err} level")
        bad += not ok
    print("ok" if not bad else "FAILED")
    return 1 if bad else 0


if __name__ == "__main__":
    sys.exit(main())
