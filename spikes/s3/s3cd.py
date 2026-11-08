"""S3(c) and S3(d): the table-driven STAT handler (include/hwstat.inc).

  python3 spikes/s3/s3.py c WORKDIR   # S3(c): per-line band cost and write positions
  python3 spikes/s3/s3.py d WORKDIR   # S3(d): the line-7 HUD split under load

Bounds (pre-registered, design part 10 ▸ S3(c), (d)):
  (c) a band write is in mode 0 or the next mode 2 when it lands at
      ticks_into_line >= 738 on its own line or < 160 on the next (10 objects
      and the window: mode 3 ends by dot 80 + 289 = 369).
  (d) the split's WX and LCDC writes land at ticks_into_line >= 530 on line 7
      or < 160 on line 8.
"""

import os

import s3

FRAMES = 600
WARMUP = 30
BAND_FIRST, BAND_N = 24, 96
DENSE = {"c_band_top": 23, "c_band_bot": 55}   # the 64 lines with 10 objects
C_BOUND, C_NEXT = 738, 160
C_BOUND_NOOBJ = 530       # supplementary: no objects, window, fine scroll 7


def band_value(k):
    """SCX of band line BAND_FIRST + k, as include/c_band.inc builds it."""
    return (8 * min(k, BAND_N - 1) + 7) & 255


def by_frame(rows):
    frames = {}
    for r in rows:
        frames.setdefault(r["frame"], []).append(r)
    return frames


def cmd_c(work):
    os.makedirs(work, exist_ok=True)
    budgets = {}
    for name in ("c_band_top", "c_band_bot", "c_noband"):
        rom = s3.build(work, name)
        sym = s3.symbols(rom)
        s = s3.fresh_session(work, name, rom)
        s3.gbcli(work, "run", rom, "--session", s, "--frames", str(WARMUP))
        fb = s3.gbcli(work, "run", "--session", s, "--frames", "60",
                      "--frame-budget")["result"]["frame_budget"]
        act = [f["active_t"] for f in fb["frames"]]
        budgets[name] = (min(act), max(act), fb["lag"])
        if name == "c_noband":
            print(f"{name}: active {min(act)}..{max(act)} T per frame over 60 frames, lag {fb['lag']}")
            continue
        rows = s3.raster_rows(work, s, FRAMES)
        pcs = {sym["StatScxWrite"]: "vec", sym["BandFirstWrite"]: "first"}
        dense0 = DENSE[name]
        complete = bad_val = 0
        out_dense, out_plain, plain_ticks, dense_ticks, entry_ticks = [], [], [], [], []
        for f, frows in sorted(by_frame(rows).items()):
            writes = []
            for r in frows:
                for w in r["writes"]:
                    if w["reg"] == "rSCX" and w["pc"] in pcs:
                        writes.append((r["line"], w["ticks_into_line"], w["value"], pcs[w["pc"]]))
            band = [w for w in writes if BAND_FIRST - 1 <= w[0] <= BAND_FIRST + BAND_N]
            # the LYC entry's own vector write (hNext = the SCX in effect) comes first
            if band and band[0][3] == "vec" and band[0][0] == BAND_FIRST - 1 and band[0][1] < C_NEXT:
                entry_ticks.append(band[0][1])
                band = band[1:]
            if len(band) != BAND_N or band[0][3] != "first":
                continue
            complete += 1
            for k, (line, tick, val, _) in enumerate(band):
                hb = BAND_FIRST - 1 + k        # the HBlank this write belongs to
                if val != band_value(k):
                    bad_val += 1
                dense = dense0 <= hb < dense0 + 64
                if line == hb + 1 and tick is not None and tick < C_NEXT:
                    ok_d = ok_p = True
                elif line == hb and tick is not None:
                    ok_d, ok_p = tick >= C_BOUND, tick >= C_BOUND_NOOBJ
                else:
                    ok_d = ok_p = False
                if dense:
                    dense_ticks.append(tick)
                    if not ok_d:
                        out_dense.append((f, hb, line, tick))
                else:
                    plain_ticks.append(tick)
                    if not ok_p:
                        out_plain.append((f, hb, line, tick))
        m = s3.gbcli(work, "measure", "StatVec..StatBandReti", "--session", s,
                     "--iterations", "300")["result"]["measure"]["m"]
        print(f"{name}: {complete} of {FRAMES} frames with all {BAND_N} band writes; "
              f"wrong values {bad_val}; 10-object lines {dense0}..{dense0 + 63}: "
              f"{len(dense_ticks)} writes, ticks {min(dense_ticks)}..{max(dense_ticks)}, "
              f"outside >= {C_BOUND} | next < {C_NEXT}: {len(out_dense)}; "
              f"object-free lines: {len(plain_ticks)} writes, ticks "
              f"{min(plain_ticks)}..{max(plain_ticks)}, outside >= {C_BOUND_NOOBJ}: {len(out_plain)}; "
              f"LYC-entry vector write ticks {min(entry_ticks)}..{max(entry_ticks)} "
              f"in {len(entry_ticks)} frames")
        for row in out_dense[:10]:
            print("  outside (frame, hblank line, line, tick):", row)
        print(f"  measure StatVec..StatBandReti x300: min {m['min']} M, max {m['max']} M "
              f"(the max spans other code); per line = {m['min']} + reti 4 + dispatch 5 = "
              f"{m['min'] + 9} M vs 55: {'PASS' if m['min'] + 9 <= 55 else 'FAIL'}")
        print(f"  active {budgets[name][0]}..{budgets[name][1]} T per frame over 60 frames, "
              f"lag {budgets[name][2]}")
    for name in ("c_band_top", "c_band_bot"):
        d = (budgets[name][0] - budgets["c_noband"][0]) / 4
        print(f"frame-budget difference {name} - c_noband: {d:.0f} M per frame "
              f"= {d / BAND_N:.1f} M per band line (includes the band start's wait, the end, "
              f"and the main loop's wake from halt after each interrupt)")
