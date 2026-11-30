#!/usr/bin/env python3
"""Which ticks of the music app's transition sweep and row change miss the frame, and why.

Builds a copy of the app with a heavy song (a note every two steps), drives the same presses as
crates/ldh/tests/it/music_ticks_rom.rs (keep the two in step), and prints each lagging tick's
frame, window and cost in M-cycles. A tick is measured from its first frame to the first frame
in which the CPU halts; two ticks that run without an idle frame between them read as one.

  python3 -I scripts/music_lag.py WORKDIR [--ldh target/debug/ldh]

Four runs, to attribute each lagging tick (project/gotchas.md ▸ two causes that meet in the
middle): as built; `stream off` (the ROM's `PartsStep` patched to `ret`, so no sprite's parts
are queued); `draw off` (the app's `draw_budget` returns 0); and both. --variant NAME runs one.
gbcli must be on PATH.
"""
import argparse
import json
import os
import shutil
import subprocess
import sys
import uuid

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import rom_ticks  # noqa: E402

WINDOW = 300
SWEEP = [
    ("Stage>Chooser", "SELECT", 10), ("Chooser>Options", "RIGHT", 310), ("Options>Chooser", "LEFT", 610),
    ("Chooser>Band rows", "DOWN", 910), ("Chooser>Flair", "A", 1210), ("Flair>Chooser", "B", 1510),
    ("Chooser>Stage", "SELECT", 1810), ("Stage>Chooser", "SELECT", 2110), ("Chooser>Options", "RIGHT", 2410),
    ("Options>Stage", "B", 2710),
]
ROWS = ("DOWN@4 -DOWN@7 RIGHT@10 -RIGHT@13 DOWN@40 -DOWN@43 RIGHT@70 -RIGHT@73 "
        "DOWN@100 -DOWN@103 RIGHT@130 -RIGHT@133 DOWN@160 -DOWN@163 "
        "RIGHT@190 -RIGHT@193 UP@220 -UP@223 LEFT@250 -LEFT@253 "
        "UP@280 -UP@283 LEFT@310 -LEFT@313 UP@340 -UP@343 LEFT@370 -LEFT@373")
BUDGET = "fn draw_budget() -> u8 {"


def build(work, ldh, draw_off):
    name = "nodraw" if draw_off else "asis"
    app = os.path.join(work, name, "app")
    subprocess.run([sys.executable, "-I", os.path.join(HERE, "music_song.py"), app, "2", "2", "2", "2"], check=True)
    if draw_off:
        path = os.path.join(app, "draw.ldh")
        text = open(path).read()
        assert text.count(BUDGET) == 1, "draw_budget changed shape"
        at = text.index("\n", text.index(BUDGET))
        open(path, "w").write(text[:at] + "\n  if clock.playing { return 0 }" + text[at:])
    out = os.path.join(work, name)
    os.makedirs(os.path.join(out, ".gbcli"), exist_ok=True)
    rom = os.path.join(out, "music.gb")
    subprocess.run([ldh, "build", app, "--out", rom], check=True, capture_output=True)
    return rom


def stream_off(rom):
    """A copy of `rom` whose PartsStep returns at once."""
    at = None
    for line in open(os.path.splitext(rom)[0] + ".sym"):
        parts = line.split()
        if len(parts) == 2 and parts[1] == "PartsStep":
            bank, addr = (int(x, 16) for x in parts[0].split(":"))
            at = addr if addr < 0x4000 else bank * 0x4000 + addr - 0x4000
    assert at is not None, "no PartsStep in the .sym"
    data = bytearray(open(rom, "rb").read())
    data[at] = 0xC9
    base = os.path.splitext(rom)[0]
    out = base + "-nostream.gb"
    open(out, "wb").write(data)
    for ext in (".sym", ".map", ".layout.json"):
        shutil.copy(base + ext, base + "-nostream" + ext)
    return out


def frames_of(rom, session, count, keys):
    r = rom_ticks.gbcli(rom, session, "run", "--frames", str(count), "--frame-budget", "--keys", keys)
    return r["frame_budget"]["frames"]


def report(label, frames, windows):
    """Prints the lagging ticks; a tick's cost is the active time of its frames."""
    spans = rom_ticks.tick_spans(frames, 0)
    lagging = [f["frame"] for f in frames if f["lag"] and not f["lcd_off"]]
    print("  %s: %d lag frames" % (label, len(lagging)))
    for n in lagging:
        where = next((w for w, lo, hi in reversed(windows) if lo <= n < hi), "?")
        span = next(((c, at, k) for c, at, k in spans if at <= n < at + k), (0, n, 0))
        print("    frame %5d  %-18s tick %6d M over %d frames from %d" % (n, where, span[0], span[2], span[1]))


def sweep(rom):
    session = "ml" + uuid.uuid4().hex[:8]
    rom_ticks.boot(rom, session, "--frames", "120")
    keys = " ".join("%s@%d -%s@%d" % (k, at, k, at + 3) for _, k, at in SWEEP)
    frames = frames_of(rom, session, SWEEP[-1][2] + WINDOW, keys)
    first = frames[0]["frame"]
    windows = [(w, first + at, first + (SWEEP[i + 1][2] if i + 1 < len(SWEEP) else at + WINDOW))
               for i, (w, _, at) in enumerate(SWEEP)]
    report("sweep", frames, windows)


def profile(rom, frame, top):
    """The routines of the sweep's tick that starts at `frame`, over two frames."""
    session = "mp" + uuid.uuid4().hex[:8]
    rom_ticks.boot(rom, session, "--frames", "120")
    run = frame - 120
    keys = " ".join("%s@%d -%s@%d" % (k, at, k, at + 3) for _, k, at in SWEEP if at + 3 < run)
    rom_ticks.gbcli(rom, session, "run", "--frames", str(run), "--keys", keys)
    r = rom_ticks.gbcli(rom, session, "run", "--frames", "2", "--profile", "--top", str(top))
    secs = rom_ticks.sections(open(os.path.splitext(rom)[0] + ".map").read())

    def where(bank, addr):
        bank = 0 if addr < 0x4000 else bank
        return next((n for b, lo, hi, n in secs if b == bank and lo <= addr <= hi), "?").rsplit("/", 1)[-1]

    print("%-20s %-44s %6s %9s %9s" % ("routine", "declaration", "calls", "own M", "all M"))
    for p in r["profile"]["routines"]:
        print("%-20s %-44s %6d %9d %9d" % (p["name"], where(p["bank"], p["addr"])[-44:], p["calls"],
                                           p["exclusive_t"] / 4, p["inclusive_t"] / 4))


def rows(rom):
    session = "mr" + uuid.uuid4().hex[:8]
    rom_ticks.boot(rom, session, "--frames", "200", "--keys", "SELECT@20 -SELECT@23")
    rom_ticks.gbcli(rom, session, "run", "--frames", "1")
    frames = frames_of(rom, session, 800, ROWS)
    report("row change", frames, [("rows", 0, 10 ** 9)])


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("work")
    ap.add_argument("--ldh", default=os.path.join(HERE, "..", "target", "debug", "ldh"))
    ap.add_argument("--variant", choices=["as-built", "stream-off", "draw-off", "both"])
    ap.add_argument("--profile", type=int, metavar="FRAME", help="profile the as-built sweep's tick at FRAME")
    ap.add_argument("--top", type=int, default=45)
    a = ap.parse_args()
    work = os.path.abspath(a.work)
    plain = build(work, a.ldh, False)
    if a.profile:
        profile(plain, a.profile, a.top)
        return
    quiet = build(work, a.ldh, True)
    variants = {"as-built": plain, "stream-off": stream_off(plain), "draw-off": quiet, "both": stream_off(quiet)}
    for name, rom in variants.items():
        if a.variant in (None, name):
            print(name)
            sweep(rom)
            rows(rom)


if __name__ == "__main__":
    main()
