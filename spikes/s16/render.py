"""Builds spike S16's ROM, runs it on gbcli's DMG, and prints the three facts.

Run: python3 -B -I spikes/s16/render.py [OUT_DIR]

OUT_DIR (default /Users/ben/git/loadhigh/local/s16-wave-heal, gitignored)
gets heal.wav and control.wav (the scene, raw as gbcli renders it, with the
high-pass filter off), heal-hp.wav and control-hp.wav (after
scripts/wav_highpass.py), and report.txt, the text printed here. The ROM is
copied to spikes/s16/s16-heal.gb. gbcli is $GBCLI or ../gbcli's debug build.

The ROM (heal/src/main.asm) runs its parts with interrupts off, so a run is
the same to the cycle every time. Parts 1 and 2 run once to a checkpoint at
the scene's start; the scene is then rendered twice from it, once as built
(the heal) and once with HealFlag patched to 0 (the control, which sends
the same writes to WRAM in the same time). Part 4 then runs three times
from a checkpoint at its start: as built (the length stop), with StopFlag
patched to 0 (the volume-0 stop) and with MuteFlag patched to 1 (the next
note's first sample muted), into stop-length.wav, stop-volume.wav and
stop-muted.wav and their -hp copies.
"""

import json
import os
import shutil
import subprocess
import sys
import wave
from array import array
from pathlib import Path

HERE = Path(__file__).resolve().parent
PROJECT = HERE / "heal"
ROM = PROJECT / "build" / "heal.gb"
REPO = HERE.parent.parent
GBCLI = os.environ.get("GBCLI", str(REPO.parents[0] / "gbcli" / "target" / "debug" / "gbcli"))
if not Path(GBCLI).exists():  # in a worktree, ../gbcli is beside the main checkout
    GBCLI = "/Users/ben/git/gbcli/target/debug/gbcli"
DEFAULT_OUT = Path("/Users/ben/git/loadhigh/local/s16-wave-heal")
RATE = 32768
TICKS_PER_SAMPLE = 2**23 // RATE  # gbcli's audio log and stop count 2^23 Hz ticks

RECS, REC = 48, 20
PATTERN = bytes.fromhex("0123456789abcdeffedcba9876543210")
NR30, NR31, NR32, NR34, WAVE0 = 0xFF1A, 0xFF1B, 0xFF1C, 0xFF1E, 0xFF30

lines: list[str] = []


def say(text: str = "") -> None:
    print(text)
    lines.append(text)


def gbcli(*args: str) -> dict:
    out = subprocess.run(
        [GBCLI, *args, "--json", "--dir", str(PROJECT)],
        cwd=PROJECT, capture_output=True, text=True, check=False,
    )
    if out.returncode != 0:
        sys.exit(f"gbcli {' '.join(args)} failed:\n{out.stdout}\n{out.stderr}")
    return json.loads(out.stdout)


def memory(session: str, sym: str, length: int) -> bytes:
    path = PROJECT / "build" / f"{sym}.bin"
    gbcli("view", "memory", sym, str(length), "--session", session, "--out", str(path))
    return path.read_bytes()


def byte(session: str, sym: str) -> int:
    return memory(session, sym, 1)[0]


def hexs(b: bytes) -> str:
    return " ".join(f"{x:02X}" for x in b)


def records(session: str, sym: str, hits: int) -> list[tuple[int, int, int, bytes]]:
    raw = memory(session, sym, RECS * REC)
    out = []
    for i in range(min(hits, RECS)):
        r = raw[i * REC:(i + 1) * REC]
        out.append((r[0], r[1], r[2] | r[3] << 8, r[4:20]))
    return out


def fact1(session: str) -> None:
    say("== Fact 1: a strike over a sounding wave note changes wave RAM (DMG-B)")
    say(f"pattern loaded before each trial: {hexs(PATTERN)}")
    for name, sym, hits_sym, period, vol in (("even", "wRec0", "wHits0", 1792, "full"),
                                             ("odd", "wRec1", "wHits1", 1793, "full"),
                                             ("even", "wRec2", "wHits2", 1792, "0")):
        hits = int.from_bytes(memory(session, hits_sym, 2), "little")
        say(f"period {period} (timer {2048 - period} APU cycles, {name}), volume {vol}: "
            f"{hits} of 4096 trials changed wave RAM")
        by_bytes: dict[int, int] = {}
        for n, d, mask, got in records(session, sym, hits):
            changed = [i for i in range(16) if mask >> i & 1]
            # the record's own check: the mask is the bytes that differ
            assert changed == [i for i in range(16) if got[i] != PATTERN[i]], (n, d)
            by_bytes[len(changed)] = by_bytes.get(len(changed), 0) + 1
            say(f"  n={n:2d} d={d:3d} bytes changed {changed}: {hexs(got[:4])} ...")
        say(f"  bytes changed per hit: {dict(sorted(by_bytes.items()))}")
    cum = memory(session, "wCum", 16)
    say(f"4096 strikes in a row over one note, then read: {hexs(cum)}")
    say(f"  bytes changed: {[i for i in range(16) if cum[i] != PATTERN[i]]}")


def fact2(session: str) -> None:
    say()
    say("== Fact 2: wave RAM written while the voice is idle by its length, DAC on")
    l52a, l52b, l30b = byte(session, "wL52a"), byte(session, "wL52b"), byte(session, "wL30b")
    poll = int.from_bytes(memory(session, "wPoll", 2), "little")
    say(f"NR52 just after the strike ${l52a:02X} (wave bit {l52a >> 2 & 1}); "
        f"after {poll} polls ${l52b:02X} (wave bit {l52b >> 2 & 1})")
    say(f"NR30 then ${l30b:02X} (DAC bit {l30b >> 7})")
    before, after = memory(session, "wBefore", 16), memory(session, "wAfter", 16)
    other = bytes(x ^ 0xFF for x in PATTERN)
    say(f"read before writing: {hexs(before)}")
    say(f"wrote:               {hexs(other)}")
    say(f"read after:          {hexs(after)}  ({'all 16 landed' if after == other else 'NOT all landed'})")
    l52c, l30c = byte(session, "wL52c"), byte(session, "wL30c")
    say(f"NR52 after the writes ${l52c:02X}, NR30 ${l30c:02X}")
    s52a, s52b, s30b = byte(session, "wS52a"), byte(session, "wS52b"), byte(session, "wS30b")
    spoll = int.from_bytes(memory(session, "wSPoll", 2), "little")
    say(f"a sounding note (NR52 ${s52a:02X}) given length 1 without a strike: idle after {spoll} polls "
        f"(at most {spoll * 14} M-cycles, {spoll * 14 / 1048576 * 1000:.2f} ms): NR52 ${s52b:02X}, NR30 ${s30b:02X}")


def read_wav(path: Path) -> list[int]:
    with wave.open(str(path), "rb") as w:
        assert w.getsampwidth() == 2 and w.getframerate() == RATE, path
        a = array("h", w.readframes(w.getnframes()))
        ch = w.getnchannels()
    if sys.byteorder == "big":
        a.byteswap()
    return list(a[0::ch])  # left; the voice is panned to both sides alike


def highpass(src: Path, dst: Path) -> list[int]:
    subprocess.run([sys.executable, "-B", "-I", str(REPO / "scripts" / "wav_highpass.py"), str(src), str(dst)],
                   check=True)
    return read_wav(dst)


def jump(x: list[int], at: int, before: int = 64, after: int = 64) -> int:
    """The largest sample-to-sample change in a window round `at`."""
    lo, hi = max(1, at - before), min(len(x), at + after)
    return max(abs(x[i] - x[i - 1]) for i in range(lo, hi))


def fact3(session: str, out: Path) -> None:
    say()
    say("== Fact 3: the rewrite makes no step in the output")
    runs = {}
    healed = {}
    for name, patch in (("heal", []), ("control", ["--patch", "HealFlag=00"])):
        keep = ["--checkpoint", "stops"] if name == "heal" else []
        res = gbcli("run", "--session", session, "--at", "scene", "--until", "[wPart] == 4", "--frames", "900",
                    *patch, *keep, "--audio-log", "--wav", str(out / f"{name}.wav"))["result"]
        start = res["stop"]["time"]["ticks"] - res["stop"]["budget"]["ticks"]  # the WAV's first sample
        runs[name] = [dict(w, sample=(w["ticks"] - start) // TICKS_PER_SAMPLE) for w in res["audio"]["log"]]
        healed[name] = memory(session, "wSceneHealed", 16)
    corrupt = memory(session, "wSceneCorrupt", 16)
    say(f"scene's wave RAM when idle (both): {hexs(corrupt)}")
    say(f"after the heal's rewrite:          {hexs(healed['heal'])}"
        f" ({'the pattern' if healed['heal'] == PATTERN else 'NOT the pattern'})")
    say(f"after the control's WRAM writes:   {hexs(healed['control'])}")
    rest = byte(session, "wRest52")
    say(f"NR52 after a sounding note's volume was set to 0 (std.sequencer's stop): ${rest:02X} "
        f"(wave bit {rest >> 2 & 1}: {'still active' if rest & 4 else 'idle'})")
    log = runs["heal"]

    def at(pred) -> int:
        return next(w["sample"] for w in log if pred(w))

    strikes = [w["sample"] for w in log if w["addr"] == NR34 and w["value"] & 0x80]
    length_on = at(lambda w: w["addr"] == NR34 and w["value"] == 0x47)
    rewrites = [w for w in log if WAVE0 <= w["addr"] <= WAVE0 + 15 and w["sample"] > length_on]
    rw0, rw1 = rewrites[0]["sample"], rewrites[-1]["sample"]
    stop = at(lambda w: w["addr"] == NR32 and w["value"] == 0 and w["sample"] > strikes[2])
    len_stop = at(lambda w: w["addr"] == NR34 and w["value"] == 0x47 and w["sample"] > strikes[-1])
    ctl_wave = [w for w in runs["control"] if WAVE0 <= w["addr"] <= WAVE0 + 15
                and w["sample"] > length_on]
    say(f"heal's 16 wave RAM writes after the note: {len(rewrites)}, effect {sorted({w['effect'] for w in rewrites})}, "
        f"samples {rw0}-{rw1}; the control's: {len(ctl_wave)}")
    say(f"strikes at samples {strikes}; length set at {length_on}; volume 0 at {stop}; length 1 at {len_stop}")

    raw = {k: read_wav(out / f"{k}.wav") for k in runs}
    hp = {k: highpass(out / f"{k}.wav", out / f"{k}-hp.wav") for k in runs}
    n = min(len(raw["heal"]), len(raw["control"]))
    for kind, sig in (("raw", raw), ("high-passed", hp)):
        diff = [i for i in range(n) if sig["heal"][i] != sig["control"][i]]
        first = diff[0] if diff else None
        say(f"{kind}: heal and control differ at {len(diff)} of {n} samples; first at {first}"
            + (f" ({(first - rw0) / RATE * 1000:+.2f} ms from the rewrite, "
               f"{(first - strikes[2]) / RATE * 1000:+.2f} ms from the second note's strike)" if diff else ""))
    # the idle stretch: the note ends by length some time after `length_on`
    r = raw["heal"]
    end = next(i for i in range(length_on, rw0) if len(set(r[i:i + 1000])) == 1)
    say(f"the note's sound ends (raw output flat for 1,000 samples from) at sample {end}, "
        f"{(end - length_on) / RATE * 1000:.1f} ms after the length was set (8/256 s = 31.2 ms)")
    later = [i for i in range(end + 1, rw0) if r[i] != r[i - 1]]
    say(f"raw changes between that and the rewrite: {[(i, r[i - 1], r[i]) for i in later]}")
    x = hp["heal"]
    say("high-passed: largest sample-to-sample change, and largest |level|, within 2 ms after each event:")

    def row(label: str, a: int, b: int | None = None, sig: list[int] = x) -> None:
        b = a if b is None else b
        win = sig[a:b + 64]
        step = max(abs(sig[i] - sig[i - 1]) for i in range(a, b + 64))
        say(f"  {label:44s} step {step:5d}  level {max(abs(v) for v in win):5d}")

    row("the note sounding (mid-note), for scale", (strikes[1] + length_on) // 2)
    row(f"the length ending the note ({end})", end - 1)
    row(f"the heal's rewrite ({rw0}-{rw1})", rw0, rw1)
    row(f"the control at the same samples", rw0, rw1, hp["control"])
    row(f"the second note's strike from idle ({strikes[2]})", strikes[2])
    row(f"the stop by volume 0 ({stop})", stop)
    row(f"the third note's strike, over the silent one ({strikes[-1]})", strikes[-1])
    row(f"the stop by length 1 ({len_stop})", len_stop)
    say(f"  raw level after the stop by volume 0: {sorted(set(r[stop + 200:strikes[-1]]))}; "
        f"after the stop by length 1: {sorted(set(r[len_stop + 400:]))}")
    quiet = x[rw0 - 256:rw1 + 256]
    say(f"  idle level round the rewrite, high-passed: min {min(quiet)} max {max(quiet)}")
    raw_level = sorted(set(raw["heal"][rw0 - 256:rw1 + 256]))
    say(f"  raw (unfiltered) levels there: {raw_level}")


TRIALS, READS, READ_GAP = 32, 40, 461  # part 4; M-cycles between NR52 reads, counted by hand


def stops(session: str, out: Path) -> None:
    """Part 4: question 477 (a)'s stop (volume 0, then a length of 1/256 s)
    against the volume-0 stop, at the same 32 phases to the cycle."""
    say()
    say("== Part 4 (added 2026-11-14): the stop by volume 0 against volume 0 plus a length of 1/256 s")
    sig, reads, at, strikes = {}, {}, {}, {}
    for name, patch in (("length", []), ("volume", ["--patch", "StopFlag=00"]),
                        ("muted", ["--patch", "MuteFlag=01"])):
        res = gbcli("run", "--session", session, "--at", "stops", "--until", "[wDone] == 1", "--frames", "1500",
                    *patch, "--audio-log", "--wav", str(out / f"stop-{name}.wav"))["result"]
        start = res["stop"]["time"]["ticks"] - res["stop"]["budget"]["ticks"]
        log = [dict(w, sample=(w["ticks"] - start) // TICKS_PER_SAMPLE) for w in res["audio"]["log"]]
        # the stops: volume 0 not followed at once by a strike (MuteFlag's muted strike is)
        at[name] = [w["sample"] for w, nxt in zip(log, log[1:] + [{}]) if w["addr"] == NR32 and w["value"] == 0
                    and (nxt.get("addr"), nxt.get("value")) != (NR34, 0x87)]
        # each trial's second strike: the first NR34 strike after its stop
        hits = [w["sample"] for w in log if w["addr"] == NR34 and w["value"] == 0x87]
        strikes[name] = [next(h for h in hits if h > s0) for s0 in at[name]]
        reads[name] = memory(session, "wStopReads", TRIALS * READS)
        lens = [w for w in log if (w["addr"], w["value"]) in ((NR31, 0xFF), (NR34, 0x47))]
        say(f"{name}: {len(at[name])} stops (NR32 0) at samples {at[name][0]}..{at[name][-1]}; "
            f"length-stop writes (NR31 $FF, NR34 $47) in the log: {len(lens)}")
        raw = read_wav(out / f"stop-{name}.wav")
        sig[name] = (raw, highpass(out / f"stop-{name}.wav", out / f"stop-{name}-hp.wav"))
    assert at["length"] == at["volume"] and len(at["length"]) == TRIALS, "the two runs must stop at the same samples"
    say(f"the two runs stop at the same {TRIALS} samples; NR52 read every {READ_GAP} M-cycles "
        f"({READ_GAP / 1048576 * 1000:.3f} ms) from just after the stop, {READS} reads "
        f"({READS * READ_GAP / 1048576 * 1000:.1f} ms; a frame is 16.74 ms)")
    two_ms, tick = 64, 600  # samples: 2 ms, and 18.3 ms (past a frame and the length's 3.9 ms)

    def measure(x: list[int], a: int, n: int) -> tuple[int, int]:
        return max(abs(x[i] - x[i - 1]) for i in range(a, a + n)), max(abs(v) for v in x[a:a + n])

    say("per trial, high-passed: step/level within 2 ms of the stop, then within 18.3 ms; "
        "max |length - volume| over 18.3 ms (and over the 256 samples before); NR52's wave bit clear from read")
    rows = []
    for k, s0 in enumerate(at["length"]):
        lh, vh = sig["length"][1], sig["volume"][1]
        l2, v2 = measure(lh, s0, two_ms), measure(vh, s0, two_ms)
        lt, vt = measure(lh, s0, tick), measure(vh, s0, tick)
        diff = max(abs(lh[i] - vh[i]) for i in range(s0, s0 + tick))
        pre = max(abs(lh[i] - vh[i]) for i in range(s0 - 256, s0))
        r_l = reads["length"][k * READS:(k + 1) * READS]
        r_v = reads["volume"][k * READS:(k + 1) * READS]
        idle_l = next((i for i, b in enumerate(r_l) if not b & 4), None)
        idle_v = next((i for i, b in enumerate(r_v) if not b & 4), None)
        stays = idle_l is not None and all(not b & 4 for b in r_l[idle_l:])
        rows.append((l2, v2, lt, vt, diff, pre, idle_l, idle_v, stays))
        say(f"  k={k:2d} at {s0:6d}: length {l2[0]:5d}/{l2[1]:5d} then {lt[0]:5d}/{lt[1]:5d}; "
            f"volume {v2[0]:5d}/{v2[1]:5d} then {vt[0]:5d}/{vt[1]:5d}; diff {diff:4d} ({pre}); "
            f"idle from read {idle_l} (length), {idle_v} (volume)")
    for label, (w, j) in (("step, 2 ms", (0, 0)), ("level, 2 ms", (0, 1)), ("step, 18.3 ms", (2, 0)),
                          ("level, 18.3 ms", (2, 1))):
        lv = [r[w][j] for r in rows]
        vv = [r[w + 1][j] for r in rows]
        say(f"  {label:15s} length: max {max(lv):5d} median {sorted(lv)[len(lv) // 2]:5d}; "
            f"volume: max {max(vv):5d} median {sorted(vv)[len(vv) // 2]:5d}; "
            f"length larger in {sum(a > b for a, b in zip(lv, vv))} of {TRIALS}, "
            f"equal in {sum(a == b for a, b in zip(lv, vv))}")
    say(f"  max |length - volume| after a stop, high-passed: {max(r[4] for r in rows)}; "
        f"in the 256 samples before a stop: {max(r[5] for r in rows)}")
    for i, kind in enumerate(("raw", "high-passed")):
        a, b = sig["length"][i], sig["volume"][i]
        first = next((j for j in range(min(len(a), len(b))) if a[j] != b[j]), None)
        after = [s for s in strikes["length"] if first is not None and s <= first]
        say(f"  {kind}: the two runs first differ at sample {first}, "
            f"{(first - after[-1]) if after else None} samples after the next note's strike at {after[-1] if after else None}")
    say("  the next note, struck 8 frames after the stop with no DAC switch: high-passed step/level within 2 ms")
    nxt = []
    for k in range(TRIALS):
        sl, sv = strikes["length"][k], strikes["volume"][k]
        lh, vh = sig["length"][1], sig["volume"][1]
        nxt.append((measure(lh, sl, two_ms), measure(vh, sv, two_ms)))
        nxt[-1] += (measure(sig["muted"][1], strikes["muted"][k], two_ms),)
    for label, j in (("step", 0), ("level", 1)):
        lv = [r[0][j] for r in nxt]
        vv = [r[1][j] for r in nxt]
        mv = [r[2][j] for r in nxt]
        say(f"  {label:6s} from idle (length stop): max {max(lv):5d} median {sorted(lv)[TRIALS // 2]:5d}; "
            f"over the silent voice (volume stop): max {max(vv):5d} median {sorted(vv)[TRIALS // 2]:5d}; "
            f"from idle larger in {sum(a > b for a, b in zip(lv, vv))} of {TRIALS}, "
            f"largest ratio {max(a / b for a, b in zip(lv, vv)):.2f}, smallest {min(a / b for a, b in zip(lv, vv)):.2f}")
        say(f"  {label:6s} from idle, struck at volume 0 and raised after the first sample: max {max(mv):5d} "
            f"median {sorted(mv)[TRIALS // 2]:5d}; larger than over the silent voice in "
            f"{sum(a > b for a, b in zip(mv, vv))} of {TRIALS}")
    say(f"  by trial (step from idle, over silent, from idle muted): {[(r[0][0], r[1][0], r[2][0]) for r in nxt]}")
    assert strikes["muted"] == strikes["length"] == strikes["volume"], "the next notes must strike at the same samples"
    for name in ("length", "volume", "muted"):
        s0 = strikes[name][0]
        say(f"  trial 0's next note, raw from 2 samples before its strike ({name}): {sig[name][0][s0 - 2:s0 + 24]}")
    idles = [r[6] for r in rows]
    known = [i for i in idles if i is not None]
    say(f"  length stop: wave bit clear in {len(known)} of {TRIALS} trials, by read {max(known, default=None)} "
        f"at the latest ({max(known, default=0) * READ_GAP / 1048576 * 1000:.2f} ms after the stop at most), "
        f"staying clear to the last read in {sum(r[8] for r in rows)}; first clear read by trial: {idles}")
    say(f"  volume stop: wave bit clear in {sum(r[7] is not None for r in rows)} of {TRIALS} trials")
    for name in ("length", "volume"):
        levels = sorted({v for s0 in at[name] for v in sig[name][0][s0 + 200:s0 + tick]})
        say(f"  raw levels from 6.1 ms to 18.3 ms after the stops ({name}): {levels}")


def main() -> None:
    out = Path(sys.argv[1]) if len(sys.argv) > 1 else DEFAULT_OUT
    out.mkdir(parents=True, exist_ok=True)
    shutil.rmtree(PROJECT / "build", ignore_errors=True)
    shutil.rmtree(PROJECT / ".gbcli", ignore_errors=True)
    (PROJECT / ".gbcli").mkdir()
    subprocess.run([GBCLI, "build"], cwd=PROJECT, check=True, capture_output=True)
    shutil.copy(ROM, HERE / "s16-heal.gb")
    session = "s16"
    gbcli("run", str(ROM), "--session", session, "--until", "[wPart] == 3", "--frames", "8000",
          "--wall-guard", "600", "--checkpoint", "scene")
    fact1(session)
    fact2(session)
    fact3(session, out)
    stops(session, out)
    (out / "report.txt").write_text("\n".join(lines) + "\n")


if __name__ == "__main__":
    main()
