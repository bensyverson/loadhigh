"""S3(e): cut timing, LCD-off frames and audio through a cut (include/e_cut.inc).

    python3 spikes/s3/s3.py e WORKDIR

Each ROM is built as the project spikes/s3/music with rom/<name> as a second
--src (s3d.build_music). Per ROM, from boot:
  1. a gbcli batch: a run of 1 frame with a shot (any_frame) and reads, 600
     times; gives the ROM's per-tick records and the white frames;
  2. a run of the same frames with --audio-log; gives the driver's ticks
     (NR52 markers, AMARK_* in include/hwlayer.inc) and sound writes;
  3. reads of wCutLog: per cut, C (timer counts LCD-off -> LCD-on),
     LcdOffLog, timer ticks and the handoff's choice.
The rules (LcdOffLog's count, white frames, the audio checks) were
pre-registered in project/2026-11-07-spike-s3e-cuts.md before the first run.
"""

import json
import os
import shutil
import subprocess

import e_interp
import s3
import s3b
import s3d

FRAMES = 600
WARMUP = 2
FRAME_T = 140448                     # 2^23 Hz ticks per frame (154 x 912)
TIMER_T = 68 * 1024 * 2              # a timer period in 2^23 Hz ticks: 139,264
ROMS = {                             # name: (N, W, gated)
    "e_fade": (16, 32, True),
    "e_bare": (0, 63, True),
    "e_fade_tiles": (16, 32, False),
    "e_bare_tiles": (0, 63, False),
    "m_e_nohandoff": (0, 63, False),
    "m_e_notimer": (0, 63, False),
}
M_VBLANK, M_TIMER, M_HANDOFF, M_OFF, M_SKIP = 0x80, 0x81, 0x82, 0x83, 0x84
READS = ["u16[wTicks]", "[wFadeK]", "[wEv]", "u16[wShownTick]", "[wLcdOff]",
         "u16[wAudioTicks]", "[wCutN]"]


def capture(work, name, rom):
    session = name.replace("_", "-") + "-shots"
    s3.gbcli(work, "sessions", "rm", session, check=False)
    shots = os.path.join(work, "shots", name)
    os.makedirs(shots, exist_ok=True)
    lines = [{"id": "warm", "op": "run", "args": {"frames": WARMUP}}]
    for f in range(FRAMES):
        lines.append({"id": f"f{f}", "op": "run", "args": {
            "frames": 1, "read": READS,
            "shot": {"path": os.path.join(shots, f"{f:04d}.png"), "scale": 1, "any_frame": True}}})
    batch = os.path.join(work, f"{name}.jsonl")
    with open(batch, "w") as fh:
        fh.write("\n".join(json.dumps(l) for l in lines) + "\n")
    out = subprocess.run([s3.GBCLI, "batch", "-F", batch, "--session", session, "--rom", rom,
                          "--json"], cwd=work, capture_output=True, text=True).stdout
    with open(os.path.join(work, f"{name}.out.jsonl"), "w") as fh:
        fh.write(out)
    frames = []
    for r in (json.loads(l) for l in out.splitlines() if l.startswith("{")):
        if not r["id"].startswith("f"):
            continue
        if not r.get("ok"):
            raise SystemExit(f"{name} {r['id']}: {r}")
        res = r["result"]
        frames.append((int(r["id"][1:]), {x["expr"]: x["value"] for x in res["reads"]},
                       res.get("shot", {}), res.get("stop", {})))
    cut_n = frames[-1][1]["[wCutN]"]
    log = []
    if cut_n:
        exprs = []
        for i in range(cut_n):
            b = f"wCutLog+{8 * i}"
            exprs += [f"u16[{b}]", f"u16[{b}+2]", f"[{b}+4]", f"[{b}+5]", f"[{b}+6]"]
        vals = [x["value"] for x in
                s3.gbcli(work, "read", *exprs, "--session", session)["result"]["reads"]]
        for i in range(cut_n):
            armed, c, off, tt, ho = vals[5 * i:5 * i + 5]
            log.append({"armed": armed, "C": c, "LcdOffLog": off, "timer_ticks": tt, "handoff": ho})
    return frames, shots, log


def rom_records(frames):
    """The ROM's (tick, k, events) per tick: the reads at the first frame
    where wTicks = t + 1. Also the ticks the frames skipped (lag) if any."""
    recs, missing, prev = {}, [], None
    for _, v, _, _ in frames:
        t1 = v["u16[wTicks]"]
        if prev is not None and t1 > prev + 1:
            missing += list(range(prev, t1 - 1))
        if t1 - 1 not in recs and t1 >= 1:
            recs[t1 - 1] = (t1 - 1, v["[wFadeK]"], v["[wEv]"])
        prev = t1
    return recs, missing


def model_grids(cuts, last_tick):
    grids, g, armed = [], s3b.base_grid(), {c["armed"]: i for i, c in enumerate(cuts) if "armed" in c}
    for t in range(last_tick + 1):
        if t in armed:
            for (r, c, vs) in s3b.rect(range(18), 0, 6 + (armed[t] & 1)):
                for i, v in enumerate(vs):
                    g[r][c + i] = v
        grids.append([row[:] for row in g])
    return grids


def white_frames(frames, shots, recs_i, cuts, grids):
    """Per white run: its first frame, length, gbcli 'artificial' labels and
    shown ticks, and two counts of the frames the palette made white:
      pal       the pre-registered rule: frames showing a palette-white tick
                other than an armed tick (it assumed the armed tick's picture
                is never shown);
      pal_fixed also the one frame that shows the armed tick's own picture
                after the blank re-enable frame, when that tick is
                palette-white (the run showed that frame exists).
    Frames before the first 4-color picture are boot frames, counted apart.
    Also counts non-white frames that equal / differ from their shown tick's model."""
    k_of = {t: k for (t, k, _) in recs_i}
    armed = {c["armed"] for c in cuts if "armed" in c}
    lut, runs, cur, st = {}, [], None, {"match": 0, "differ": [], "boot": 0}
    cache = {}
    for f, v, shot, stop in frames:
        rows = s3b.read_png(os.path.join(shots, f"{f:04d}.png"))
        colors = {px for r in rows for px in r}
        if not lut and len(colors) == 4:
            lut.update({c: i for i, c in enumerate(sorted(colors, key=lambda c: -sum(c)))})
        if not lut:
            st["boot"] += 1
            continue
        white = len(colors) == 1 and lut.get(next(iter(colors))) == 0
        t = v["u16[wShownTick]"]
        label = json.dumps(shot.get("frame", stop.get("vblank", "")))
        if white:
            pal_white = t not in armed and k_of.get(t, 0) >= 3
            if cur is None:
                cur = {"first": f, "n": 0, "pal": 0, "pal_fixed": 0, "artificial": 0,
                       "shown": [], "labels": []}
            cur["n"] += 1
            cur["pal"] += pal_white
            cur["pal_fixed"] += pal_white
            cur["artificial"] += "artificial" in label
            cur["shown"].append(t)
            cur["labels"].append(label)
            continue
        if cur is not None:
            runs.append(close_run(cur, armed, k_of))
            cur = None
        if colors <= lut.keys():
            if t not in cache:
                cache[t] = s3b.render(grids[t], t, k_of.get(t, 0))
            img = [bytes(lut[px] for px in r) for r in rows]
            if img == cache[t]:
                st["match"] += 1
                continue
        st["differ"].append((f, t))
    if cur is not None:
        cur["truncated"] = True        # the capture ended inside this run
        runs.append(close_run(cur, armed, k_of))
    return runs, st


def close_run(run, armed, k_of):
    """The armed tick's own picture is the last frame showing it, after the
    LCD-off and blank frames; it is in the run only when palette-white."""
    a = [t for t in run["shown"] if t in armed]
    if a and run["shown"][-1] != a[0] and k_of.get(a[0], 0) >= 3:
        run["pal_fixed"] += 1
    return run


def audio(work, name, rom, sym):
    s = name.replace("_", "-") + "-audio"
    s3.gbcli(work, "sessions", "rm", s, check=False)
    out = s3.gbcli(work, "run", rom, "--session", s, "--frames", str(WARMUP + FRAMES),
                   "--audio-log")["result"]["audio"]["log"]
    mark_pcs = {sym["AudioMark"], sym["VBlankSkipMark"]}
    marks = [(w["elapsed"], w["value"]) for w in out if w["addr"] == 0xFF26 and w["pc"] in mark_pcs]
    i0 = next(i for i, w in enumerate(out) if w["addr"] == 0xFF10)
    drv = [(w["elapsed"], w["addr"], w["value"]) for w in out[i0:]
           if not (w["addr"] == 0xFF26 and w["pc"] in mark_pcs)]
    return marks, drv


def audio_checks(marks, drv, ref):
    """Per cut ($83 marker): (a) timer-ending intervals, (b) song position at
    the handoff, the handoff interval, and the 1-second tempo."""
    n = min(len(drv), len(ref))
    seq_equal = all((a[1], a[2]) == (b[1], b[2]) for a, b in zip(drv[:n], ref[:n]))
    first_div = next((i for i in range(n) if (drv[i][1], drv[i][2]) != (ref[i][1], ref[i][2])), None)
    cuts = []
    for i, (t0, v) in enumerate(marks):
        if v != M_OFF:
            continue
        j, timer_iv = i + 1, []
        while j < len(marks) and marks[j][1] == M_TIMER:
            timer_iv.append(marks[j][0] - marks[j - 1][0])
            j += 1
        if j >= len(marks):
            break
        h, hv = marks[j]
        n_ticks = (j - i - 1) + (0 if hv == M_SKIP else 1)
        elapsed = (h - t0) / FRAME_T
        # the interval spanning the handoff: last driver tick at or before h to the next one
        ticks_only = [m for m in marks if m[1] != M_SKIP]
        before = max(m[0] for m in ticks_only if m[0] <= h)
        after = min((m[0] for m in ticks_only if m[0] > h), default=None)
        if after is None:
            break
        # 1-second tempo between matched driver writes
        a = max(k for k in range(n) if drv[k][0] < t0)
        b = next((k for k in range(a, n) if ref[k][0] >= ref[a][0] + 60 * FRAME_T), None)
        tempo = None if b is None else (ref[b][0] - ref[a][0]) / (drv[b][0] - drv[a][0])
        cuts.append({"t0": t0, "timer_iv": timer_iv, "handoff": hv, "n": n_ticks,
                     "elapsed": elapsed, "pos_err": n_ticks - elapsed,
                     "handoff_iv": (after - before) / FRAME_T, "tempo": tempo})
    span = (marks[-1][0] - marks[0][0]) / FRAME_T
    ticks = sum(1 for m in marks if m[1] != M_SKIP) - 1
    return {"seq_equal": seq_equal, "compared": n, "first_div": first_div,
            "cuts": cuts, "run_rate": ticks / span}


def report(name, n, gated, recs, cuts_i, missing, interp_recs, log, runs, st, au, frames):
    lo, hi = min(recs), max(recs)
    diffs = [(t, recs[t], interp_recs[t]) for t in range(lo, hi + 1)
             if t in recs and recs[t] != interp_recs[t]]
    rom_cuts, cur = [], None
    for t in range(lo, hi + 1):
        if t not in recs:
            continue
        ev = recs[t][2]
        if ev & e_interp.EV_STMT:
            cur = {"stmt": t}
        if ev & e_interp.EV_ARMED and cur is not None:
            cur["armed"] = t
        if ev & e_interp.EV_RESUMED and cur is not None:
            cur["resume"] = t
            rom_cuts.append(cur)
            cur = None
    want = max(2 * n, 1)
    rom_d = [c["resume"] - c["stmt"] for c in rom_cuts]
    int_d = [c["resume"] - c["stmt"] for c in cuts_i if "resume" in c and lo <= c["stmt"] and c["resume"] <= hi]
    print(f"== {name} ({'cut fade %d' % n if n else 'bare cut'}{'' if gated else ', ungated'})")
    print(f"  ticks: ROM records {lo}..{hi} ({len(recs)}), ticks skipped by frames {len(missing)}; "
          f"records differing from the interpreter's {len(diffs)}")
    for d in diffs[:5]:
        print("    differ (tick, ROM, interp):", d)
    print(f"  resume - statement: ROM {rom_d}; interpreter {int_d}; want {want}")
    # frames from statement to resume, from the per-frame reads
    fr_of_tick = {}
    for f, v, _, _ in frames:
        fr_of_tick.setdefault(v["u16[wTicks]"] - 1, f)
    spans = [fr_of_tick[c["resume"]] - fr_of_tick[c["stmt"]] for c in rom_cuts
             if c["stmt"] in fr_of_tick and c["resume"] in fr_of_tick]
    print(f"  frames from statement to resume: {spans}")
    print("  wCutLog (armed tick, C counts, LcdOffLog, timer ticks, handoff 0 skip/1 tick/2 pending): " +
          "; ".join(f"{c['armed']} {c['C']} {c['LcdOffLog']} {c['timer_ticks']} {c['handoff']}" for c in log))
    whole = [r for r in runs if not r.get("truncated")]
    cutw = [r["n"] - r["pal"] for r in whole]
    cutw_fixed = [r["n"] - r["pal_fixed"] for r in whole]
    print("  white runs (first frame, length, palette-white pre-registered / corrected, "
          "cut-white pre-registered / corrected, gbcli artificial): " +
          "; ".join(f"{r['first']} {r['n']} {r['pal']}/{r['pal_fixed']} "
                    f"{r['n'] - r['pal']}/{r['n'] - r['pal_fixed']} {r['artificial']}"
                    + (" (truncated)" if r.get("truncated") else "") for r in runs))
    if runs:
        print(f"    first run's shown ticks {runs[0]['shown']}, labels {runs[0]['labels']}")
    shown_armed = {}
    for f, v, _, _ in frames:
        t = v["u16[wShownTick]"]
        if any(c.get("armed") == t for c in rom_cuts):
            shown_armed.setdefault(t, []).append(f)
    print("  frames showing each armed tick (armed tick: frames): " +
          "; ".join(f"{t}: {fs[0]}..{fs[-1]} ({len(fs)})" for t, fs in shown_armed.items()))
    print(f"  boot frames before the first picture {st['boot']}")
    print(f"  non-white shots equal to the shown tick's model {st['match']}, differ {len(st['differ'])}"
          + (f" ({st['differ']})" if st["differ"] else ""))
    print(f"  audio: driver writes vs template: {au['compared']} compared, "
          + ("identical (address, value) sequence" if au["seq_equal"] else f"first divergence at {au['first_div']}")
          + f"; driver ticks per frame over the run {au['run_rate']:.5f}")
    for c in au["cuts"]:
        iv = c["timer_iv"]
        dev = [abs(x - FRAME_T) / FRAME_T for x in iv]
        print(f"    cut at {c['t0']}: timer intervals {iv} (max dev {max(dev) * 100 if dev else 0:.2f}%), "
              f"handoff {hex(c['handoff'])}, n {c['n']} over {c['elapsed']:.3f} frames "
              f"(|err| {abs(c['pos_err']):.3f}), handoff interval {c['handoff_iv']:.3f} frames, "
              f"1-s tempo {c['tempo'] if c['tempo'] is None else round(c['tempo'], 5)}")
    ok_a = all(abs(x - FRAME_T) <= 0.02 * FRAME_T for c in au["cuts"] for x in c["timer_iv"])
    ok_b = all(abs(c["pos_err"]) <= 0.5 for c in au["cuts"])
    print(f"  checks: ticks {'PASS' if not diffs and rom_d and all(d == want for d in rom_d) and all(d == want for d in int_d) else 'FAIL'}; "
          f"white pre-registered {'PASS' if cutw and all(w == 2 for w in cutw) else 'FAIL'} {cutw}, "
          f"corrected {'PASS' if cutw_fixed and all(w == 2 for w in cutw_fixed) else 'FAIL'} {cutw_fixed}; "
          f"audio (a) {'PASS' if ok_a else 'FAIL'} (b) {'PASS' if ok_b else 'FAIL'} "
          f"(c) {'PASS' if au['seq_equal'] else 'FAIL'}")


def cmd_e(work):
    os.makedirs(work, exist_ok=True)
    ref = s3d.reference_audio(work, WARMUP + FRAMES + 60)
    i0 = next(i for i, w in enumerate(ref) if w["addr"] == 0xFF10)
    ref = [(w["elapsed"], w["addr"], w["value"]) for w in ref[i0:]]
    only = os.environ.get("S3E_ONLY")
    for name, (n, w, gated) in ROMS.items():
        if only and name not in only.split(","):
            continue
        rom = s3d.build_music(work, name)
        sym = s3.symbols(rom)
        frames, shots, log = capture(work, name, rom)
        recs, missing = rom_records(frames)
        last = max(recs) + 2
        interp_recs, cuts_i = e_interp.run(n, w, last + 1)
        grids = model_grids(cuts_i, last)
        runs, st = white_frames(frames, shots, interp_recs, cuts_i, grids)
        marks, drv = audio(work, name, rom, sym)
        au = audio_checks(marks, drv, ref)
        report(name, n, gated, recs, cuts_i, missing, interp_recs, log, runs, st, au, frames)
    shutil.rmtree(os.path.join(s3d.MUSIC, "build"), ignore_errors=True)
