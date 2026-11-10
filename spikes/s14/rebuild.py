"""Rebuilds spike S14 from scratch, re-takes and checks its screenshots, and re-measures it.

Run from anywhere: python3 -B spikes/s14/rebuild.py
Needs woodcase and RGBDS on PATH, and gbcli (env GBCLI, default
/Users/ben/git/gbcli/target/debug/gbcli). Exits non-zero if a step fails, if a
screenshot differs by a pixel from the screen convert.py predicts, if a VRAM or
OAM write at budget B = 170 was ignored, if a drain stopped on the budget, if
the 10-a-line limit dropped an object, or if the song's sound writes moved.

Steps: render the mockup's band view and Song Options at scale 1; convert.py
writes streaming/include/gen.inc; delete build/, streaming/build and
streaming/.gbcli and build the ROM; copy it to s14-streaming.gb; take and check
the shots; read the frames a screen change and each change of look take;
measure the main loop and the VBlank handler; compare the audio log of a run
with screen changes and changes of look against a run without; patch the
budget upward to find the most the drain can copy inside VBlank.
"""
import json
import os
import re
import shutil
import subprocess
import sys
import time

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.normpath(os.path.join(HERE, "..", ".."))
GBCLI = os.environ.get("GBCLI", "/Users/ben/git/gbcli/target/debug/gbcli")
PROJ = os.path.join(HERE, "streaming")
WORK = os.path.join(HERE, "build")  # gitignored (spikes/*/build/)
SHOTS = os.path.join(HERE, "shots")
ROM = os.path.join(PROJ, "build", "streaming.gb")
MOCKUP = os.path.join(ROOT, "project", "mockups", "music-app.umbra")
BAND, OPTIONS = os.path.join(WORK, "band1.png"), os.path.join(WORK, "options1.png")
# Two screen changes, then a hat, a trick, a who, and a hat with a trick at once.
KEYS = ("SELECT@100 -SELECT@102 SELECT@200 -SELECT@202 A@260 -A@262 B@280 -B@282 START@300 -START@302 "
        "A@320 B@320 -A@322 -B@322")
KEY_FRAMES = 360
# The song alone, for the audio comparison: the same presses minus every button that does anything.
QUIET = ""


def sh(*args, cwd=PROJ, expect=0, quiet=False):
    print("$", " ".join(args), flush=True)
    p = subprocess.run(list(args), capture_output=True, text=True, cwd=cwd)
    out = (p.stdout + p.stderr).strip()
    if not quiet:
        print(out if len(out) < 3000 else out[:3000] + "\n…", flush=True)
    if expect is not None and p.returncode != expect:
        if quiet:
            print(out[:3000])
        sys.exit(f"exit {p.returncode} (wanted {expect})")
    return out


def gb(*args, expect=0, quiet=False):
    return sh(GBCLI, *args, "--dir", PROJ, expect=expect, quiet=quiet)


def reads(out):
    """The --read rows of a gbcli output, as {expression: value}."""
    return {m.group(1): int(m.group(2)) for m in re.finditer(r"read expr=(\S+) value=(-?\d+)", out)}


def check(name, *what, expect=0):
    small = os.path.join(WORK, f"{name}-1x.png")
    return sh(sys.executable, "-B", os.path.join(HERE, "convert.py"), BAND, OPTIONS, "--check", small, *what,
              cwd=HERE, expect=expect)


def shoot(sess, name):
    gb("shot", os.path.join(WORK, f"{name}-1x.png"), "--scale", "1", "--session", sess)
    gb("shot", os.path.join(SHOTS, f"s14-{name}.png"), "--scale", "4", "--session", sess)


def band_shot(name, step, look, keys=None, pal=None):
    """From boot (pressing `keys`) to the tick step `step` begins, then four frames so its writes land."""
    sess = f"s14-{name}"
    gb("run", ROM, "--session", sess, "--until", f"[wStep] == {step} && [wFlairDirty] == 0", "--frames", "600",
       *(["--keys", keys] if keys else []))
    gb("run", "--session", sess, "--frames", "4")
    shoot(sess, name)
    dropped = 1 if step & 2 == 0 else 0
    check(name, "band", str(step), str(dropped), *map(str, look), *([pal] if pal else []))


def main():
    for d in (WORK, os.path.join(PROJ, "build"), os.path.join(PROJ, ".gbcli")):
        shutil.rmtree(d, ignore_errors=True)
    os.makedirs(WORK)
    os.makedirs(os.path.join(PROJ, ".gbcli"))
    os.makedirs(SHOTS, exist_ok=True)
    sh("woodcase", "shot", MOCKUP, "Band View", "--out", BAND, "--scale", "1", cwd=ROOT)
    sh("woodcase", "shot", MOCKUP, "Song Options", "--out", OPTIONS, "--scale", "1", cwd=ROOT)
    sh(sys.executable, "-B", os.path.join(HERE, "convert.py"), BAND, OPTIONS,
       os.path.join(PROJ, "include", "gen.inc"), cwd=HERE)
    t0 = time.monotonic()
    gb("build")
    print(f"build took {time.monotonic() - t0:.2f} s wall")
    shutil.copy(ROM, os.path.join(HERE, "s14-streaming.gb"))
    rom_usage()

    shots()
    there, back = change_frames()
    flair_frames()
    measure()
    audio([(100, 100 + there), (200, 200 + back)])
    budget_sweep()
    print("\nrebuild.py: every step passed")


def rom_usage():
    with open(os.path.join(PROJ, "build", "streaming.map")) as f:
        text = f.read()
    summary = text[text.find("SUMMARY"):]
    print("ROM use (build/streaming.map SUMMARY):\n" + summary.strip()[:600])
    gb("sym", "FlairVersions*", "--session", "s14-sym", "--rom", ROM)


def shots():
    print("\n== screenshots")
    band_shot("before", 6, (0, 0, 0))
    # Mid-fade: Select one frame after step 6 begins; the second fade step's palette, $94, shows.
    sess = "s14-midfade"
    gb("run", ROM, "--session", sess, "--until", "[wStep] == 6", "--frames", "600")
    gb("run", "--session", sess, "--keys", "SELECT@1 -SELECT@3", "--until", "[wMode] == 2 && [wFadeStep] == 2",
       "--frames", "20")
    out = gb("run", "--session", sess, "--frames", "2", "--keys", "-SELECT@1", "--read", "[rBGP]", "--read", "[wStep]",
             "--read", "[wLitCol]")  # the release scheduled after the --until stop was dropped: send it again
    r = reads(out)
    if (r["[rBGP]"], r["[wStep]"], r["[wLitCol]"]) != (0x94, 6, 6):
        sys.exit(f"mid-fade shot not at the expected state: {r}")
    shoot(sess, "midfade")
    check("midfade", "band", "6", "0", "0", "0", "0", "94")
    check("midfade", "band", "6", "0", "0", "0", "0", "E4", expect=1)  # calibration: unfaded must differ
    # Mid-stream: tiles landing under a blank screen (both palettes $00, no sprites).
    sess = "s14-midstream"
    gb("run", ROM, "--session", sess, "--keys", "SELECT@100 -SELECT@102", "--until",
       "[wMode] == 3 && [wStreamLeft] < 120", "--frames", "600")
    gb("run", "--session", sess, "--frames", "2")
    shoot(sess, "midstream")
    check("midstream", "options", "00")
    # Song Options, whole.
    sess = "s14-options"
    gb("run", ROM, "--session", sess, "--keys", "SELECT@100 -SELECT@102", "--until", "[wMode] == 1", "--frames", "600")
    gb("run", "--session", sess, "--frames", "2")
    shoot(sess, "options")
    check("options", "options")
    # And back: Select again, then step 5 (a beat: the playing creatures low).
    gb("run", "--session", sess, "--keys", "SELECT@10 -SELECT@12", "--until", "[wMode] == 0", "--frames", "100")
    gb("run", "--session", sess, "--until", "[wStep] == 5", "--frames", "200")
    gb("run", "--session", sess, "--frames", "4")
    shoot(sess, "back")
    check("back", "band", "5", "1", "0", "0", "0")
    # Each look: A cycles the hat, B the trick, Start who.
    presses = {"hat1": "A@10 -A@12", "hat2": "A@10 -A@12 A@20 -A@22", "hat3": "A@10 -A@12 A@20 -A@22 A@30 -A@32",
               "trick1": "B@10 -B@12", "trick2": "B@10 -B@12 B@20 -B@22", "both": "A@10 B@10 -A@12 -B@12",
               "who": "START@10 -START@12", "who-dressed": "START@10 A@10 B@10 -START@12 -A@12 -B@12"}
    looks = {"hat1": (0, 1, 0), "hat2": (0, 2, 0), "hat3": (0, 3, 0), "trick1": (0, 0, 1), "trick2": (0, 0, 2),
             "both": (0, 1, 1), "who": (1, 0, 0), "who-dressed": (1, 1, 1)}
    for name, keys in presses.items():
        band_shot(name, 6, looks[name], keys=keys)
    check("hat1", "band", "6", "0", "0", "0", "0", expect=1)  # calibration: the old look must differ


def change_frames():
    print("\n== screen change: frames from the Select press to the new screen whole")
    sess = "s14-change"
    out = gb("run", ROM, "--session", sess, "--keys", "SELECT@100 -SELECT@102", "--until", "[wMode] == 1",
             "--frames", "600")
    out = gb("run", "--session", sess, "--frames", "1", "--read", "u16[wChangeStart]", "--read", "u16[wChangeDone]",
             "--read", "u16[wStreamTiles]")
    r = reads(out)
    there = r["u16[wChangeDone]"] - r["u16[wChangeStart]"]
    tiles = r["u16[wStreamTiles]"]
    out = gb("run", "--session", sess, "--keys", "SELECT@10 -SELECT@12", "--until", "[wMode] == 0", "--frames", "200")
    out = gb("run", "--session", sess, "--frames", "1", "--read", "u16[wChangeStart]", "--read", "u16[wChangeDone]",
             "--read", "u16[wStreamTiles]")
    r2 = reads(out)
    back = r2["u16[wChangeDone]"] - r2["u16[wChangeStart]"]
    print(f"to Song Options: {tiles} tiles streamed, {there} frames ({there / 59.7275:.3f} s); "
          f"back: {r2['u16[wStreamTiles]'] - tiles} tiles, {back} frames ({back / 59.7275:.3f} s)")
    return there, back


def flair_frames():
    print("\n== changes of look: tiles queued and frames until whole, for a press at each tick of a step")
    sess = "s14-flair"
    gb("run", ROM, "--session", sess, "--until", "[wStep] == 8", "--frames", "600", "--checkpoint", "step8")
    kinds = {"hat (A)": ["A"], "trick (B)": ["B"], "who (Start)": ["START"], "hat and trick (A+B)": ["A", "B"]}
    for kind, buttons in kinds.items():
        seen = []
        for d in range(1, 9):
            keys = " ".join(f"{b}@{d}" for b in buttons) + " " + " ".join(f"-{b}@{d + 2}" for b in buttons)
            out = gb("run", "--session", sess, "--at", "step8", "--keys", keys, "--frames", "20",
                     "--read", "[wFlairCount]", "--read", "u16[wFlairStart]", "--read", "u16[wFlairDone]",
                     "--read", "[wDrainStops]", quiet=True)
            r = reads(out)
            if r["[wDrainStops]"]:
                sys.exit("a drain stopped on the budget")
            seen.append((r["[wFlairCount]"], r["u16[wFlairDone]"] - r["u16[wFlairStart]"]))
        counts = {c for c, _ in seen}
        frames = [f for _, f in seen]
        print(f"{kind}: {sorted(counts)} tiles ({16 * max(counts)} bytes); frames until whole {min(frames)} to "
              f"{max(frames)} by the press's tick in the step {frames}")


def measure():
    print("\n== time: main loop, VBlank handler, ignored writes, sprites per line")
    m = ["--keys", KEYS, "--frames", str(KEY_FRAMES + 20)]
    gb("run", ROM, "--session", "s14-measure", "--to", "MainWork")
    gb("measure", "MainWork..MainDone", "--session", "s14-measure", "--iterations", str(KEY_FRAMES - 10), *m)
    gb("measure", "VBlank..VBlankDone", "--session", "s14-measure", "--iterations", str(KEY_FRAMES - 10), *m)
    # The streaming ticks alone: from the first streaming tick, the next 40 VBlanks.
    gb("run", ROM, "--session", "s14-stream", "--keys", "SELECT@100 -SELECT@102", "--until", "[wMode] == 3",
       "--frames", "600")
    gb("measure", "VBlank..VBlankDone", "--session", "s14-stream", "--iterations", "34", "--frames", "60")
    gb("measure", "VBlank..VBlankDrained", "--session", "s14-stream", "--iterations", "34", "--frames", "60")
    # The look's scan, from the tick that reads the press: who, the most tiles.
    gb("run", ROM, "--session", "s14-scan", "--until", "[wStep] == 8", "--frames", "600")
    for name, keys, ticks in (("who", "START@1 -START@3", 4), ("hat", "A@1 -A@3", 1)):
        print(f"-- {name}: marking the changed tiles, then queueing them, tick by tick")
        gb("measure", "FlairMark..FlairMarkDone", "--session", "s14-scan", "--iterations", "1", "--keys", keys,
           "--frames", "30")
        gb("measure", "FlairScan..FlairScanDone", "--session", "s14-scan", "--iterations", str(ticks), "--keys", keys,
           "--frames", "30")
    out = gb("run", ROM, "--session", "s14-ign", "--frames", str(KEY_FRAMES), "--keys", KEYS, "--oam-log",
             "--frame-budget", "--read", "[wDrainStops]")
    if "ignored" in out:
        sys.exit("a VRAM or OAM write landed outside VBlank and was ignored at B = 170")
    if reads(out)["[wDrainStops]"]:
        sys.exit("a drain stopped on the budget")
    print("no VRAM or OAM write was ignored over the button run at B = 170, and no drain stopped on the budget")
    raw = gb("run", ROM, "--session", "s14-oamj", "--frames", str(KEY_FRAMES), "--keys", KEYS, "--oam-log", "--json",
             expect=None, quiet=True)
    report_lines(raw)


def audio_log(sess, keys):
    args = ["run", ROM, "--session", sess, "--frames", str(KEY_FRAMES), "--audio-log", "--json"]
    if keys:
        args += ["--keys", keys]
    raw = gb(*args, quiet=True)
    return json.loads(raw)["result"]["audio"]["log"]


def audio(windows):
    print("\n== the song: sound writes with and without screen changes and changes of look")
    quiet = audio_log("s14-au-quiet", QUIET)
    busy = audio_log("s14-au-busy", KEYS)
    key = [(e["frame"], e["addr"], e["value"]) for e in quiet]
    key2 = [(e["frame"], e["addr"], e["value"]) for e in busy]
    steps = sorted({e["frame"] for e in quiet if e["addr"] in (0xFF14, 0xFF19, 0xFF1E, 0xFF23)})
    print(f"quiet run: {len(quiet)} sound writes; busy run: {len(busy)}; frames with a note triggered: {len(steps)}")
    if key != key2:
        diff = next(i for i in range(min(len(key), len(key2))) if key[i] != key2[i]) if key[:1] else 0
        sys.exit(f"the song's writes moved: first difference at write {diff}: {key[diff:diff + 2]} vs {key2[diff:diff + 2]}")
    # The comparison covers the changes only if notes start while they run: count them (gbcli frames since
    # boot; KEYS presses Select at 100 and 200, and each change lasts what change_frames() measured).
    inside = sum(1 for f in steps if any(a <= f <= b for a, b in windows))
    print(f"frames with a note triggered while a screen change ran (gbcli frames {windows}): {inside}")
    if not inside:
        sys.exit("no note started during a screen change, so the comparison shows nothing")
    same_line = sum(1 for a, b in zip(quiet, busy) if a["ly"] == b["ly"])
    dt = [b["elapsed"] - a["elapsed"] for a, b in zip(quiet, busy)]
    print(f"every sound write is on the same frame with the same register and value in both runs; "
          f"same line {same_line} of {len(quiet)}; the busy run's writes are {min(dt)} to {max(dt)} ticks "
          f"(2^23 Hz) later")


def budget_sweep():
    print("\n== the budget the drain can do inside VBlank, by patching B")
    best = None
    for b in (170, 180, 189, 195, 200, 205, 210, 231):
        sess = f"s14-b{b}"
        out = gb("run", ROM, "--session", sess, "--patch", f"DrainBudget={b}", "--keys",
                 "SELECT@60 -SELECT@62 SELECT@140 -SELECT@142 START@200 -START@202 A@230 B@230 -A@232 -B@232",
                 "--frames", "260", "--read", "u16[wChangeStart]", "--read", "u16[wChangeDone]",
                 "--read", "[wDrainStops]", quiet=True)
        ign = re.search(r"(\d+) VRAM writes ignored", out)
        gb("run", ROM, "--session", f"{sess}m", "--patch", f"DrainBudget={b}", "--keys", "SELECT@60 -SELECT@62",
           "--until", "[wMode] == 3", "--frames", "200", quiet=True)
        mo = gb("measure", "VBlank..VBlankDrained", "--session", f"{sess}m", "--iterations", "30", "--frames", "60",
                quiet=True)
        mx = re.search(r"max=(\d+)", mo)
        r = reads(out)
        print(f"B = {b}: {b // 21} tiles or {b // 25} map rows a tick; worst VBlank..VBlankDrained while streaming "
              f"{mx.group(1) if mx else '?'} T; VRAM writes ignored: {ign.group(1) if ign else 0}; "
              f"the return to the band view took {r['u16[wChangeDone]'] - r['u16[wChangeStart]']} frames; "
              f"drains stopped on the budget {r['[wDrainStops]']}")
        if not ign and (best is None or b > best):
            best = b
    print(f"largest B tried with no write ignored: {best}")


def report_lines(raw):
    frames = [f for f in find_frames(json.loads(raw)) or [] if not f.get("lcd_off")]
    if not frames:
        sys.exit("no OAM frames with the LCD on in gbcli's --json output")
    most_used = most_line = dropped = 0
    where = (None, None)
    for fr in frames:
        objs = [o for o in fr["objects"] if o["on_screen"]]
        most_used = max(most_used, len(objs))
        for line in range(144):
            n = sum(1 for o in objs if o["screen_y"] <= line < o["screen_y"] + fr["height"])
            if n > most_line:
                most_line, where = n, (fr["frame"], line)
        dropped += sum(1 for o in objs if o["dropped_by_line_limit"])
    print(f"OAM log: {len(frames)} frames with the LCD on; most objects on screen {most_used}; "
          f"most on one line {most_line} (first at frame {where[0]}, line {where[1]}); objects dropped {dropped}")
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
