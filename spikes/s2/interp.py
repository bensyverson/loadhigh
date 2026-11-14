#!/usr/bin/env python3
"""Spike S2: a minimal `ldh-interp` prototype (04 §3, §6, §11; 06 ▸ Trace).

  python3 -I spikes/s2/interp.py PROGRAM SCRIPT TICKS OUT.jsonl [--order decl|singles-first] [--rng design|s1-lfsr] [--allow-opposing]

PROGRAM is one of programs.PROGRAMS (pong, das, event, s0, plat, and plat's
calibration mutants plat-cal-*); SCRIPT names a key script in programs.SCRIPTS
(and its pokes, if any, in programs.POKES). Writes one trace record per tick
(trace.md).

For the platformer (plat_program.py) the interpreter also runs records
(flattened fields: vel.x, body.hurt), `inout` arguments as references into
the caller's store, fns and procs with parameters and `return` (they never
wait), `props_at` (PG-1) and `settile` on a `ram` map's shadow, `race`,
`suspend others` and `kill`, phase 6's animation step, and 04 §3's `goto`
(the issuing trail stops; every other trail still runs its turn this tick).

--order decl (the default) is 04 §3's phase-3 order as corrected on
2026-11-07: the scene, then its actors by kind in declaration order, single and
pooled alike (a single actor is a one-slot pool), slots in index order. It is
computed from the program's declarations, never from spawn order. --order
singles-first is the superseded first wording (single actors before every
pool), kept only to calibrate the oracle: S1's ROM must diverge from it.
--rng design (the default) is 04 §6's xorshift16 `rand`, seed 1, which num.py
checked against rom/num and S1's rt.inc now runs; --rng s1-lfsr is the Galois
LFSR S1's rt.inc ran before that fix, likewise kept only for calibration.

Phase 1 reads opposing directions held together as neither (04 §3; `latch`),
and a script that holds them is D-KEYS-OPPOSING (08): refused with exit 2,
or run with a warning under --allow-opposing (tests in test_interp_keys.py;
S0's `s0-mash` is refused, per Qf7 as reworded in the Fourteenth round).

The AST is hand-built (programs.py): statements are tuples, expressions are
strings parsed here by a small Pratt parser. Values carry their 04 §6 type
(ldh_num.T); untyped integer literals take their context's type. There is no
static checker: type errors surface when the interpreter meets them.
"""

import json
import os
import re
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import ldh_num as N  # noqa: E402

LIT = "lit"          # an untyped integer literal's type tag
BUTTONS = ["a", "b", "select", "start", "right", "left", "up", "down"]
OPPOSING = (("up", "down"), ("left", "right"))


def latch(keys):
    """Phase 1's sample: opposing directions held together read as neither
    (04 §3; rulings ▸ Twelfth round 16), before any edge is computed."""
    keys = set(keys)
    for pair in OPPOSING:
        if keys >= set(pair):
            keys -= set(pair)
    return keys


def opposing_ticks(script, ticks):
    """D-KEYS-OPPOSING (08): the ticks below `ticks` at which `script` holds an
    opposing pair, as (tick, "up+down" | "left+right")."""
    return [(t, "+".join(pair)) for t in range(ticks) for pair in OPPOSING
            if set(script(t)) >= set(pair)]

# ---- expressions ----------------------------------------------------------------

TOK = re.compile(r"\s*(?:(\d+\.\d+)|(\d+)|([A-Za-z_][\w.]*)|(<<|>>|<=|>=|==|!=|&&|\|\||[-+*/%<>!(),&:.]))")
# Shifts sit between comparisons and `+`/`-`, as in Rust; `as` (postfix) binds tightest.
PREC = {"||": 1, "&&": 2, "==": 3, "!=": 3, "<": 4, "<=": 4, ">": 4, ">=": 4,
        "<<": 5, ">>": 5, "+": 6, "-": 6, "*": 7, "/": 7, "%": 7}
_cache = {}


def parse(src):
    if src in _cache:
        return _cache[src]
    toks, i = [], 0
    while i < len(src):
        m = TOK.match(src, i)
        if not m or m.end() == i:
            if src[i:].strip() == "":
                break
            raise SyntaxError(f"bad expression {src!r} at {i}")
        toks.append(m.groups())
        i = m.end()
    pos = [0]

    def peek():
        return toks[pos[0]] if pos[0] < len(toks) else (None,) * 4

    def take():
        t = peek()
        pos[0] += 1
        return t

    def primary():
        real, num, name, op = take()
        if real:
            return ("fx", real)
        if num:
            return ("int", int(num))
        if op == "(":
            e = expr(0)
            if peek()[3] == ",":                # a tuple literal: (x, y)
                take()
                e = ("tuple", e, expr(0))
            assert take()[3] == ")"
            return e
        if op in ("-", "!"):
            return ("un", op, primary())
        if op == "&":                           # an `inout` argument
            return ("ref", take()[2])
        if name:
            if peek()[3] == "(":
                take()
                args = []
                while peek()[3] != ")":
                    if peek()[2] and pos[0] + 1 < len(toks) and toks[pos[0] + 1][3] == ":":
                        label = take()[2]       # a labeled argument: `x: e`
                        take()
                        args.append(("named", label, expr(0)))
                    else:
                        args.append(expr(0))
                    if peek()[3] == ",":
                        take()
                take()
                e = ("call", name, args)
                while peek()[3] == ".":         # a field of a call's record result
                    take()
                    e = ("member", e, take()[2])
                return e
            return ("name", name)
        raise SyntaxError(f"{src!r}")

    def expr(minp):
        left = primary()
        while True:
            if peek()[2] == "as":
                take()
                left = ("as", left, take()[2])
                continue
            op = peek()[3]
            if op not in PREC or PREC[op] <= minp:
                return left
            take()
            left = ("bin", op, left, expr(PREC[op]))
    tree = expr(0)
    _cache[src] = tree
    return tree


def to_type(v, t):
    """An untyped literal (or bool) into type t; a typed value converts exactly."""
    raw, vt = v
    if vt == LIT:
        return (N.wrap(t, raw << t.frac), t)
    if vt is t:
        return v
    return (N.convert(raw, vt, t), t)


def binop(op, x, y):
    if op in ("&&", "||"):
        raise AssertionError("short-circuit ops are handled by the evaluator")
    if op in ("<<", ">>"):
        # SPIKE CHOICE (PG-3, recommended): a shift keeps its left operand's
        # type; `>>` on a signed value is arithmetic (04 §6).
        assert x[1] != LIT, "a shift of an untyped literal"
        n = y[0]
        return (N.wrap(x[1], x[0] << n) if op == "<<" else N.shr(x[0], x[1], n), x[1])
    if x[1] == LIT and y[1] == LIT:
        r = {"+": x[0] + y[0], "-": x[0] - y[0], "*": x[0] * y[0]}.get(op)
        return (r, LIT)
    if x[1] == LIT:
        x = to_type(x, y[1])
    if y[1] == LIT:
        y = to_type(y, x[1])
    if x[1] is N.BOOL or y[1] is N.BOOL:
        assert op in ("==", "!="), op
        return (int((x[0] == y[0]) == (op == "==")), N.BOOL)
    return N.binop(op, x[0], x[1], y[0], y[1])


def truthy(v):
    return v[0] != 0


# ---- the world --------------------------------------------------------------------

class Ref:
    """A place holding a record: a flat field store and the record's key prefix.
    An `inout` argument aliases its caller's store; a record value (a local, a
    by-value argument, a call's result) owns a fresh store with prefix ""."""

    def __init__(self, store, prefix="", owner=None):
        self.store, self.prefix, self.owner = store, prefix, owner

    def keys(self):
        n = len(self.prefix)
        return [k[n:] for k in self.store if k.startswith(self.prefix)]

    def copy(self):
        n = len(self.prefix)
        return Ref({k[n:]: v for k, v in self.store.items() if k.startswith(self.prefix)})


class Return(Exception):
    """`return e` in a fn or proc body."""

    def __init__(self, value):
        self.value = value


class TrailStop(Exception):
    """The running trail ends at once: `goto` (04 §3, check m4) and `kill`."""


MAP = "map"          # a map handle's type tag: (name, MAP)


class Wait:
    """What a suspended trail is waiting for; `since` is the tick it was
    entered (a `wait press` sees only a later tick's press)."""

    def __init__(self, kind, arg=None, env=None, since=None):
        self.kind, self.arg, self.env, self.since = kind, arg, env, since


class Owner:
    def __init__(self, kind, decl, slot=0, pool=None):
        self.kind, self.decl, self.slot, self.pool = kind, decl, slot, pool
        self.fields = {}
        self.handlers = []        # per declaration: None (idle) or a generator
        self.main = None
        self.live = False
        self.gen = 0
        self.at = {}
        self.killed = False
        self.anim_t = 0           # the runtime's animation counter (09 ▸ Animations): not compared
        self.records = set()      # field names that are records (`vel`, `body`, `pos`)

    def has(self, name):
        return name in self.fields or name in self.records


def lfsr_rand(state, a, b):
    """S1's superseded rand (a lowering bug; S1 finding erratum): one Galois
    LFSR step (shift right, taps $B400), then `((low byte * (b - a + 1)) >> 8) + a`
    with an 8-bit count (rt.inc's Rand0 and Range before 2026-11-07's fix)."""
    state = (state >> 1) ^ (0xB400 if state & 1 else 0)
    return N.wrap(N.I16, (((state & 0xFF) * ((b - a + 1) & 0xFF)) >> 8) + a), state


RNG = {"design": (1, N.rand), "s1-lfsr": (0xACE1, lfsr_rand)}


class Machine:
    def __init__(self, prog, script, order="decl", rng="design", pokes=None):
        self.p, self.script = prog, script
        self.order, self.pokes = order, pokes or {}
        self.ticks = 0
        # Platformer additions (records, inout, fns, maps, race, suspend, kill),
        # all inert for a program that declares none of them.
        self.recdefs = prog.get("records", {})
        self.consts = prog.get("consts", {})
        self.maps, self.suspender = {}, None
        self.lets = {}
        for n, t, e in prog.get("lets", []):
            self.lets[n] = self.init(t, e)
        self.vars = {n: self.init(t, e) for n, t, e in prog.get("vars", [])}
        seed, self.rand = RNG[rng]
        self.rng = {"default": seed}
        self.held, self.prev = set(), set()
        self.writes, self.played = [], []
        self.goto_pending = None
        # S0 additions, active only for a program that asks (Pong's trace is unchanged):
        # "lines": statements carry "@Ln" source tags, and each record lists the
        # tick's writes in order as [path, "@Ln"] ("wrote"), to localize a divergence.
        # "display": {B, E, H}: 04 §7's tick-locked drain of the visible lane,
        # replayed (each `text` one entry of length + E; a group header H in a tick
        # that has an entry) and traced as 06 ▸ Trace's `display`.
        self.lines = prog.get("lines", False)
        self.cur, self.wlog = None, []
        self.disp = prog.get("display")
        self.vqueue, self.tick_items, self.tear = [], [], 0
        self.start_scene(prog["start"])

    def init(self, t, e):
        if t in self.recdefs:
            r = self.new_record(t)
            if e is not None:
                self.assign(r.store, "", self.eval(parse(str(e)), {}, None))
            return r
        tt = N.TYPES[t] if t in N.TYPES else N.U8
        return to_type(self.eval(parse(str(e)), {}, None), tt) if e is not None else (0, tt)

    # records
    def flat_types(self, t, prefix=""):
        """A record type's leaves as [(flat key, type name, default expr)]."""
        out = []
        for n, ft, d in self.recdefs[t]:
            if ft in self.recdefs:
                out += self.flat_types(ft, prefix + n + ".")
            else:
                out.append((prefix + n, ft, d))
        return out

    def new_record(self, t):
        return Ref({k: self.init(ft, d) for k, ft, d in self.flat_types(t)})

    def assign(self, store, key, v, log=None):
        """Store v at key (a scalar) or under key's prefix (a record or tuple),
        converting each leaf to the place's type; log names the owner for `wrote`."""
        if isinstance(v, Ref):
            pre = key + "." if key else ""
            for k in v.keys():
                self.assign(store, pre + k, v.store[v.prefix + k], log)
            return
        if key not in store:
            raise NameError(f"no field {key}")
        if log is not None and self.lines:
            self.wlog.append([log + key, self.cur])
        store[key] = to_type(v, store[key][1])

    # scenes and actors
    def start_scene(self, name):
        self.scene_name = name
        sd = self.p["scenes"][name]
        self.actors = []          # live and reserved, in spawn order (phase 5 and the trace only)
        self.pools = {p: [None] * cap for p, (k, cap) in self.p.get("pools", {}).items()}
        self.singles = {}
        self.suspender = None
        self.maps = {}            # a `ram` map's shadow is the showing scene's (start_map)
        self.scene = Owner(name, sd)
        self.scene.live = True
        for n, t, e in sd.get("fields", []):
            self.scene.fields[n] = self.init(t, e)
        if sd.get("map"):
            self.start_map(sd["map"])
        self.scene.handlers = [None] * len(sd.get("handlers", []))
        self.scene.main = self.run_block(sd["main"], self.scene, {}, "main")

    def start_map(self, name):
        """The scene's `map` (04 §7): a `ram` map's shadow starts from the map's
        data, and its legend's spawns are made in reading order and are live
        for the scene's first tick. SPIKE CHOICE: 04 says neither when a
        scene's map spawns become live nor whether a `ram` shadow survives a
        `goto`; the ROM's scene init makes both so, and restart() expects it.
        A legend spawn sits at its cell's top-left pixel; `spawn_at` overrides
        a spawn's position (a corpus defect, recorded where it is set)."""
        md = self.p["maps"][name]
        self.maps[name] = [[md["legend"][ch][0] for ch in row] for row in md["rows"]]
        n = {}
        for r, row in enumerate(md["rows"]):
            for c, ch in enumerate(row):
                tile, kind, pool = md["legend"][ch]
                if kind:
                    i = n[kind] = n.get(kind, -1) + 1
                    x, y = md.get("spawn_at", {}).get((kind, i), (c * md["cell"], r * md["cell"]))
                    a = self.spawn(kind, {"pos": (str(x), str(y))}, pool, {}, None)
                    a.live = True

    def spawn(self, kind, args, pool, env, owner):
        kd = self.p["actors"][kind]
        if pool:
            slots = self.pools[pool]
            free = [i for i, s in enumerate(slots) if s is None]
            if not free:
                return None
            slot = free[0]
        else:
            if kind in self.singles:
                return None
            slot = 0
        a = Owner(kind, kd, slot, pool)
        w, h = kd["size"]
        a.fields = {"pos.x": (0, N.PX), "pos.y": (0, N.PX), "frame": (0, N.U8),
                    "flip": (0, N.BOOL), "pal": (0, N.U8), "visible": (1, N.BOOL),
                    "anim": (0, N.U8)}
        a.records.add("pos")
        for n, t, e in kd.get("fields", []):
            v = self.init(t, e)
            if isinstance(v, Ref):            # a record field is stored flat: vel.x, body.hurt
                a.records.add(n)
                a.records.update(n + "." + k.rsplit(".", 1)[0] for k in v.keys() if "." in k)
                for k in v.keys():
                    a.fields[n + "." + k] = v.store[k]
            else:
                a.fields[n] = v
        for n, e in args.items():
            if n == "pos":
                x, y = e
                a.fields["pos.x"] = to_type(self.eval(parse(x), env, owner), N.PX)
                a.fields["pos.y"] = to_type(self.eval(parse(y), env, owner), N.PX)
            else:
                a.fields[n] = to_type(self.eval(parse(e), env, owner), a.fields[n][1])
        a.handlers = [None] * len(kd.get("handlers", []))
        a.main = self.run_block(kd["main"], a, {}, "main") if kd.get("main") else None
        if pool:
            self.pools[pool][slot] = a
        else:
            self.singles[kind] = a
        self.actors.append(a)
        return a

    # name resolution
    def lookup(self, name, env, owner):
        head, _, rest = name.partition(".")
        if head in env:
            v = env[head]
            if isinstance(v, Ref):
                return ("ref", v, rest)
            if isinstance(v, Owner) and rest:
                return ("obj", v, rest)
            if not rest:
                return ("env", env, name)
        if head == "self":
            return ("obj", owner, rest)
        if owner is not None and owner.has(name):
            return ("obj", owner, name)
        if name in self.scene.fields:
            return ("obj", self.scene, name)
        if head == self.scene_name and rest in self.scene.fields:
            return ("obj", self.scene, rest)
        if name in self.vars:
            return ("vars", self.vars, name)
        if head in self.lets:
            v = self.lets[head]
            if isinstance(v, Ref):
                return ("ref", v, rest)
            if not rest:
                return ("let", self.lets, name)
        if head in self.p["actors"]:
            return ("single", head, rest)
        raise NameError(name)

    @staticmethod
    def field(store, key):
        """A scalar at key, or a copy of the record under key's prefix."""
        if key in store:
            return store[key]
        return Ref(store, key + ".").copy()

    def read(self, name, env, owner):
        if name == "ticks":
            return (self.ticks, N.U32)
        h, _, b = name.partition(".")
        if h in ("held", "pressed", "released"):
            s = {"held": self.held, "pressed": self.held - self.prev, "released": self.prev - self.held}[h]
            return (int(b in s), N.BOOL)
        if h in self.p.get("enums", {}):
            return (self.p["enums"][h].index(b), N.U8)
        if name in self.consts:
            return (self.consts[name], N.U8)
        if name in ("true", "false"):
            return (int(name == "true"), N.BOOL)
        if name == "none":                      # `anim none`
            return (0, LIT)
        if name == "self":
            return owner
        if name in self.p.get("maps", {}):
            return (name, MAP)
        kind, where, key = self.lookup(name, env, owner)
        if kind == "env":
            return where[key]
        if kind == "ref":
            return self.field(where.store, where.prefix + key) if key else where.copy()
        if kind == "single":
            a = self.singles.get(where)
            if key == "alive":
                # false once killed this tick (rulings ▸ Twenty-second round 3)
                return (int(a is not None and a.live and not a.killed), N.BOOL)
            if a is None or not a.live:
                raise RuntimeError(f"{where}.{key} read while no {where} is live")
            return self.field(a.fields, key)
        return self.field(where.fields, key) if kind == "obj" else where[key]

    def log_prefix(self, where):
        """An owner's trace path prefix (trace.md ▸ Record), for the write log."""
        if where is None:
            return None
        if where is self.scene:
            return "scene_fields."
        return f"actors.{where.kind}[{where.slot}]."

    def write(self, name, v, env, owner):
        kind, where, key = self.lookup(name, env, owner)
        if kind == "env":
            where[key] = v
            return
        if kind == "single":
            where, kind = self.singles[where], "obj"
        if kind == "ref":
            full = where.prefix + key if key else where.prefix[:-1]
            if not self.anim_noop(where.owner, where.store, full, v):
                self.assign(where.store, full, v, self.log_prefix(where.owner))
        elif kind == "obj":
            if not self.anim_noop(where, where.fields, key, v):
                self.assign(where.fields, key, v, self.log_prefix(where))
        elif kind == "vars":
            self.assign(where, key, v, "vars.")
        else:
            raise NameError(f"{name} is not writable")

    def anim_noop(self, o, store, key, v):
        """A store of v at an actor's `anim` (04 §7 ▸ Animation, rulings ▸
        Twelfth round 18): another animation than it holds restarts the cycle,
        and the one playing is a no-op, no store and so no write logged.
        `none` over `none` is a store like any other: no animation is playing.
        True for that no-op. The calibration `anim_s7` keeps S7's DrawActor16,
        which stores every time and never restarts."""
        if (self.p.get("anim_s7") or not isinstance(o, Owner) or o is self.scene
                or store is not o.fields or key != "anim" or isinstance(v, Ref)):
            return False
        old, t = store["anim"]
        new = to_type(v, t)[0]
        if new == old:
            return new != 0
        o.anim_t = 0
        return False

    def make_ref(self, name, env, owner):
        """`&name`: the place itself, for an `inout` parameter."""
        kind, where, key = self.lookup(name, env, owner)
        if kind == "ref":
            return Ref(where.store, where.prefix + key + "." if key else where.prefix, where.owner)
        if kind == "obj":
            return Ref(where.fields, key + ".", where)
        raise TypeError(f"&{name}: not a record place")

    def eval(self, e, env, owner):
        tag = e[0]
        if tag == "int":
            return (e[1], LIT)
        if tag == "fx":
            return (N.literal(e[1], N.FX)[0], N.FX)
        if tag == "name":
            return self.read(e[1], env, owner)
        if tag == "un":
            v = self.eval(e[2], env, owner)
            if e[1] == "!":
                return (int(not truthy(v)), N.BOOL)
            return (-v[0], LIT) if v[1] == LIT else (N.neg(v[0], v[1]), v[1])
        if tag == "bin":
            if e[1] in ("&&", "||"):
                l = truthy(self.eval(e[2], env, owner))
                if (e[1] == "&&") != l:
                    return (int(l), N.BOOL)
                return (int(truthy(self.eval(e[3], env, owner))), N.BOOL)
            return binop(e[1], self.eval(e[2], env, owner), self.eval(e[3], env, owner))
        if tag == "ref":
            return self.make_ref(e[1], env, owner)
        if tag == "tuple":
            return Ref({"x": self.eval(e[1], env, owner), "y": self.eval(e[2], env, owner)})
        if tag == "member":
            r = self.eval(e[1], env, owner)
            return self.field(r.store, r.prefix + e[2])
        if tag == "as":
            return self.cast(self.eval(e[1], env, owner), N.TYPES[e[2]])
        if tag == "call":
            f = e[1][len("platformer."):] if e[1].startswith("platformer.") else e[1]
            if f in self.recdefs or f in self.p.get("procs", {}) or f in ("props_at", "settile"):
                return self.call(f, e[2], env, owner)
            args = [self.eval(a, env, owner) for a in e[2]]
            if f in ("ceil", "floor"):
                v = args[0]
                assert v[1].fixed, f"{f} of {v[1]}"
                return ((N.ceil_ if f == "ceil" else N.floor_)(v[0], v[1]), v[1])
            if f == "clamp":
                v, lo, hi = args
                return self.minmax(self.minmax(v, lo, max), hi, min)
            if f in ("min", "max"):
                return self.minmax(args[0], args[1], {"min": min, "max": max}[f])
            if f == "abs":
                v = args[0]
                return v if v[0] >= 0 else (N.neg(v[0], v[1]), v[1])
            if f == "sign":
                v = args[0]
                return to_type(((v[0] > 0) - (v[0] < 0), LIT), v[1])
            if f == "if":     # if(c, a, b): the expression form of `if c { a } else { b }`
                return args[1] if truthy(args[0]) else args[2]
            raise NameError(f)
        raise ValueError(tag)

    @staticmethod
    def cast(v, t):
        """`e as T` (04 §6): fixed to integer floors, then the low bits; between
        integers, the low bits. Checked in the interpreter: a value that does
        not survive the cast is an error, as 04 §6 says for `as` without `!`."""
        raw, src = v
        if src == LIT:
            return to_type(v, t)
        if t.fixed:
            raise TypeError(f"no `as` row converts {src} to {t}")
        exact = raw >> src.frac if src.fixed else raw
        out = N.as_int(raw, src, t) if src.fixed else N.wrap(t, raw)
        if out != exact:
            raise OverflowError(f"`as {t}` of {exact} (interpreter check, 04 §6)")
        return (out, t)

    def call(self, f, args, env, owner):
        """A record constructor, a built-in with labeled or place arguments, or
        a user fn/proc. A fn or proc never waits (03 ▸ Callables), so its body
        runs to completion here; it sees only its parameters and globals."""
        if f in self.recdefs:
            r = self.new_record(f)
            for a in args:
                assert a[0] == "named", f"{f}(…) takes labeled arguments"
                self.assign(r.store, a[1], self.eval(a[2], env, owner))
            return r
        vals = [self.eval(a, env, owner) for a in args]
        if f == "props_at":
            return self.props_at(vals[0][0], vals[1][0], vals[2][0])
        if f == "settile":
            self.settile(vals[0][0], vals[1][0], vals[2][0], vals[3][0])
            return None
        d = self.p["procs"][f]
        params, ret, body = ([], None, d) if isinstance(d, list) else (d["params"], d.get("ret"), d["body"])
        assert len(params) == len(args), f"{f}: {len(args)} arguments for {len(params)}"
        frame = {}
        for (pn, mode, pt), a, v in zip(params, args, vals):
            if mode == "inout":
                assert a[0] == "ref" and isinstance(v, Ref), f"{f}: `{pn}` needs &"
            elif isinstance(v, Ref):
                v = v.copy()                    # a record passes by value
            elif pt in N.TYPES:
                v = to_type(v, N.TYPES[pt])
            frame[pn] = v
        saved = self.cur
        try:
            for _ in self.block(body, None, frame, f):
                raise RuntimeError(f"{f} waited (D-PROC-WAITS)")
            out = None
        except Return as r:
            out = r.value
        self.cur = saved
        if ret in N.TYPES:
            out = to_type(out, N.TYPES[ret])
        return out

    # maps (PG-1's recommended props_at; K10's settile)
    def props_at(self, name, cx, cy):
        md, cells = self.p["maps"][name], self.maps[name]
        r = self.new_record("TileProps")
        if not 0 <= cx < len(cells[0]):
            r.store["solid"] = (1, N.BOOL)     # the screen's sides are walls
        elif 0 <= cy < len(cells):
            tile = cells[cy][cx]
            for prop, tiles in md["props"].items():
                r.store[prop] = (int(tile in tiles), N.BOOL)
        return r

    def settile(self, name, cx, cy, tile):
        self.maps[name][cy][cx] = tile
        if self.lines:
            self.wlog.append([f"maps.{name}.r{cy}c{cx}", self.cur])
        if self.disp:
            self.tick_items.append(1 + self.disp["E"])   # one entry of one byte

    def minmax(self, a, b, f):
        if a[1] == LIT:
            a = to_type(a, b[1])
        if b[1] == LIT:
            b = to_type(b, a[1])
        t = N.common("<", a[1], b[1])
        x, y = N.convert(a[0], a[1], t), N.convert(b[0], b[1], t)
        return (f(x, y), t)

    # statements: generators that yield Wait objects
    def run_block(self, block, owner, env, label):
        return self.block(block, owner, env, label)

    def block(self, stmts, owner, env, label):
        for st in stmts:
            self.cur = st[-1] if isinstance(st[-1], str) and st[-1].startswith("@") else st[0]
            if owner is not None:
                owner.at[label] = self.cur
            yield from self.stmt(st, owner, env, label)

    def stmt(self, st, owner, env, label):
        op = st[0]
        if op == "set":
            _, name, aop, e = st[:4]
            v = self.eval(parse(e), env, owner)
            if aop == "=":
                self.write(name, v, env, owner)
            else:
                cur = self.read(name, env, owner)
                rhs = to_type(v, cur[1])     # compound: the right operand converts first
                r, t = N.binop(aop[0], cur[0], cur[1], rhs[0], cur[1])
                self.write(name, (N.convert(r, t, cur[1]), cur[1]), env, owner)
        elif op == "setpos":
            _, name, x, y = st[:4]
            pre = name + "." if name else ""
            self.write(pre + "pos.x", self.eval(parse(x), env, owner), env, owner)
            self.write(pre + "pos.y", self.eval(parse(y), env, owner), env, owner)
        elif op == "let":
            env[st[1]] = self.eval(parse(st[2]), env, owner)
        elif op == "if":
            body = st[2] if truthy(self.eval(parse(st[1]), env, owner)) else (st[3] if len(st) > 3 else [])
            yield from self.block(body, owner, env, label)
        elif op == "loop":
            while True:
                yield from self.block(st[1], owner, env, label)
        elif op == "pcall":    # ("pcall", call expression): a proc call as a statement
            self.eval(parse(st[1]), env, owner)
        elif op == "return":   # ("return", expr or None)
            raise Return(self.eval(parse(st[1]), env, owner) if st[1] is not None else None)
        elif op == "race":     # ("race", [branch, …]): 04 §3, branches in textual order
            subs = [[self.block(b, owner, env, label), None] for b in st[1]]
            first = True
            while True:
                for s in subs:
                    if first or self.due(s[1], owner):
                        try:
                            s[1] = next(s[0])
                        except StopIteration:
                            return     # the first branch to complete ends the race
                first = False
                yield Wait("race", subs)
        elif op == "suspend":  # ("suspend", body): `suspend others { }` (04 §5)
            # The issuing script is (owner, label): a handler or the main
            # script with its fork branches. It freezes every other trail from
            # this statement to the body's end, each tested at its own turn
            # (rulings ▸ Fifteenth round 2, Nineteenth round 1).
            self.suspender = (owner, label)
            yield from self.block(st[1], owner, env, label)
            self.suspender = None
        elif op == "kill":     # ("kill",): the owner itself; freed in phase 5
            owner.killed = True
            raise TrailStop()
        elif op == "while":    # ("while", cond, max, body)
            n = 0
            while truthy(self.eval(parse(st[1]), env, owner)):
                n += 1
                if n > st[2]:
                    raise RuntimeError("while max exceeded")
                before = self.ticks
                yield from self.block(st[3], owner, env, label)
                if self.ticks != before:
                    n = 0          # the count resets at every wait (04 §4)
        elif op == "for":      # ("for", name, pool, body): `for name in pool`
            # 04 §3: the slots live at loop entry (this tick's spawns are not
            # live yet), skipping one killed this tick, by an earlier owner or
            # by this body, when the loop reaches it (rulings ▸ Fourteenth round 9).
            for a in [s for s in self.pools[st[2]] if s is not None and s.live]:
                if a.killed:
                    continue
                env[st[1]] = a
                yield from self.block(st[3], owner, env, label)
        elif op == "wait":
            yield Wait("tick", self.ticks + st[1], since=self.ticks)
        elif op == "yield":
            yield Wait("tick", self.ticks + 1, since=self.ticks)
        elif op == "until":
            c = parse(st[1])
            if not truthy(self.eval(c, env, owner)):
                yield Wait("until", c, env)
        elif op == "press":
            yield Wait("press", st[1], since=self.ticks)
        elif op == "spawn":    # ("spawn", kind, args, pool, letname)
            a = self.spawn(st[1], st[2], st[3], env, owner)
            if st[4]:
                env[st[4]] = a
        elif op == "rand":     # ("rand", name, a, b): let name = rand(a, b)
            lo, hi = (self.eval(parse(x), env, owner) for x in st[2:4])
            v, self.rng["default"] = self.rand(self.rng["default"], to_type(lo, N.I16)[0], to_type(hi, N.I16)[0])
            env[st[1]] = (v, N.I16)
            if self.lines:
                self.wlog.append(["rng.default", self.cur])
        elif op == "goto":
            # 04 §3: the issuing trail stops at once; every other trail of this
            # and later owners still runs its turn; the change is phase 5's.
            self.goto_pending = self.goto_pending or st[1]
            raise TrailStop()
        elif op == "emit":
            self.emit(st[1])
        elif op in ("play", "text"):
            (self.played if op == "play" else self.writes).append((self.ticks, st[1]))
            if op == "text" and self.disp:
                s = re.sub(r"\{(\w+)\}", lambda m: str(self.read(m.group(1), env, owner)[0]), st[1])
                self.tick_items.append(len(s) + self.disp["E"])
        elif op == "call":
            yield from self.block(self.p["procs"][st[1]], owner, env, label)
        else:
            raise ValueError(op)

    # the scheduler
    def due(self, w, owner):
        if w.kind == "tick":
            return self.ticks >= w.arg
        if w.kind == "press":
            # a press in a later tick than the wait's entry (rulings ▸
            # Nineteenth round 4: an `emit` can enter it ahead of its turn)
            return w.arg in self.held - self.prev and self.ticks > w.since
        if w.kind == "race":
            return any(self.due(s[1], owner) for s in w.arg)
        return truthy(self.eval(w.arg, w.env, owner))

    def freeze(self, w):
        """A frozen owner's tick waits do not count down (04 §5: timers freeze).
        A wait entered this tick is not counted at this turn anyway (04 §3: an
        `emit` can enter it ahead of the walk, and that turn neither counts nor
        resumes it), so freezing that turn moves nothing (Errata 6)."""
        if w is None:
            return
        if w.kind == "tick":
            if w.since != self.ticks:
                w.arg += 1
        elif w.kind == "race":
            for s in w.arg:
                self.freeze(s[1])

    def step(self, owner, gen_holder, idx):
        """Run a trail until it waits or ends; store it back."""
        g, w = gen_holder[idx]
        try:
            w = next(g) if w is None else g.send(None)
            gen_holder[idx] = (g, w)
        except (StopIteration, TrailStop):
            gen_holder[idx] = None

    def enter(self, owner, i, env):
        h = owner.decl["handlers"][i]
        owner.handlers[i] = (self.block(h["body"], owner, env, f"h{i}"), None)
        self.step(owner, owner.handlers, i)

    def owners(self):
        """The live actors in phase-3 order (see --order)."""
        pools = self.p.get("pools", {})
        singles = [self.singles[k] for k in self.p["actors"] if k in self.singles]
        pooled = [s for p in pools for s in self.pools[p] if s is not None]
        if self.order == "singles-first":
            return [a for a in singles + pooled if a.live]
        out = []
        for kind in self.p["actors"]:                       # kinds in declaration order
            for p, (k, _) in pools.items():                 # a pooled kind: its pools, slots in index order
                if k == kind:
                    out += [s for s in self.pools[p] if s is not None]
            if kind in self.singles:                        # a single kind: a one-slot pool
                out.append(self.singles[kind])
        return [a for a in out if a.live]

    def frozen(self, o, label):
        """Whether trail `label` of owner `o` is frozen now: a suspension is
        active and this is not its issuing script (04 §5)."""
        s = self.suspender
        return s is not None and not (s[0] is o and s[1] == label)

    def emit(self, event):
        # Nothing enters a frozen owner's handler or a slot killed this tick
        # (rulings ▸ Nineteenth round 2 and 3), each tested at the entry, since
        # an earlier entry of the same emit can suspend or kill.
        for o in [self.scene] + self.owners():
            for i, h in enumerate(o.decl.get("handlers", [])):
                if (h["on"] == ("event", event) and o.handlers[i] is None
                        and not o.killed and not self.frozen(o, f"h{i}")):
                    self.enter(o, i, {})

    def turn(self, o):
        # A slot killed this tick runs nothing more this tick, whether the kill
        # came before its turn (an earlier owner's emit) or in one of its own
        # earlier trails (rulings ▸ Fifteenth round 1; 04 §3). A frozen trail
        # neither runs nor counts its timer; the suspension is tested at each
        # trail's turn, so it starts and ends at the statement (04 §5).
        for i, h in enumerate(o.decl.get("handlers", [])):
            if o.killed:
                return
            if self.frozen(o, f"h{i}"):
                if o.handlers[i] is not None:
                    self.freeze(o.handlers[i][1])
                continue
            if o.handlers[i] is not None:
                if self.due(o.handlers[i][1], o):
                    self.step(o, o.handlers, i)
                continue
            trig = h["on"]
            fired = False
            if trig[0] == "every":
                fired = h.get("when") is None or truthy(self.eval(parse(h["when"]), {}, o))
            elif trig[0] == "press":
                fired = trig[1] in self.held - self.prev
            if fired:
                self.enter(o, i, {})
        if o.main is not None and not o.killed:
            if self.frozen(o, "main"):
                if isinstance(o.main, tuple):
                    self.freeze(o.main[1])
                return
            holder = [o.main if isinstance(o.main, tuple) else (o.main, None)]
            if holder[0][1] is None or self.due(holder[0][1], o):
                self.step(o, holder, 0)
            o.main = holder[0] if holder[0] is not None else None

    def collisions(self):
        live = self.owners()
        for i, a in enumerate(live):
            for b in live[i + 1:]:
                if self.overlap(a, b):
                    for x, y in ((a, b), (b, a)):
                        # a pair with a slot killed this tick fires neither
                        # side, even when the first side's handler killed it
                        # (rulings ▸ Nineteenth round 3)
                        if a.killed or b.killed:
                            break
                        for k, h in enumerate(x.decl.get("handlers", [])):
                            # each entry tests the freeze, since an earlier `on hit`
                            # can suspend (rulings ▸ Twenty-second round 2)
                            if (h["on"][0] == "hit" and h["on"][1] == y.kind and x.handlers[k] is None
                                    and not self.frozen(x, f"h{k}")):
                                env = {h["on"][2]: y}
                                if h.get("when") is None or truthy(self.eval(parse(h["when"]), env, x)):
                                    owner_env = env
                                    x.handlers[k] = (self.block(h["body"], x, owner_env, f"h{k}"), None)
                                    self.step(x, x.handlers, k)

    def overlap(self, a, b):
        # SPIKE CHOICE: hitboxes at floor(pos), strict overlap. A hitbox smaller
        # than its sprite sits bottom-centered in it (PG-2, recommended): (2, 1)
        # for 12x15 in 16x16. Pong's and S0's hitboxes are their sprites.
        def box(o):
            sw, sh = o.decl["size"]
            w, h = o.decl.get("hitbox", (sw, sh))
            return (o.fields["pos.x"][0] >> 8) + (sw - w) // 2, (o.fields["pos.y"][0] >> 8) + sh - h, w, h
        ax, ay, aw, ah = box(a)
        bx, by, bw, bh = box(b)
        return ax < bx + bw and bx < ax + aw and ay < by + bh and by < ay + ah

    def poke(self, path, raw):
        """Set one compared field's raw value between ticks (a test's poke)."""
        head, _, rest = path.partition(".")
        mm = re.fullmatch(r"maps\.(\w+)\.r(\d+)c(\d+)", path)
        if mm:
            if mm.group(1) in self.maps:
                self.maps[mm.group(1)][int(mm.group(2))][int(mm.group(3))] = raw
            return
        if head == "vars":
            store, key = self.vars, rest
        else:
            m = re.fullmatch(r"(\w+)\[(\d+)\]\.(.+)", rest)
            assert head == "actors" and m, path
            kind, slot, key = m.group(1), int(m.group(2)), m.group(3)
            a = next((a for a in self.owners() if a.kind == kind and a.slot == slot), None)
            if a is None:
                return    # no such actor in this scene: the ROM's write lands in a dead slot
            store = a.fields
        t = store[key][1]
        store[key] = (N.wrap(t, raw), t)

    def tick(self):
        for path, raw in self.pokes.get(self.ticks, []):          # before phase 1
            self.poke(path, raw)
        keys = self.script(self.ticks)
        self.prev, self.held = self.held, latch(keys)          # phase 1
        for o in [self.scene] + self.owners():                    # phase 3
            self.turn(o)
        if self.suspender is None:
            self.collisions()                                      # phase 4 (04 §5: `on hit` frozen too)
        for a in [a for a in self.actors if a.killed]:             # phase 5: kills first
            self.actors.remove(a)
            if a.pool:
                self.pools[a.pool][a.slot] = None
            else:
                del self.singles[a.kind]
        for a in self.actors:                                      # then this tick's spawns go live
            a.live = True
        if self.goto_pending:
            target, self.goto_pending = self.goto_pending, None
            self.start_scene(target)
        self.animate()                                             # phase 6
        if self.disp:
            self.drain()
        self.ticks += 1                                            # phase 6 ends the tick

    def animate(self):
        """Phase 6's animation step (04 §7 ▸ Animation, rulings ▸ Twelfth round
        18; 09 ▸ Animations): each actor playing an animation, visible and not
        frozen by a suspension (04 §5), steps its counter, then shows the frame
        the count reaches. The counter steps before the frame is chosen, as S7's
        DrawActor16 does, so a cycle's first frame shows `every - 1` ticks the
        first time round; it wraps at the cycle's length, `every` x frames (04 §7
        Revision 148); a different animation restarts it at the store
        (anim_noop). `anim` holds the anim's id, its first frame's index + 1
        (S7's encoding). The calibration `anim_s7` (plat_program.calibrations)
        keeps S7's DrawActor16 counter as it stands: a u8 that a new `anim`
        never resets and that steps for frozen owners too."""
        s7 = self.p.get("anim_s7")
        for a in self.actors:
            spr = self.p.get("sprites", {}).get(a.decl.get("sprite"))
            anim = a.fields["anim"][0]
            if spr is None or anim == 0 or not a.fields["visible"][0]:
                continue
            if not s7 and self.frozen(a, "main"):
                continue
            frames, every = spr["anims"][anim]
            a.anim_t = (a.anim_t + 1) & 0xFF if s7 else (a.anim_t + 1) % (every * len(frames))
            a.fields["frame"] = (frames[(a.anim_t // every) % len(frames)], N.U8)

    def drain(self):
        """The tick's group closes and publishes, then one drain of B runs (04 §7,
        visible lane only). A group is [header, entries…] with a count of entries
        applied; the drain stops before an item that does not fit, and a stop that
        leaves a group with an entry applied and one pending is a tear."""
        if self.tick_items:
            self.vqueue.append({"items": [self.disp["H"]] + self.tick_items, "applied": 0})
            self.tick_items = []
        budget = self.disp["B"]
        while self.vqueue:
            g = self.vqueue[0]
            while g["items"] and g["items"][0] <= budget:
                budget -= g["items"].pop(0)
                g["applied"] += 1
            if g["items"]:
                if g["applied"] > 1:          # the header and at least one entry
                    self.tear += 1
                return
            self.vqueue.pop(0)

    def record(self):
        def enc(v):
            return v[0] if not isinstance(v, Owner) else None
        acts = [{"kind": a.kind, "slot": a.slot, "gen": a.gen,
                 "fields": {k: enc(v) for k, v in sorted(a.fields.items())}}
                for a in self.actors if a.live]
        return {"tick": self.ticks, "scene": self.scene_name,
                "vars": {k: v[0] for k, v in self.vars.items()},
                "scene_fields": {k: v[0] for k, v in self.scene.fields.items()},
                "actors": acts,
                "pools": {p: sum(1 for s in sl if s is not None and s.live) for p, sl in self.pools.items()},
                "camera": {"x": 0, "y": 0}, "rng": dict(self.rng),
                "at": {o.kind + (f"[{o.slot}]" if o.pool else ""): dict(o.at)
                       for o in [self.scene] + self.owners()},
                "measured": None, "budget": None,
                **({"wrote": self.take_wlog()} if self.lines else {}),
                # map cells a program can change (not in 06's compared state; traced when listed)
                **({"maps": {m: {f"r{r}c{c}": self.maps[m][r][c] for r, c in cells}
                             for m, cells in self.p["traced_cells"].items() if m in self.maps}}
                   if self.p.get("traced_cells") else {}),
                **({"display": {"backlog": {"visible": sum(sum(g["items"]) for g in self.vqueue), "double": 0},
                                "shown": 0, "pending": 0, "tear": self.tear}} if self.disp else {})}

    def take_wlog(self):
        w, self.wlog = self.wlog, []
        return w


def main():
    import programs
    import argparse
    ap = argparse.ArgumentParser()
    for name in ("prog", "script", "ticks", "out"):
        ap.add_argument(name)
    ap.add_argument("--order", choices=("decl", "singles-first"), default="decl")
    ap.add_argument("--rng", choices=sorted(RNG), default="design")
    ap.add_argument("--allow-opposing", action="store_true",
                    help="run a script that holds opposing directions (D-KEYS-OPPOSING) as a warning")
    o = ap.parse_args()
    prog, script, n, out = o.prog, o.script, int(o.ticks), o.out
    opp = opposing_ticks(programs.SCRIPTS[script], n)
    if opp:
        t, pair = opp[0]
        print(f"{'warning' if o.allow_opposing else 'error'}[D-KEYS-OPPOSING]: key script {script} holds "
              f"{pair.replace('+', ' and ')} together at tick {t} ({len(opp)} ticks in all); phase 1 reads "
              f"that as neither. Release one before pressing the other.", file=sys.stderr)
        if not o.allow_opposing:
            sys.exit(2)
    m = Machine(programs.PROGRAMS[prog], programs.SCRIPTS[script], o.order, o.rng,
                programs.POKES.get(script))
    with open(out, "w") as f:
        for _ in range(n):
            m.tick()
            f.write(json.dumps(m.record(), sort_keys=True) + "\n")
    print(f"{prog} {script}: {n} ticks, scene {m.scene_name}, vars {m.record()['vars']}, "
          f"sfx {len(m.played)}, writes {len(m.writes)}")


if __name__ == "__main__":
    main()
