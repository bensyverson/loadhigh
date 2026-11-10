"""Rebuilds spike S12 from scratch, re-takes its screenshots and re-measures it.

Run from anywhere: python3 -B spikes/s12/rebuild.py
Needs woodcase and RGBDS on PATH, and gbcli (env GBCLI, default
/Users/ben/git/gbcli/target/debug/gbcli). Exits non-zero if any step fails,
if a screenshot differs by a pixel from the screen convert.py expects, or if
the 10-sprites-a-line limit dropped an object.

Steps: render the mockup's band view at scale 1 (build/band1.png); convert.py
writes band-view/include/gen.inc; delete band-view/build and band-view/.gbcli
and build the ROM; copy it to s12-band-view.gb; take four screenshots (shots/,
scale 4) and check each at scale 1; measure the main loop and the VBlank
handler with gbcli measure over a run that presses every button; log OAM over
the same run and count sprites in use and the most on one line.
"""
import json
import os
import shutil
import subprocess
import sys
import time

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.normpath(os.path.join(HERE, "..", ".."))
GBCLI = os.environ.get("GBCLI", "/Users/ben/git/gbcli/target/debug/gbcli")
PROJ = os.path.join(HERE, "band-view")
WORK = os.path.join(HERE, "build")  # gitignored (spikes/*/build/)
SHOTS = os.path.join(HERE, "shots")
ROM = os.path.join(PROJ, "build", "band-view.gb")
MOCKUP = os.path.join(WORK, "band1.png")
# Every button, from boot: down to Bun, A brings it in, B sits it out, up to Froggy, Start twice.
KEYS = "DOWN@200 -DOWN@202 A@230 -A@232 B@300 -B@302 UP@330 -UP@332 START@360 -START@362 START@400 -START@402"
KEY_FRAMES = 480


def sh(*args, cwd=PROJ, expect=0):
    print("$", " ".join(args), flush=True)
    p = subprocess.run(list(args), capture_output=True, text=True, cwd=cwd)
    out = (p.stdout + p.stderr).strip()
    print(out if len(out) < 4000 else out[:4000] + "\n…", flush=True)
    if expect is not None and p.returncode != expect:
        sys.exit(f"exit {p.returncode} (wanted {expect})")
    return out


def gb(*args, expect=0):
    return sh(GBCLI, *args, "--dir", PROJ, expect=expect)


def shot(name, until, step, dropped, before=None, after=None, state=()):
    """A fresh session from boot (pressing `before`), run to `until`, then four frames (pressing
    `after`) so the VRAM job lands; the shot must match convert.py's screen for that state."""
    sess = f"s12-{name}"
    gb("run", ROM, "--session", sess, "--until", until, "--frames", "600", *(["--keys", before] if before else []))
    gb("run", "--session", sess, "--frames", "4", *(["--keys", after] if after else []))
    small = os.path.join(WORK, f"{name}-1x.png")
    gb("shot", small, "--scale", "1", "--session", sess)
    gb("shot", os.path.join(SHOTS, f"s12-{name}.png"), "--scale", "4", "--session", sess)
    sh(sys.executable, "-B", os.path.join(HERE, "convert.py"), MOCKUP, "--check", small, str(step), str(dropped),
       *state, cwd=HERE)


def main():
    for d in (WORK, os.path.join(PROJ, "build"), os.path.join(PROJ, ".gbcli")):
        shutil.rmtree(d, ignore_errors=True)
    os.makedirs(WORK)
    os.makedirs(os.path.join(PROJ, ".gbcli"))
    os.makedirs(SHOTS, exist_ok=True)
    sh("woodcase", "shot", os.path.join(ROOT, "project", "mockups", "music-app.umbra"), "Band View",
       "--out", MOCKUP, "--scale", "1", cwd=ROOT)
    sh(sys.executable, "-B", os.path.join(HERE, "convert.py"), MOCKUP, os.path.join(PROJ, "include", "gen.inc"),
       cwd=HERE)
    t0 = time.monotonic()
    gb("build")
    print(f"build took {time.monotonic() - t0:.2f} s wall")
    shutil.copy(ROM, os.path.join(HERE, "s12-band-view.gb"))
    gb("sym", "*Tiles*", "--session", "s12-sym", "--rom", ROM)

    shot("midnote", "[wStep] == 7", 7, 0)       # Froggy and Moss mid-note, everyone up
    shot("beat", "[wStep] == 8", 8, 1)          # on the beat: down a pixel, singing new notes
    # Calibration: the same shot checked as if nobody had dropped must fail.
    sh(sys.executable, "-B", os.path.join(HERE, "convert.py"), MOCKUP, "--check", os.path.join(WORK, "beat-1x.png"),
       "8", "0", cwd=HERE, expect=1)
    shot("mockup", "[wStep] == 6", 6, 0)        # the mockup's playhead
    shot("rest", "[wStep] == 5", 5, 0, after="START@0 -START@2", state=["paused=1"])  # paused: all at rest
    # Down to Bun and A: Bun selected and playing, on the beat at step 9 (Bun's third note)
    shot("buttons", "[wStep] == 9", 9, 1, before="DOWN@10 -DOWN@12 A@14 -A@16", state=["sel=1", "out="])

    measure = ["--keys", KEYS, "--frames", str(KEY_FRAMES + 20)]
    gb("run", ROM, "--session", "s12-measure", "--to", "MainWork")
    gb("measure", "MainWork..MainDone", "--session", "s12-measure", "--iterations", str(KEY_FRAMES - 10), *measure)
    gb("measure", "VBlank..VBlankDone", "--session", "s12-measure", "--iterations", str(KEY_FRAMES - 10), *measure)

    out = gb("run", ROM, "--session", "s12-oam", "--frames", str(KEY_FRAMES), "--keys", KEYS, "--oam-log")
    if "ignored" in out:  # gbcli warns of every VRAM or OAM write the PPU ignored in modes 2-3
        sys.exit("a VRAM or OAM write landed outside VBlank and was ignored")
    print("no VRAM or OAM write was ignored over the button run")
    raw = gb("run", ROM, "--session", "s12-oamj", "--frames", str(KEY_FRAMES), "--keys", KEYS, "--oam-log", "--json",
             expect=None)
    report_lines(raw)


def report_lines(raw):
    """Counts objects on screen and the most on one line, per frame, from the --json OAM log."""
    frames = [f for f in find_frames(json.loads(raw)) or [] if not f.get("lcd_off")]
    if not frames:
        sys.exit("no OAM frames with the LCD on in gbcli's --json output")
    most_used = most_line = dropped = 0
    for fr in frames:
        objs = [o for o in fr["objects"] if o["on_screen"]]
        most_used = max(most_used, len(objs))
        for line in range(144):
            n = sum(1 for o in objs if o["screen_y"] <= line < o["screen_y"] + fr["height"])
            if n > most_line:
                most_line, where = n, (fr["frame"], line)
        dropped += sum(1 for o in objs if o["dropped_by_line_limit"])
    print(f"OAM log: {len(frames)} frames with the LCD on; most objects on screen {most_used}; "
          f"most on one line {most_line} (first at frame {where[0]}, line {where[1]}); objects dropped by the line limit {dropped}")
    if dropped:
        sys.exit("the 10-a-line limit dropped objects")


def find_frames(doc):
    if isinstance(doc, dict):
        for k, v in doc.items():
            if k == "frames" and isinstance(v, list):
                return v
            got = find_frames(v)
            if got:
                return got
    elif isinstance(doc, list):
        for v in doc:
            got = find_frames(v)
            if got:
                return got
    return None


if __name__ == "__main__":
    main()
