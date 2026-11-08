"""S5's measured side (gbcli) and the comparison report. Imported by s5.py.

Cycles: `gbcli measure FROM..TO --at start --iterations N --keys K` per block
and scenario, with S7's scenarios and checkpoints (spikes/s7/s7.py, imported,
so the keys and pokes are S7's own). OAM: the shadow OAM's Y bytes after a
tick. WRAM and ROM: the linker's .map.
"""
import json, os
import s7                                   # spikes/s7/s7.py: session(), measure(), scenarios
import decls, games, model, wcet
from s5 import read_map, ISR_TAIL

SPANS_COMMON = ["TickBegin..TickDone", "VBlankHandler..AudioTick", "Ph1..Ph3", "Ph3..Ph4",
                "Ph4..Ph5", "Ph5..Ph6", "Ph6..PhEnd"]
PHASE_SPAN = dict(zip([p[0] for p in games.PHASES], SPANS_COMMON[2:]))
SHORT = {"plat": ("ceiling", "coin8"), "soko": tuple(p[0] for p in s7.SOKO_PATHS[1:])}
SCEN = {"plat": [s for s in s7.PLAT_SCENARIOS if s[0] != "goto"], "soko": s7.SOKO_PATHS}


def span_text(rom, frm, to):
    if isinstance(to, tuple):
        a = wcet.call_return(rom, to[1], to[2])
        to = f"${a:04X}"
    return f"{frm}..{to}"


def measure(work):
    out = {}
    for name in ("plat", "soko"):
        rom = wcet.Rom(f"{work}/{name}.gb")
        spans = {b[0]: span_text(rom, b[3], b[4]) for b in games.GAMES[name]["blocks"]}
        spans.update({k: v for k, v in zip(["tick", "VBlank handler"], SPANS_COMMON[:2])})
        spans.update(PHASE_SPAN)
        res = {}
        for label, keys, pokes in SCEN[name]:
            sess = s7.session(work, f"{work}/{name}.gb", f"s5-{name}-{label}", pokes=pokes)
            n = 20 if label in SHORT[name] else 600
            row = {"keys": keys, "pokes": list(pokes), "n": n, "spans": {}}
            for blk, sp in spans.items():
                if sp.startswith("HeroStep.pc"):
                    cnt = 15 if n == 600 else 1
                else:
                    cnt = n
                row["spans"][blk] = {"span": sp, "m": s7.measure(work, sess, sp, keys, cnt)}
            row["oam"] = oam_count(work, sess)
            res[label] = row
            print(json.dumps({name: label, **{k: v["m"] for k, v in row["spans"].items()}}),
                  flush=True)
        out[name] = res
    with open(f"{work}/s5-measured.json", "w") as f:
        json.dump(out, f, indent=1)
    return out


def oam_count(work, sess):
    """Shadow OAM entries in use 2 ticks after `start`: Y != 0."""
    reads = []
    for i in range(40):
        reads += ["--read", f"[wShadowOAM + {4 * i}]"]
    r = s7.gbcli(work, "run", "--session", sess, "--at", "start", "--frames", "2", *reads)
    return sum(1 for x in r["result"]["reads"] if x["value"] != 0)


# ---- the report ------------------------------------------------------------
def pct(a, b):
    return f"{100 * (a - b) / b:+.1f}%" if b else "n/a"


def wram_report(work, name, st):
    secs = read_map(f"{work}/{name}.map")
    meas = {s[3]: s[2] for s in secs if s[0] in ("WRAM0", "WRAMX")}
    game = getattr(decls, games.GAMES[name]["decls"])
    rows = st["wram"]
    model_fixed = sum(rows.values())
    meas_fixed = sum(v for k, v in meas.items() if k != "union")
    lines = [f"| {k} | {v} |" for k, v in rows.items()]
    union = {sc: sum(p.values()) for sc, p in st["union"].items()}
    u = max(union.values())
    ext = games.UNION_EXTENT[name]
    tot_m, tot_x = model_fixed + u, meas_fixed + ext
    return {"model_fixed": model_fixed, "meas_fixed": meas_fixed, "model_union": u,
            "union_by_scene": st["union"], "meas_union_extent": ext,
            "meas_union_reserved": meas.get("union"), "model_total": tot_m, "meas_total": tot_x,
            "delta": pct(tot_m, tot_x), "meas_sections": meas, "rows": lines,
            "frames_by_why": st["frames_by_why"]}


def rom_report(work, name, st):
    secs = read_map(f"{work}/{name}.map")
    rom = wcet.Rom(f"{work}/{name}.gb")
    used = sum(s[2] for s in secs if s[0] == "ROM0")
    end = max(s[1] + s[2] for s in secs if s[0] == "ROM0")
    order = sorted(a for a in rom.names)
    data = []
    for lab, why, n in st["rom_data"]:
        a = rom.sym[lab]
        nxt = min((x for x in order if x > a), default=a + n)
        sec_end = next(s[1] + s[2] for s in secs if s[0] == "ROM0" and s[1] <= a < s[1] + s[2])
        data.append((lab, why, n, min(nxt, sec_end) - a))
    return {"used": used, "extent": end, "data": data,
            "model_data": sum(d[2] for d in data), "meas_data": sum(d[3] for d in data)}


def report(work):
    st = json.load(open(f"{work}/s5-static.json"))
    me = json.load(open(f"{work}/s5-measured.json"))
    out = {}
    for name in ("plat", "soko"):
        cyc = {}
        for blk, (lo, hi) in st[name]["cycles"].items():
            key = {"tick (TickBegin..TickDone)": "tick"}.get(blk, blk)
            ms = [r["spans"][key]["m"] for r in me[name].values()
                  if key in r["spans"] and r["spans"][key]["m"]]
            if blk.startswith("whole tick"):
                t = [r["spans"]["tick"]["m"] for r in me[name].values()]
                v = [r["spans"]["VBlank handler"]["m"] for r in me[name].values()]
                mmin = min(x["min"] for x in t) + min(x["min"] for x in v) + ISR_TAIL
                mmax = max(x["max"] for x in t) + max(x["max"] for x in v) + ISR_TAIL
            elif ms:
                mmin, mmax = min(x["min"] for x in ms), max(x["max"] for x in ms)
            else:
                continue
            where = max(me[name], key=lambda s: (me[name][s]["spans"].get(key, {}).get("m") or
                                                 {"max": -1})["max"]) if ms else "sum"
            cyc[blk] = {"static": [lo, hi], "measured": [mmin, mmax], "worst_in": where,
                        "max_delta": pct(hi, mmax), "within_25": abs(hi - mmax) <= 0.25 * mmax}
        oam_meas = max(r["oam"] for r in me[name].values())
        out[name] = {"cycles": cyc, "wram": wram_report(work, name, st[name]),
                     "rom": rom_report(work, name, st[name]),
                     "oam": {"model": st[name]["oam"], "measured_max": oam_meas},
                     "walk": st[name]["walk"]}
    out["cw"] = st["cw"]
    with open(f"{work}/s5-report.json", "w") as f:
        json.dump(out, f, indent=1)
    for name in ("plat", "soko"):
        print(f"\n## {name}: cycles (static [min, max] vs measured [min, max], M)")
        for blk, c in out[name]["cycles"].items():
            print(f"| {blk} | {c['static'][0]}–{c['static'][1]} | {c['measured'][0]}–"
                  f"{c['measured'][1]} ({c['worst_in']}) | {c['max_delta']} | "
                  f"{'yes' if c['within_25'] else 'NO'} |")
        w = out[name]["wram"]
        print(f"WRAM model {w['model_total']} = fixed {w['model_fixed']} + union {w['model_union']};"
              f" measured {w['meas_total']} = sections {w['meas_fixed']} + union extent "
              f"{w['meas_union_extent']} (reserved {w['meas_union_reserved']}); {w['delta']}")
        r = out[name]["rom"]
        print(f"ROM used {r['used']} (extent {r['extent']}); data model {r['model_data']} vs "
              f"measured {r['meas_data']}: {[d for d in r['data'] if d[2] != d[3]]}")
        print("OAM", out[name]["oam"], "walk", out[name]["walk"])
    print("cw", out["cw"])


def main(what, work):
    if what == "measure":
        measure(work)
    else:
        report(work)
