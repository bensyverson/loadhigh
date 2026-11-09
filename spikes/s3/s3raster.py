"""Raster checks for S3(b) runs (leaf GDCyO9): the registers of every frame
of a top-HUD run under forced lag (R18), and where the drain ends (lanes)."""

import os

import s3

# Runs whose registers are checked frame by frame from a --raster trace.
REG_RUNS = {"b3hl_double_hud_lag", "m_b3hl_norestore"}
LCDC_OBJ, LCDC_WIN, LCDC_MAP = 0x02, 0x20, 0x08


def register_check(work, name, frames):
    """Every displayed frame of a top-HUD run must start from VBlank writes of
    WX = 7, LYC = 7 and LCDC with objects off and the window on, then get the
    split on line 7: WX = 167 and that LCDC | OBJ, bit 3 unchanged (K3). A
    lag frame gets its VBlank writes from StatLagRestore (R18)."""
    rom = os.path.join(work, "build", f"{name}.gb")
    sym = s3.symbols(rom)
    lag_lo, lag_hi = sym["StatLagRestore"], sym["StatLagRestore"] + 40
    session = name.lower().replace("_", "-")
    rows = s3.raster_rows(work, session, frames)
    vb, split, stray = {}, {}, []
    for r in rows:
        for w in r["writes"]:
            if w["reg"] not in ("rWX", "rLYC", "rLCDC"):
                continue
            if 144 <= r["line"] <= 153:
                d = vb.setdefault(r["frame"], {"lag": False})
                d[w["reg"]] = w["value"]
                d["lag"] |= lag_lo <= w["pc"] < lag_hi
            elif r["line"] == 7:
                split.setdefault(r["frame"], {})[w["reg"]] = w["value"]
            else:
                stray.append((r["frame"], r["line"], w["reg"], w["value"]))
    # picture f+1 = frame f's VBlank writes, then frame f+1's split
    f0, f1 = min(r["frame"] for r in rows), max(r["frame"] for r in rows)
    recs = [(f, vb.get(f, {}), split.get(f + 1, {})) for f in range(f0, f1)]
    good, bad = 0, []
    for f, v, sp in recs:
        lcdc = v.get("rLCDC")
        ok = (v.get("rWX") == 7 and v.get("rLYC") == 7 and lcdc is not None
              and not lcdc & LCDC_OBJ and lcdc & LCDC_WIN
              and sp.get("rWX") == 167 and sp.get("rLCDC") == (lcdc | LCDC_OBJ))
        if ok:
            good += 1
        else:
            bad.append((f, v, sp))
    lags = sum(1 for _, v, _ in recs if v.get("lag"))
    print(f"  registers ({frames} frames rastered): {good}/{len(recs)} frames right; "
          f"{lags} restored by StatLagRestore; {len(bad)} wrong; {len(stray)} writes off line 7 and VBlank")
    for row in bad[:5]:
        print("  registers wrong (frame, vblank writes, split writes):", row)
    return good, len(recs), lags


def drain_timing(work, name, frames):
    """Where the drain's end markers land (M after VBlank starts) over a
    --raster trace: the double lane's last byte must land before line 0's
    mode 3 (s3.DEADLINE_M). A stop marker trails the last byte by about 27 M
    (rec-double-flip ▸ The 60 HUD frames)."""
    rom = os.path.join(work, "build", f"{name}.gb")
    sym = s3.symbols(rom)
    rows = s3.raster_rows(work, name.lower().replace("_", "-"), frames)
    out = []
    for lab in ("DrainStart", "DrainDone", "DrainStopMark"):
        pos, un = s3.marker_positions(rows, sym[lab])
        late = sum(1 for p in pos if p >= s3.DEADLINE_M)
        out.append(f"{lab} {len(pos)} placed at {min(pos):.0f}..{max(pos):.0f} M"
                   f" ({late} at or past {s3.DEADLINE_M}), {len(un)} on unplaced line 153"
                   if pos else f"{lab} 0 placed, {len(un)} on unplaced line 153")
    print(f"  drain markers ({frames} frames rastered): " + "; ".join(out))
