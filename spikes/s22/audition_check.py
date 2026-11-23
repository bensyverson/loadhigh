"""S23: the audition end to end on the ROM: build, bake the short preview, play it looped under the placeholder envelope.

Run: python3 -B -I spikes/s22/audition_check.py [WAV_DIR]

Boots RunMode 10 with RunSong 0 (the S21 melody off: the clips are the wave voice alone) (build from wBPatch with wBPreview 1 and a 256-sample slice, bake, then HaltPlay on the slot looped), writes
the pad's patch (C4 triad), and checks: the bake publishes within a second (frames reported); the wave volume (NR32)
then takes all of wContour's 128 values in order, a step every 128 samples (131,072 ticks of 2^23 Hz: each gap within 4%, since the write lands in
one of a block's slices, and the mean within 0.5%); no stream slice
runs late (`wLate` 0). With WAV_DIR it also saves what the run played as WAVs of the pad and the pluck16 (default local/s22).
Exit 0 when all hold.
"""
import json
import os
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
NR32 = 0xFF1C
STEP_TICKS = 128 * (1 << 23) // 8192
HOLD_UNTIL = 90                 # frames A is held (past the sustain's first step for the pad and the pluck)
PLAY_FRAMES = 240               # the note's whole 2 s contour, and the silence after it


def gb(session: str, *args: str) -> str:
    return subprocess.run([GB, *args, "--session", session], cwd=ROOT, capture_output=True, text=True).stdout


def value(session: str, expr: str) -> int:
    return int(re.search(r"value=(\d+)", gb(session, "read", expr)).group(1))


def audition(name: str, inst: fm.Instrument, tonic: int, offsets: tuple[int, ...], wav: str | None) -> bool:
    session = f"s22aud-{name}-{os.getpid()}"
    boot = subprocess.run([GB, "run", ROM, "--session", session, "--from", "boot", "--patch", "RunMode=$0A", "--patch", "RunPat=$00",
                           "--patch", "RunSlices=$FF", "--patch", "RunPitch=$02", "--patch", "RunPeak=$00", "--patch", "RunShare=$00",
                           "--patch", "RunSong=$00", "--frames", "40"], cwd=ROOT, capture_output=True, text=True)
    if boot.returncode:
        raise RuntimeError("boot failed: " + boot.stderr.strip())
    csv = lambda b: ",".join(str(x) for x in b)
    gb(session, "write", f"wBPatch={csv(records.patch_bytes(inst))}", f"wBTonic={tonic - records.NOTE_LO}", f"wBNotes={len(offsets)}",
       f"wBOffs={csv(bytes(o & 255 for o in offsets).ljust(3, b'\0'))}", "wBSlice=0,1", "wBPreview=1", "wBakeDone=0", "wBGo=1")
    out = gb(session, "run", "--until", "[wBakeDone]", "--frames", "600")
    frames = int(re.search(r"budget frames=(\d+)", out).group(1))
    run = ["run", "--frames", str(PLAY_FRAMES), "--keys", f"A@1 -A@{HOLD_UNTIL}", "--audio-log", "--json"] + (["--wav", wav] if wav else [])
    log = json.loads(gb(session, *run))["result"]["audio"]["log"]
    vols = [(e["ticks"], e["value"]) for e in log if e["addr"] == NR32]
    table = list(records.contour(inst.voices[0].amp))
    cad, cg = value(session, "[wCad]"), value(session, "[wCg]")
    want = table[:cad + 1] + table[cg:]           # A held waits at the first sustain step; letting go skips the rest of the sustain
    got = [v for _, v in vols]
    gaps = [b[0] - a[0] for a, b in zip(vols, vols[1:])]
    del gaps[cad]                                 # the held step's own gap is as long as the hold
    late = value(session, "[wLate]")
    ok = (frames < 60 and got == want
          and all(abs(g - STEP_TICKS) <= STEP_TICKS // 25 for g in gaps) and abs(sum(gaps) / len(gaps) - STEP_TICKS) <= STEP_TICKS // 200
          and late == 0)
    print(f"{name:10} bake {frames} frames; {len(got)} NR32 writes in {PLAY_FRAMES} frames, match the contour: "
          f"{got == want}; step {min(gaps)}..{max(gaps)} ticks (want {STEP_TICKS}); late slices {late}: {'ok' if ok else 'FAILED'}")
    subprocess.run([GB, "sessions", "rm", session], cwd=ROOT, capture_output=True)
    return ok


def main(argv: list[str]) -> int:
    wav_dir = argv[0] if argv else os.path.join(ROOT, "local", "s22")
    os.makedirs(wav_dir, exist_ok=True)
    subprocess.run([GB, "build", HERE], cwd=ROOT, capture_output=True, check=True)
    pad = fm.stretched(fm.PRESETS["pad"], make_data.STRETCH)
    ok = audition("pad", pad, 60, (0, 4, 7), os.path.join(wav_dir, "audition-pad.wav"))
    ok &= audition("pluck16", make_data.PLUCK16, 60, (0, 4, 7), os.path.join(wav_dir, "audition-pluck16.wav"))
    print("ok" if ok else "FAILED")
    return 0 if ok else 1


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
