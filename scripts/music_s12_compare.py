"""Compares the music app's band view on the interpreter with spike S12's ROM, by behavior.

Usage:
  python3 -I scripts/music_s12_compare.py [--ldh PATH] [--gbcli PATH] [--work DIR]   (gbcli: env GBCLI, else gbcli built beside the repo)

The app is crates/ldh-interp/tests/it/music_app/music.ldh (design part 05's program); S12 is
spikes/s12/s12-band-view.gb, a hand-written ROM that plays one song (spikes/s12/music_mockup.py's
LEAD, HARM, BASS and DRUM) from power-on with Bun, the harmony, sitting out. The app starts with an
empty song, so its run first plays S12's song in through the creature view while paused, the way
a child would (Start, then per row: A, and for each note the step with left and right, the place
with up and down, A held while right lengthens it), sits the harmony out with B, steps back to
step 1, and presses Start. Then both sides get the same buttons on the same steps:

  step 32 down, 33 A    pick the harmony and bring it in: heard from its next note, step 36
  step 48 B             the harmony sits out again
  step 52 up, 53 B      pick the lead and sit it out
  step 56 A             bring the lead back: heard from its next note, step 58
  step 60 Start         pause; Start again 20 frames later plays on from the start of that step

What is compared is which steps start a note on which voice at what pitch, from the sound
writes: S12's from `gbcli run --audio-log --json`, the app's from `ldh run --trace` (the record's
`sound`). A note start is a trigger whose volume is not silent (the app's `sound.stop` triggers
a silent envelope). The same note is S12's convention: a place is a scale degree in C major above
the row's lowest note, C4 on the pulses and C3 on the wave in S12; the app's rows sit where its
cast puts them at power-on (Froggy C4, Big Miss Amelia C5, Floppy C2; 05 ▸ The cast), so the
harmony sounds an octave above S12's and the bass an octave below, by design (leaf voice). Drums
are told apart by their noise clocks, ranked low to high as the three lanes (kick, snare, hat).

Step timing: both keep a step in 256ths of a frame, 1911 at 120 beats a minute, and carry the
remainder, so neither drifts: both reach step 60 448 frames after step 0. S12 begins step k
ceil(1911k / 256) frames after step 0, its count reset at power-on and at every resume; the app's
steps are read from its trace (`clock.fresh`). std.sequencer's `resume` keeps the remainder of the
step it paused in, so after the play-in's pause the app's steps run 7, 8, 7, … where S12's run
8, 7, 8, …: a step starts up to a frame apart, which is why steps are matched by index.

Exit 0 when every note start matches, 1 when one differs, 2 on a usage or tool error.
"""

import argparse
import json
import math
import os
import subprocess
import sys
import tempfile
from dataclasses import dataclass

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
APP = os.path.join(ROOT, "crates", "ldh-interp", "tests", "it", "music_app", "music.ldh")
ROM = os.path.join(ROOT, "spikes", "s12", "s12-band-view.gb")
STEP = 1911                                  # 256ths of a frame a step, 120 beats a minute
C1 = 32.70319566                             # Hz; sound.pitch's semitone 0

# S12's song, spikes/s12/music_mockup.py: (step, place, length) per row; the drums' place is a lane.
LEAD = [(0, 9, 2), (2, 11, 1), (3, 9, 1), (4, 7, 2), (6, 9, 2), (8, 11, 2), (10, 12, 1), (11, 11, 1), (12, 9, 3)]
HARM = [(0, 4, 4), (4, 5, 4), (8, 6, 4), (12, 4, 4)]
BASS = [(0, 0, 3), (4, 0, 1), (6, 3, 2), (8, 2, 3), (12, 0, 2), (14, 3, 2)]
DRUM = [(s, 0, 1) for s in (0, 6, 8, 14)] + [(s, 1, 1) for s in (4, 12)] + [(s, 2, 1) for s in range(2, 16, 4)]
SONG = [LEAD, HARM, BASS, DRUM]
ROWS = ["lead", "harmony", "bass", "drums"]

# Place 0's semitone above C1 on each row: S12's convention, and the app's cast at power-on.
S12_BASE = [36, 36, 24, None]
APP_BASE = [36, 48, 12, None]
MAJOR = [0, 2, 4, 5, 7, 9, 11]
NAMES = ["C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B"]

TRIGGER = {0xFF14: 0, 0xFF19: 1, 0xFF1E: 2, 0xFF23: 3}
PERIOD_LOW = {0: 0xFF13, 1: 0xFF18, 2: 0xFF1D}
VOLUME = {0: 0xFF12, 1: 0xFF17, 2: 0xFF1C, 3: 0xFF21}

# The buttons both sides get, on the step they fall in (a press lands 2 frames into it).
SCENARIO = [(32, "DOWN"), (33, "A"), (48, "B"), (52, "UP"), (53, "B"), (56, "A"), (60, "START")]
PAUSE_STEP = 60
RESUME_AFTER = 20                            # frames from the pause's press to the resume's


def semitone(period, wave):
    """A period's semitone above C1; the wave voice sounds an octave below a pulse at one period."""
    hz = (65536 if wave else 131072) / (2048 - period)
    return round(12 * math.log2(hz / C1))


def noise_hz(nr43):
    """The noise voice's clock for an NR43 value: 524288 / r / 2^(s+1), r 0 counting as 0.5."""
    r = nr43 & 7
    return int(524288 / (r if r else 0.5) / 2 ** ((nr43 >> 4) + 1))


def silent(voice, regs):
    """Whether a trigger now starts nothing: a level-0 envelope that holds, or the wave at 0%."""
    v = regs.get(VOLUME[voice], 0)
    if voice == 2:
        return (v >> 5) & 3 == 0
    return v >> 4 == 0 and v & 7 == 0


def starts(writes):
    """The note starts in (time, addr, value) writes: (time, voice, semitone or noise clock)."""
    regs, out = {}, []
    for time, addr, value in writes:
        regs[addr] = value
        voice = TRIGGER.get(addr)
        if voice is None or not value & 0x80 or silent(voice, regs):
            continue
        if voice == 3:
            out.append((time, 3, noise_hz(regs.get(0xFF22, 0))))
        else:
            period = regs.get(PERIOD_LOW[voice], 0) | (value & 7) << 8
            out.append((time, voice, semitone(period, wave=voice == 2)))
    return out


def lanes(clocks):
    """The drums' noise clocks ranked low to high: kick 0, snare 1, hat 2."""
    return {hz: i for i, hz in enumerate(sorted(set(clocks)))}


def step_frame(k):
    """Frames from S12's step 0 to its step k: a step begins on the frame after its count passes."""
    return -(-k * STEP // 256)


def name(semi):
    return f"{NAMES[semi % 12]}{semi // 12 + 1}"


@dataclass(frozen=True)
class Cursor:
    """Where the play-in stands: the next free tick, the clock's step, the creature view's place."""
    tick: int
    step: int
    place: int


def press(key, t):
    return [f"{key}@{t}", f"-{key}@{t + 1}"]


def play_note(cur, step, place, length):
    """Keys that move to `step` and `place`, tap A, hold it while right lengthens the note, let go."""
    keys, t = [], cur.tick
    for key, n in (("RIGHT", step - cur.step), ("LEFT", cur.step - step),
                   ("UP", place - cur.place), ("DOWN", cur.place - place)):
        for _ in range(max(n, 0)):
            keys += press(key, t)
            t += 2
    keys.append(f"A@{t}")
    t += 2
    for _ in range(length - 1):
        keys += press("RIGHT", t)
        t += 2
    if length > 1:
        t += 2                               # `hold` reads the new step a tick after the press
    keys.append(f"-A@{t}")
    return keys, Cursor(tick=t + 2, step=step + length - 1, place=place)


def app_prelude():
    """The app's keys up to Start at step 1 with S12's song played in, and that Start's tick."""
    keys = press("START", 2)
    cur = Cursor(tick=4, step=0, place=7)
    for row, notes in enumerate(SONG):
        t = cur.tick
        if row:
            keys += press("DOWN", t)
            t += 2
        keys += press("A", t)                # open the creature view
        cur = Cursor(t + 2, cur.step, cur.place)
        for step, place, length in notes:
            more, cur = play_note(cur, step, place, length)
            keys += more
        keys += press("SELECT", cur.tick)    # back to the band view
        cur = Cursor(cur.tick + 2, cur.step, cur.place)
    t = cur.tick
    for key in ("UP", "UP", "B", "UP"):      # the harmony sits out, as Bun does; the lead picked
        keys += press(key, t)
        t += 2
    for _ in range(cur.step):
        keys += press("LEFT", t)
        t += 2
    keys += press("START", t)
    return keys, t


def run_app(ldh, work, keys, ticks):
    """The app's sound writes as (logic tick, addr, value) and its step starts as (tick, step)."""
    kf, tf = os.path.join(work, "app.keys"), os.path.join(work, "app.jsonl")
    with open(kf, "w") as f:
        f.write("\n".join(keys) + "\n")
    subprocess.run([ldh, "run", APP, "--logic-ticks", str(ticks), "--keys-file", kf, "--trace", tf],
                   check=True, stdout=subprocess.DEVNULL)
    writes, fresh = [], []
    with open(tf) as f:
        for line in f:
            r = json.loads(line)
            t = r["tick"] - 1                # a record follows its tick
            writes += [(t, a, v) for a, v in r.get("sound") or []]
            if r["vars"]["clock.fresh"]:
                fresh.append(t)
    return writes, fresh


def run_s12(gbcli, work, session, keys, frames):
    """S12's sound writes as (frame, addr, value)."""
    cmd = [gbcli, "run", ROM, "--session", session, "--from", "boot", "--frames", str(frames), "--audio-log",
           "--json", "--dir", work]
    if keys:
        cmd += ["--keys", " ".join(keys)]
    out = subprocess.run(cmd, check=True, capture_output=True, text=True).stdout
    log = json.loads(out)["result"]["audio"]["log"]
    return [(e["frame"], e["addr"], e["value"]) for e in log]


def by_step(notes, step_starts, base):
    """Note starts as {(step, row): place or lane}, each on the step it begins; `step_starts` is
    each step's first frame. A note start between two steps is a stray."""
    frame_of = {t: k for k, t in enumerate(step_starts)}
    drums = lanes([p for _, v, p in notes if v == 3])
    out, stray = {}, []
    for t, voice, pitch in notes:
        if not step_starts[0] <= t <= step_starts[-1]:
            continue
        k = frame_of.get(t)
        if k is None:
            stray.append((t - step_starts[0], voice, pitch))
            continue
        out[(k, voice)] = drums[pitch] if voice == 3 else pitch - base[voice]
    return out, stray


def degree(offset):
    """A semitone offset above place 0 in C major as its place, or None off the scale."""
    octave, semi = divmod(offset, 12)
    return octave * 7 + MAJOR.index(semi) if semi in MAJOR else None


def expected(steps, muted_spans):
    """S12's song as written: {(step, row): place}, less the steps a row sits out."""
    out = {}
    for row, notes in enumerate(SONG):
        for k in range(steps):
            if any(a <= k < b for r, a, b in muted_spans if r == row):
                continue
            for st, place, _ in notes:
                if st == k % 16:
                    out[(k, row)] = place
    return out


def bar_steps(places, steps):
    """The bar steps a run of `steps` steps could begin on, by the notes it plays: each offset
    whose song as written ({(step, row): place}, over the rows heard) gives exactly `places`."""
    rows = {r for (_, r) in places}
    out = []
    for o in range(16):
        song = expected(o + steps, [])
        if {(k - o, r): v for (k, r), v in song.items() if k >= o and r in rows} == places:
            out.append(o)
    return out


def show(title, s12, app, steps, base_s12, base_app):
    print(title)
    print("  step  " + "  ".join(f"{r:>17}" for r in ROWS))
    for k in range(steps):
        cells = []
        for row in range(4):
            a, b = s12.get((k, row)), app.get((k, row))
            if a is None and b is None:
                cells.append(f"{'':>17}")
                continue
            if row == 3:
                txt = f"{'-' if a is None else a} | {'-' if b is None else b}"
            else:
                txt = (f"{'-' if a is None else name(a + base_s12[row])} | "
                       f"{'-' if b is None else name(b + base_app[row])}")
            cells.append(f"{txt:>17}")
        print(f"  {k:>4}  " + "  ".join(cells))


def sibling_gbcli():
    """gbcli built beside the repo, looked for from each folder above, so a worktree finds it too."""
    at = ROOT
    while os.path.dirname(at) != at:
        path = os.path.join(os.path.dirname(at), "gbcli", "target", "debug", "gbcli")
        if os.access(path, os.X_OK):
            return path
        at = os.path.dirname(at)
    return "gbcli"


def main(argv):
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--ldh", default=os.path.join(ROOT, "target", "debug", "ldh"))
    ap.add_argument("--gbcli", default=os.environ.get("GBCLI", sibling_gbcli()))
    ap.add_argument("--work")
    args = ap.parse_args(argv)
    for tool in (args.ldh, args.gbcli):
        if not os.access(tool, os.X_OK):
            print(f"not found: {tool}", file=sys.stderr)
            return 2
    if args.work:
        os.makedirs(args.work, exist_ok=True)
        return compare(args, args.work)
    with tempfile.TemporaryDirectory(prefix="music-s12-") as work:
        return compare(args, work)


def compare(args, work):
    """Runs both sides in `work` (the gbcli session, the key file, the trace) and prints the comparison."""
    # Where each side's steps fall with no button pressed: the app's from its trace, S12's by
    # its count from its first note (checked below against every note it starts).
    total, after = PAUSE_STEP + 1, 16
    keys, resume = app_prelude()
    _, fresh = run_app(args.ldh, work, keys, resume + step_frame(total + 2))
    app_steps = [t for t in fresh if t >= resume][:total]
    f0 = starts(run_s12(args.gbcli, work, "s12", [], 40))[0][0]
    s12_steps = [f0 + step_frame(k) for k in range(total)]

    # The same buttons on the same steps; S12 holds each two frames, as its finding's KEYS do.
    app_keys, s12_keys = list(keys), []
    for k, key in SCENARIO:
        app_keys += press(key, app_steps[k] + 2)
        s12_keys += [f"{key}@{s12_steps[k] + 2}", f"-{key}@{s12_steps[k] + 4}"]
    pause_app, pause_s12 = app_steps[PAUSE_STEP] + 2, s12_steps[PAUSE_STEP] + 2
    app_keys += press("START", pause_app + RESUME_AFTER)
    s12_keys += [f"START@{pause_s12 + RESUME_AFTER}", f"-START@{pause_s12 + RESUME_AFTER + 2}"]
    span = RESUME_AFTER + step_frame(after + 1)
    writes, fresh = run_app(args.ldh, work, app_keys, pause_app + span)
    app_notes = starts(writes)
    s12_notes = starts(run_s12(args.gbcli, work, "s12", s12_keys, pause_s12 + span))

    # Before the pause, from step 0; after it, from the step the resume begins.
    a1, a_stray = by_step([n for n in app_notes if n[0] < pause_app], app_steps, APP_BASE)
    s1, s_stray = by_step([n for n in s12_notes if n[0] < pause_s12], s12_steps, S12_BASE)
    resumed = pause_app + RESUME_AFTER
    app_steps2 = [t for t in fresh if t >= resumed][:after]
    r_s12 = next(t for t, _, _ in s12_notes if t >= pause_s12 + RESUME_AFTER)
    s12_steps2 = [r_s12 + step_frame(k) for k in range(after)]
    a2, a2_stray = by_step([n for n in app_notes if n[0] >= resumed], app_steps2, APP_BASE)
    s2, s2_stray = by_step([n for n in s12_notes if n[0] >= r_s12], s12_steps2, S12_BASE)

    # The places: semitone offsets turned back into scale degrees, drums left as lanes.
    def places(d):
        return {key: (v if key[1] == 3 else degree(v)) for key, v in d.items()}

    muted = [(1, 0, 36), (1, 49, total), (0, 53, 58)]   # Bun out, heard from 36, out after 48; the lead 53 to 57
    want = expected(total, muted)
    ok = True
    for label, s12, app in (("before the pause", s1, a1),):
        show(f"The first two bars, S12 | app ({label}):", s12, app, 32, S12_BASE, APP_BASE)
    for label, s12, app, steps in (("to the pause", s1, a1, total), ("after Start", s2, a2, after)):
        ps, pa = places(s12), places(app)
        diff = sorted(set(ps.items()) ^ set(pa.items()))
        print(f"{label}: S12 {len(ps)} note starts, the app {len(pa)}; "
              f"{'the same steps, rows and places' if not diff else f'{len(diff)} differ'}")
        for d in diff[:20]:
            side = "S12 only" if d in ps.items() else "app only"
            print(f"  {side}: step {d[0][0]} {ROWS[d[0][1]]} place {d[1]}")
        ok &= not diff
    sw = places(s1)
    if sw != want:
        ok = False
        print(f"S12's run is not its song as written with those buttons: {len(set(sw.items()) ^ set(want.items()))} differ")
    def resumed(d):
        found = bar_steps(places(d), after)
        return str(found[0]) if len(found) == 1 else f"unknown (could be {found})"
    print(f"after Start: S12 plays bar step {resumed(s2)} first, the app bar step {resumed(a2)}")
    for label, stray in (("app", a_stray + a2_stray), ("S12", s_stray + s2_stray)):
        if stray:
            ok = False
            print(f"{label}: {len(stray)} note starts off the step grid, e.g. {stray[:3]}")
    app_len = [b - a for a, b in zip(app_steps, app_steps[1:17])]
    s12_len = [b - a for a, b in zip(s12_steps, s12_steps[1:17])]
    print(f"step lengths over the first bar, in frames: S12 {s12_len}, the app {app_len}")
    print(f"step 0 to step {PAUSE_STEP}: S12 {s12_steps[-1] - s12_steps[0]} frames, "
          f"the app {app_steps[-1] - app_steps[0]} ticks (1911 x {PAUSE_STEP} / 256 = {STEP * PAUSE_STEP / 256:.2f})")
    print("PASS" if ok else "FAIL")
    return 0 if ok else 1


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
