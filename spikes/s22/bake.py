"""S22: bakes the chord in SameBoy and reports the cost and the correctness.

Run: python3 -B -I spikes/s22/bake.py [TICKS [PEAK [CTRL [KERNEL [NOTES [VOICE2 [STRIDE [HEAD]]]]]]]]  # the budget a frame in DIV ticks of 256 T (default 200, 73%); PEAK 1 skips pass 1 (default), 0 measures it;
CTRL is the samples between envelope steps (1 = the model; 2, 4, 8, 16 are lossy); NOTES (1..3) is the chord's note count, VOICE2 0 drops each note's second FM voice; STRIDE K renders one pass-1 block in K (the peak is then an estimate), HEAD 1 renders every block until the envelopes settle first; KERNEL 1 runs the block kernel
(Ctrl 16 only) and must match include/chord-ctrl16.bin byte for byte

With S22_PROJECT=DIR it bakes and compares in that copy of the project (make_project.py), not this one.

One run from boot with RunMode 1 (bake, then idle) until `wBakeDone`, with the frame budget on:
prints the frame the bake finished at (from boot), the lag frames after the first 30 (the bake's own) and the mean active T a frame, then compares
SRAM $2000.. with include/chord.bin (the PC model's file) and prints how many bytes differ.
Exit 0 only when the bytes are identical (S22's byte-identical levers). With CTRL > 1 the levels
differ from the model's by design: it prints the error in 4-bit levels and saves WAVs of both to
local/s22/ (ctrlN.wav, model.wav) to A/B. The lag figure
includes the boot's arena validation (about 7 frames, S21's finding), which is not the bake's.
"""
import glob
import math
import os
import re
import shutil
import subprocess
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.abspath(os.path.join(HERE, "..", ".."))
GB = os.environ.get("LDH_GBCLI", os.path.join(ROOT, "..", "gbcli", "target-p9", "debug", "gbcli"))
PROJECT = os.path.abspath(os.path.join(ROOT, os.environ["S22_PROJECT"])) if "S22_PROJECT" in os.environ else HERE
ROM = os.path.join(PROJECT, "build", os.path.basename(PROJECT) + ".gb")
OUT = os.path.join(ROOT, "local", "s22")
SESSION = f"s22bake-{os.getpid()}"
SRAM_OFFSET = 0x2000            # the arena's first slot (S20)


def sh(args):
    return subprocess.run(args, cwd=ROOT, capture_output=True, text=True).stdout


def main(argv):
    share = int(argv[0]) if argv else 200
    peak = int(argv[1]) if len(argv) > 1 else 1
    ctrl = int(argv[2]) if len(argv) > 2 else 1
    kernel = int(argv[3]) if len(argv) > 3 else 0
    notes = int(argv[4]) if len(argv) > 4 else 3
    voice2 = int(argv[5]) if len(argv) > 5 else 1
    stride = int(argv[6]) if len(argv) > 6 else 1
    head = int(argv[7]) if len(argv) > 7 else 0
    rows = os.path.join(PROJECT, "include", "rows-mod.bin")
    if kernel and (not os.path.exists(rows) or os.path.getmtime(rows) < os.path.getmtime(os.path.join(HERE, "make_rows.py"))):
        subprocess.run([sys.executable, "-B", "-I", os.path.join(HERE, "make_rows.py"), os.path.join(PROJECT, "include")], check=True)
    os.makedirs(OUT, exist_ok=True)
    if PROJECT != HERE:         # the copy keeps its own data; its code follows this spike's
        for sub, pattern in (("src", "*.asm"), ("include", "*.asm")):
            for path in glob.glob(os.path.join(HERE, sub, pattern)):
                shutil.copy(path, os.path.join(PROJECT, sub, os.path.basename(path)))
    subprocess.run([GB, "build", PROJECT], cwd=ROOT, capture_output=True, check=True)
    boot = 30                   # the boot's arena validation (about 9 frames) is not the bake's lag
    boot_run = subprocess.run([GB, "run", ROM, "--session", SESSION, "--from", "boot", "--patch", "RunMode=$01",
        "--patch", f"RunShare=${share:02X}", "--patch", f"RunPeak=${peak:02X}", "--patch", f"RunCtrl=${ctrl:02X}",
        "--patch", f"RunKernel=${kernel:02X}", "--patch", f"RunNotes=${notes:02X}", "--patch", f"RunVoice2=${voice2:02X}", "--patch", f"RunStride=${stride:02X}", "--patch", f"RunHead=${head:02X}",
        "--frames", str(boot)], cwd=ROOT, capture_output=True, text=True)
    if boot_run.returncode:      # an unknown --patch symbol must stop the run, not fall back to the ROM's defaults
        print("the patched boot failed:", boot_run.stderr.strip().splitlines()[:1])
        return 3
    out = sh([GB, "run", "--session", SESSION, "--until", "[wBakeDone]", "--frames", "60000", "--frame-budget",
              "--wall-guard", "900"])
    frame = re.search(r"stop .* frame=(\d+)", out)
    if not re.search(r"^stop (until|predicate)", out, re.M):
        print("the bake did not finish:", [l for l in out.splitlines() if l.startswith("stop")][:1])
        return 2
    budget = [l for l in out.splitlines() if l.startswith("frame_budget")]
    peak_read = sh([GB, "read", "u16[wPeak]", "--session", SESSION])
    found = re.search(r"value=(\d+)", peak_read)
    print(f"peak {found.group(1) if found else '?'}")
    sav = os.path.join(OUT, "bake.sav")
    sh([GB, "sav", sav, "--session", SESSION])
    got = open(sav, "rb").read()
    want = open(os.path.join(PROJECT, "include", "chord.bin"), "rb").read()
    window = got[SRAM_OFFSET:SRAM_OFFSET + len(want)]
    diff = sum(1 for a, b in zip(window, want) if a != b) + abs(len(window) - len(want))
    lag = re.search(r"lag=(\d+)", budget[0]) if budget else None
    print(f"budget {share} ticks, peak {'preset' if peak else 'measured'}: bake finished at frame {int(frame.group(1)) if frame else 0};  "
          f"{budget[0].replace('frame_budget ', '') if budget else 'no budget line'}")
    print(f"bytes differing from chord.bin: {diff} of {len(want)}")
    if ctrl == 16:              # the per-sample kernel's Ctrl 16 output, which every kernel must reproduce
        golden = open(os.path.join(PROJECT, "include", golden_name(peak, notes, voice2)), "rb").read()
        gdiff = sum(1 for a, b in zip(window, golden) if a != b)
        print(f"bytes differing from the Ctrl 16 golden: {gdiff} of {len(golden)}")
        if kernel:
            return 0 if gdiff == 0 else 1
    if diff:
        compare(window[16:], want[16:], ctrl)
    return 0 if diff == 0 else 1


def golden_name(peak: int, notes: int, voice2: int = 1) -> str:
    """The per-sample kernel's output for this peak, note count and voices (the block kernel must match it)."""
    if not voice2:
        return f"chord-ctrl16-v1-{'p' if peak else 'm'}{notes}.bin"
    if notes == 3:
        return "chord-ctrl16.bin" if peak else "chord-ctrl16-measured.bin"
    return f"chord-ctrl16-{'p' if peak else 'm'}{notes}.bin"


def levels(payload: bytes) -> list[int]:
    return [n for b in payload for n in (b >> 4, b & 15)]


def compare(got: bytes, want: bytes, ctrl: int) -> None:
    """The error of a lossy bake against the model, in 4-bit levels, and the WAVs to A/B."""
    sys.path.insert(0, os.path.join(HERE, "..", "..", "scripts"))
    import fm_instruments as fm
    a, b = levels(got), levels(want)
    err = [x - y for x, y in zip(a, b)]
    rms = (sum(e * e for e in err) / len(err)) ** 0.5
    sig = (sum((y - 8) ** 2 for y in b) / len(b)) ** 0.5
    print(f"levels differing {sum(1 for e in err if e)} of {len(err)}; max |error| {max(abs(e) for e in err)}; "
          f"rms error {rms:.3f} levels against the model's rms {sig:.2f} ({20 * math.log10(sig / rms) if rms else 99:.1f} dB)")
    fm.write_wav4(os.path.join(OUT, f"ctrl{ctrl}.wav"), a, 8192)
    fm.write_wav4(os.path.join(OUT, "model.wav"), b, 8192)


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
