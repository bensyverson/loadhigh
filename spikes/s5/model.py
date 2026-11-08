"""`ldh budget`'s static model, from declarations (decls.py) and the frozen
table (spikes/patterns.md §8, §9): WRAM per scene, ROM data, OAM worst case,
and the compiled walk's cost per tick."""
from decls import ACTOR_BASE, TRAIL, SIZE, RUNTIME_WRAM, RUNTIME_HRAM


def kind_slot(k):
    """patterns.md §8: base, fields, trail records (R 2, T 4, D none), frame."""
    return (ACTOR_BASE + sum(s for _, s, _ in k["fields"])
            + sum(TRAIL[t] for t in k["trails"]) + k["frame"])


def pool_bytes(size, cap):
    """§9 ▸ Pool stride: S when the pool fits a page, else S rounded up to a
    power of two (the padding is the page rule's)."""
    if size * cap <= 256:
        return size * cap, 0
    stride = 1
    while stride < size:
        stride *= 2
    return stride * cap, (stride - size) * cap


def scene_wram(game, name):
    sc = game["scenes"][name]
    rec = 1 + sum(s for _, s, _ in sc["fields"]) + sum(TRAIL[t] for t in sc["trails"]) + sc["frame"]
    parts = {"scene record": rec}
    for ring_n, ty in sc["rings"]:
        parts["scene record"] += 2                       # head, count
        parts[f"ring<{ty}, {ring_n}>"] = ring_n * SIZE[ty]
    pad = 0
    for o in sc["owners"]:
        kind, cap = (o, 1) if isinstance(o, str) else o
        b, p = pool_bytes(kind_slot(game["kinds"][kind]), cap)
        parts[f"{kind} x {cap}"] = b
        pad += p
    if sc["maps_ram"]:
        parts["ram map shadow"] = max(w * h for w, h in sc["maps_ram"])
    parts["page padding"] = pad
    return parts


def union_extent(game, name, owner_align=16, page_items=True):
    """The union's extent under a placement rule: each owner (the scene
    record, each pool) starts on an `owner_align` boundary, and each ring and
    `ram` map shadow on a page. S7's lowering placed them this way; the
    design states no such rule (§8 packs, 06's table says pools are
    page-aligned), so this is the lowering's rule, reported beside §8's."""
    parts = scene_wram(game, name)
    a = 0
    order = ["scene record"] + [k for k in parts if " x " in k]
    for k in order:
        a = -(-a // owner_align) * owner_align + parts[k]
    for k in parts:
        if k.startswith("ring") or k == "ram map shadow":
            a = (-(-a // 256) * 256 if page_items else a) + parts[k]
    return a


def wram(game):
    """Per scene: the fixed layer, `var`s and static frames, and the scene
    union (the largest scene arm). Returns (rows, union by scene)."""
    frames = {k: sum(s for _, s, _ in v) for k, v in game["frames"].items()}
    in_vars = set(game["frames_in_vars"])
    kernel = sum(v for k, v in frames.items() if k not in in_vars)
    by_why = {}
    for v in game["frames"].values():
        for _, s, why in v:
            by_why[why] = by_why.get(why, 0) + s
    vars_ = (sum(s for _, s, _ in game["vars"]) + sum(frames[k] for k in in_vars)
             + game["collide_state"])
    union = {n: scene_wram(game, n) for n in game["scenes"]}
    rows = dict(RUNTIME_WRAM)
    rows["kernel frames (static)"] = kernel
    rows["vars + program frames (static)"] = vars_
    return rows, union, by_why


def oam(game):
    """Worst case per scene: Σ capacity × objects per metasprite, and the
    bound the scene's spawns give (the legend's count, no `spawn` calls)."""
    out = {}
    for name, sc in game["scenes"].items():
        cap = live = 0
        for o in sc["owners"]:
            kind, n = (o, 1) if isinstance(o, str) else o
            objs = game["kinds"][kind]["objects"]
            cap += n * objs
            live += min(n, game["spawns"].get(name, {}).get(kind, n)) * objs
        out[name] = {"capacity": cap, "spawned": live}
    return out


def rom_data(game):
    rows = [(lab, why, n) for lab, why, n in game["rom_data"]]
    strings = sum(len(s) + 1 for s in game["strings"])
    return rows, strings


# ---- patterns.md §9: the compiled walk -------------------------------------
# M per trail by shape and state, the resumed or called body excluded (§9's
# cost table; "P" is an `on press` D handler tested inline).
CW = {"D": {"call": 6}, "P": {"idle": 8, "pressed": 11},
      "R": {"null": 11, "resumed": 18},
      "T": {"null": 19, "counting": 26, "zero": 26, "due": 39}}
SLOT_LIVE, SLOT_FREE, SCENE_REC, DISPATCH, SUSP = 20, 9, 3, 29, 8


def walk(scene, slots, susp=False):
    """scene: [(shape, state)]; slots: one [(shape, state)] per live slot,
    None per free one. The walk's overhead in M, every body excluded."""
    m = DISPATCH + SCENE_REC + (SUSP if susp else 0)
    m += sum(CW[sh][st] for sh, st in scene)
    for s in slots:
        m += SLOT_FREE if s is None else SLOT_LIVE + sum(CW[sh][st] for sh, st in s)
    return m


def walk_range(scene_shapes, kinds, susp=False):
    """(min, max) over states: kinds = [(shapes, count)]. Min: every slot
    free and the scene's trails idle; max: every slot live, each trail on
    its costliest path."""
    scene_shapes = [t for t in scene_shapes if t != "H"]
    kinds = [([t for t in sh if t != "H"], n) for sh, n in kinds]
    idle = {"D": "call", "P": "idle", "R": "null", "T": "null"}
    worst = {"D": "call", "P": "pressed", "R": "resumed", "T": "due"}
    lo = walk([(t, idle[t]) for t in scene_shapes], [None] * sum(n for _, n in kinds), susp)
    hi = walk([(t, worst[t]) for t in scene_shapes],
              [[(t, worst[t]) for t in sh] for sh, n in kinds for _ in range(n)], susp)
    return lo, hi
