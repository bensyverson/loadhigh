"""S24: the prototype UI end to end on the ROM: scripted key presses, the screen text and the patch it leaves.

Run: python3 -B -I spikes/s22/ui_check.py

Boots the ROM (its default mode is the UI) and drives it with key scripts. Checks: the first screen's text (decoded from the
shadow map: header, rows, footer); editing by D-pad (a step, B held for a coarse step, clamping at a limit); the three pages and
the values they show; A (the audition: the preview bakes, plays, and the UI comes back, with the preview's header in SRAM and
no late stream slice); START (the full bake, the baked chord plays, the UI comes back with the 8,192-sample slot in SRAM);
and B during a bake (it cancels and the UI comes back). A key is held for 4 frames and released for 4.
Exit 0 when all hold.
"""
import json
import os
import re
import struct
import subprocess
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.abspath(os.path.join(HERE, "..", ".."))
GB = os.environ.get("LDH_GBCLI", os.path.join(ROOT, "..", "gbcli", "target-p9", "debug", "gbcli"))
ROM = os.path.join(HERE, "build", "s22.gb")
SAV = os.path.join(ROOT, "local", "s22", "ui.sav")
SRAM_OFFSET = 0x2000
BOOT_FRAMES = 100               # the UI is up well before this


def gb(session: str, *args: str) -> str:
    return subprocess.run([GB, *args, "--session", session], cwd=ROOT, capture_output=True, text=True).stdout


def read(session: str, expr: str) -> int:
    return int(re.search(r"value=(-?\d+)", gb(session, "read", expr)).group(1))


def keys(script: str, start: int = 4) -> str:
    """'DOWN DOWN B+RIGHT' -> a gbcli --keys string (frames counted from the run's start): each press is 4 frames down, 4 up."""
    out, t = [], start
    for step in script.split():
        names = step.split("+")
        for n in names:
            out.append(f"{n}@{t}")
        for n in names:
            out.append(f"-{n}@{t + 4}")
        t += 8
    return " ".join(out), t


def head(title: str, page: int) -> str:
    return f" {title}".ljust(17) + f"{page}/3"


def screen(session: str) -> list[str]:
    """The 18 rows of text the shadow map holds (normal tiles 16..79 and inverse 80..143 decode to ASCII 32..95)."""
    memory = gb(session, "view", "memory", "wShadow", "360")
    data = bytes(int(h, 16) for line in memory.splitlines() if line.startswith("  $") for h in line.split()[1:])
    rows = []
    for r in range(18):
        cells = data[r * 20:(r + 1) * 20]
        rows.append("".join(chr(32 + (t - 16) % 64) if t >= 16 else " " for t in cells).rstrip())
    return rows


def patch_bytes(session: str) -> bytes:
    memory = gb(session, "view", "memory", "wBPatch", "37")
    return bytes(int(h, 16) for line in memory.splitlines() if line.startswith("  $") for h in line.split()[1:])[:37]


def boot(name: str) -> str:
    session = f"s22ui-{name}-{os.getpid()}"
    subprocess.run([GB, "run", ROM, "--session", session, "--from", "boot", "--frames", str(BOOT_FRAMES)], cwd=ROOT, capture_output=True)
    return session


def drive(session: str, script: str, extra: int = 12) -> None:
    k, end = keys(script)
    gb(session, "run", "--frames", str(end + extra), "--keys", k)


def first_write_delay(session: str, script: str, frames: int) -> int:
    """Ticks from the last wave trigger (NR34) in the run to the stream's first wave-RAM write after it."""
    k, _ = keys(script)
    out = gb(session, "run", "--frames", str(frames), "--keys", k, "--audio-log", "--json", "--wall-guard", "900")
    log = json.loads(out)["result"]["audio"]["log"]
    at = max(i for i, e in enumerate(log) if e["addr"] == 0xFF1E)
    return next(e["ticks"] for e in log[at + 1:] if e["addr"] == 0xFF30) - log[at]["ticks"]


def sram_slot(session: str) -> bytes:
    gb(session, "sav", SAV)
    return open(SAV, "rb").read()[SRAM_OFFSET:SRAM_OFFSET + 16]


def main() -> int:
    subprocess.run([GB, "build", HERE], cwd=ROOT, capture_output=True, check=True)
    bad = []

    def expect(label: str, got, want) -> None:
        if got != want:
            bad.append(label)
            print(f"FAIL {label}: got {got!r}, want {want!r}")

    # 1: the first screen
    s = boot("a")
    rows = screen(s)
    expect("header", rows[0], head("SOUND", 1))
    expect("voices row", rows[2], " VOICES    2")
    expect("v1 detune row", rows[6], " V1 DETUNE -6")
    expect("v2 index row", rows[9], " V2 INDEX  45")
    expect("footer", rows[17], " A HEAR START BAKE")

    # 2: editing on the Sound page: LEFT clamps at 1 voice; V1 DIV 1 -> 3 (two steps) -> 7 (B held: coarse 4); V1 DETUNE -6 -> -12 (clamp)
    drive(s, "LEFT LEFT DOWN DOWN RIGHT RIGHT B+RIGHT DOWN DOWN LEFT LEFT LEFT LEFT LEFT LEFT LEFT LEFT")
    expect("voices clamp", read(s, "[wBPatch]"), 1)
    expect("v1 div", read(s, "[wBPatch+2]"), 7)
    expect("v1 detune clamp", read(s, "[wBPatch+4]"), -12 & 255)
    rows = screen(s)
    expect("div row text", rows[4], " V1 DIV    7")
    expect("detune row text", rows[6], " V1 DETUNE -12")

    # 3: the Envelope page (SELECT), then the Chord page: the selector, a coarse sustain step, the root, a note count, an offset
    drive(s, "SELECT RIGHT DOWN DOWN DOWN B+RIGHT SELECT DOWN LEFT DOWN DOWN LEFT")
    expect("page", read(s, "[wUiPage]"), 2)
    expect("env selector", read(s, "[wUiEnv]"), 1)
    expect("v1 idx sustain", read(s, "[wBPatch+16]"), 100 + 25)
    expect("notes count", read(s, "[wBNotes]"), 2)
    expect("note 2 offset", read(s, "[wBOffs+1]"), 3)
    rows = screen(s)
    expect("chord header", rows[0], head("CHORD", 3))
    expect("root row", rows[2], " ROOT      C4")
    expect("notes row", rows[3], " NOTES     2")
    expect("note 2 row", rows[5], " NOTE 2    +3")
    subprocess.run([GB, "sessions", "rm", s], cwd=ROOT, capture_output=True)

    # 4: A: the audition. The preview's slot is in SRAM (LDP1, slice 256, total 304), the UI is back, and no slice was late
    s = boot("b")
    k, end = keys("A")
    gb(s, "run", "--frames", "200", "--keys", k)
    slot = sram_slot(s)
    expect("audition returned", read(s, "[wUiActive]"), 1)
    expect("audition ran", read(s, "[wBakeDone]"), 1)
    expect("audition slot header", (slot[:4], struct.unpack_from("<HHH", slot, 4)), (b"LDP1", (32, 256, 304)))
    expect("audition late slices", read(s, "[wLate]"), 0)
    expect("audition screen back", screen(s)[0], head("SOUND", 1))
    subprocess.run([GB, "sessions", "rm", s], cwd=ROOT, capture_output=True)

    # 5: START: the full bake, the baked chord plays, the UI is back with the 8,192-sample slot
    s = boot("c")
    k, end = keys("START")
    gb(s, "run", "--frames", "1000", "--keys", k, "--wall-guard", "900")
    slot = sram_slot(s)
    expect("bake slot header", (slot[:4], struct.unpack_from("<HHHH", slot, 4)), (b"LDP1", (4800, 8192, 17792, 8192)))
    expect("bake late slices", read(s, "[wLate]"), 0)
    expect("bake screen back", screen(s)[0], head("SOUND", 1))
    subprocess.run([GB, "sessions", "rm", s], cwd=ROOT, capture_output=True)

    # 6: B during the bake cancels it
    s = boot("d")
    k, _ = keys("START")
    gb(s, "run", "--frames", "260", "--keys", k + " B@250 -B@254")
    expect("cancelled", read(s, "[wCancelled]"), 1)
    expect("cancel screen back", screen(s)[0], head("SOUND", 1))
    subprocess.run([GB, "sessions", "rm", s], cwd=ROOT, capture_output=True)

    # 7: an audition leaves the patch as it was (the builder edits the patch it is given), and a second one sounds like the first;
    # with one voice the unused second voice survives a bake too
    sys.path.insert(0, HERE)
    sys.path.insert(0, os.path.join(ROOT, "scripts"))
    import fm_instruments as fm
    import make_data
    import records
    s = boot("e")
    before = patch_bytes(s)
    expect("starting patch", before, records.patch_bytes(fm.stretched(fm.PRESETS["pad"], make_data.STRETCH)))
    k, _ = keys("A")
    gb(s, "run", "--frames", "200", "--keys", k)
    expect("patch after one audition", patch_bytes(s), before)
    # held through the sustain (the contour waits at its first step while A is down, then skips the sustain's remaining steps)
    out = gb(s, "run", "--frames", "260", "--keys", "A@4 -A@120", "--audio-log", "--json")
    import json
    log = json.loads(out)["result"]["audio"]["log"]
    got = [e["value"] for e in log if e["addr"] == 0xFF1C][:128]
    table = list(records.contour(fm.stretched(fm.PRESETS["pad"], make_data.STRETCH).voices[0].amp))
    cad, cg = read(s, "[wCad]"), read(s, "[wCg]")
    want = table[:cad + 1] + table[cg:]
    expect("second audition's envelope", got[:len(want)], want)
    expect("patch after two auditions", patch_bytes(s), before)
    drive(s, "LEFT")                                           # VOICES 2 -> 1
    k, _ = keys("START")
    gb(s, "run", "--frames", "900", "--keys", k, "--wall-guard", "900")
    after = patch_bytes(s)
    expect("patch after a one-voice bake", (after[0], after[1:]), (1, before[1:]))
    subprocess.run([GB, "sessions", "rm", s], cwd=ROOT, capture_output=True)

    # 8: after a full bake, A plays the baked chord (the slot keeps its 8,192 slice); an edit puts A back on the preview
    s = boot("f")
    k, _ = keys("START")
    gb(s, "run", "--frames", "1000", "--keys", k, "--wall-guard", "900")
    expect("baked flag", read(s, "[wUiBaked]"), 1)
    expect("baked note shown", screen(s)[16], " BAKED  A PLAYS IT")
    k, _ = keys("A")
    gb(s, "run", "--frames", "400", "--keys", k, "--wall-guard", "900")
    slot = sram_slot(s)
    expect("A after a bake keeps the bake", struct.unpack_from("<HH", slot, 4), (4800, 8192))
    expect("A after a bake returned", read(s, "[wUiActive]"), 1)
    drive(s, "DOWN RIGHT")
    expect("an edit clears the baked flag", read(s, "[wUiBaked]"), 0)
    expect("baked note gone", screen(s)[16], "")
    k, _ = keys("A")
    gb(s, "run", "--frames", "200", "--keys", k)
    slot = sram_slot(s)
    expect("A after an edit is the preview", struct.unpack_from("<HH", slot, 4), (32, 256))
    subprocess.run([GB, "sessions", "rm", s], cwd=ROOT, capture_output=True)

    # 9: the stream's timer starts the same way every play: a replay's first write is as far from its trigger as the bake's own play's
    # (a DIV reset with the timer still on from the last play can tick it early, which moved every write by 16 T and left the replay silent)
    s = boot("g")
    bake_play = first_write_delay(s, "START", 1500)
    expect("replay 1 starts like the bake's play", first_write_delay(s, "A", 300), bake_play)
    expect("replay 2 starts like the bake's play", first_write_delay(s, "A", 300), bake_play)
    subprocess.run([GB, "sessions", "rm", s], cwd=ROOT, capture_output=True)

    # 10: A held keeps the audition's note at its sustain; letting go plays the release and the UI comes back
    s = boot("h")
    gb(s, "run", "--frames", "220", "--keys", "A@4")
    expect("held: still playing at the sustain", (read(s, "[wContourOn]"), read(s, "[wContourIdx]") == read(s, "[wCad]")), (1, True))
    expect("held: the slices never run out", read(s, "[wSlices]"), 255)
    gb(s, "run", "--frames", "260", "--keys", "-A@10")
    expect("released: the UI is back", (read(s, "[wContourOn]"), read(s, "[wUiActive]"), screen(s)[0]), (0, 1, head("SOUND", 1)))
    expect("released: no late slices", read(s, "[wLate]"), 0)
    subprocess.run([GB, "sessions", "rm", s], cwd=ROOT, capture_output=True)

    # 11: A held on the baked chord loops its sustain; letting go plays the tail and the UI comes back
    s = boot("i")
    k, _ = keys("START")
    gb(s, "run", "--frames", "1000", "--keys", k, "--wall-guard", "900")
    gb(s, "run", "--frames", "300", "--keys", "A@4", "--wall-guard", "900")
    expect("baked held: still playing, the loop kept going", (read(s, "[wContourOn]"), read(s, "[wSlices]")), (2, 255))
    gb(s, "run", "--frames", "400", "--keys", "-A@10", "--wall-guard", "900")
    expect("baked released: the UI is back", (read(s, "[wContourOn]"), screen(s)[0]), (0, head("SOUND", 1)))
    expect("baked released: no late slices", read(s, "[wLate]"), 0)
    subprocess.run([GB, "sessions", "rm", s], cwd=ROOT, capture_output=True)

    print("ok" if not bad else f"FAILED: {bad}")
    return 1 if bad else 0


if __name__ == "__main__":
    sys.exit(main())
