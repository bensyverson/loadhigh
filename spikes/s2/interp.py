#!/usr/bin/env python3
"""Spike S2: a minimal `ldh-interp` prototype (04 §3, §6, §11; 06 ▸ Trace).

  python3 -I spikes/s2/interp.py PROGRAM SCRIPT TICKS OUT.jsonl [--order decl|singles-first] [--rng design|s1-lfsr]

PROGRAM is one of programs.PROGRAMS (pong, das, event, s0); SCRIPT names a key
script in programs.SCRIPTS (and its pokes, if any, in programs.POKES). Writes
one trace record per tick (trace.md).

--order decl (the default) is 04 §3's phase-3 order as corrected on
2026-11-07: the scene, then its actors by kind in declaration order, single and
pooled alike (a single actor is a one-slot pool), slots in index order. It is
computed from the program's declarations, never from spawn order. --order
singles-first is the superseded first wording (single actors before every
pool), kept only to calibrate the oracle: S1's ROM must diverge from it.
--rng design (the default) is 04 §6's xorshift16 `rand`, seed 1, which num.py
checked against rom/num and S1's rt.inc now runs; --rng s1-lfsr is the Galois
LFSR S1's rt.inc ran before that fix, likewise kept only for calibration.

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

# ---- expressions ----------------------------------------------------------------

TOK = re.compile(r"\s*(?:(\d+\.\d+)|(\d+)|([A-Za-z_][\w.]*)|(<=|>=|==|!=|&&|\|\||[-+*/%<>!(),]))")
PREC = {"||": 1, "&&": 2, "==": 3, "!=": 3, "<": 4, "<=": 4, ">": 4, ">=": 4,
        "+": 5, "-": 5, "*": 6, "/": 6, "%": 6}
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
            assert take()[3] == ")"
            return e
        if op in ("-", "!"):
            return ("un", op, primary())
        if name:
            if peek()[3] == "(":
                take()
                args = []
                while peek()[3] != ")":
                    args.append(expr(0))
                    if peek()[3] == ",":
                        take()
                take()
                return ("call", name, args)
            return ("name", name)
        raise SyntaxError(f"{src!r}")

    def expr(minp):
        left = primary()
        while True:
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

class Wait:
    """What a suspended trail is waiting for."""

    def __init__(self, kind, arg=None, env=None):
        self.kind, self.arg, self.env = kind, arg, env


class Owner:
    def __init__(self, kind, decl, slot=0, pool=None):
        self.kind, self.decl, self.slot, self.pool = kind, decl, slot, pool
        self.fields = {}
        self.handlers = []        # per declaration: None (idle) or a generator
        self.main = None
        self.live = False
        self.gen = 0
        self.at = {}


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
        tt = N.TYPES[t] if t in N.TYPES else N.U8
        return to_type(self.eval(parse(str(e)), {}, None), tt) if e is not None else (0, tt)

    # scenes and actors
    def start_scene(self, name):
        self.scene_name = name
        sd = self.p["scenes"][name]
        self.scene = Owner(name, sd)
        self.scene.live = True
        for n, t, e in sd.get("fields", []):
            self.scene.fields[n] = self.init(t, e)
        self.scene.handlers = [None] * len(sd.get("handlers", []))
        self.scene.main = self.run_block(sd["main"], self.scene, {}, "main")
        self.actors = []          # live and reserved, in spawn order (phase 5 and the trace only)
        self.pools = {p: [None] * cap for p, (k, cap) in self.p.get("pools", {}).items()}
        self.singles = {}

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
        for n, t, e in kd.get("fields", []):
            a.fields[n] = self.init(t, e)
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
        if name in env:
            return ("env", env, name)
        head, _, rest = name.partition(".")
        if head in env and isinstance(env[head], Owner):
            return ("obj", env[head], rest)
        if head == "self":
            return ("obj", owner, rest)
        if owner is not None and (name in owner.fields or name + ".x" in owner.fields):
            return ("obj", owner, name)
        if name in self.scene.fields:
            return ("obj", self.scene, name)
        if head == self.scene_name and rest in self.scene.fields:
            return ("obj", self.scene, rest)
        if name in self.vars:
            return ("vars", self.vars, name)
        if head in self.p["actors"]:
            return ("single", head, rest)
        raise NameError(name)

    def read(self, name, env, owner):
        if name == "ticks":
            return (self.ticks, N.U32)
        h, _, b = name.partition(".")
        if h in ("held", "pressed", "released"):
            s = {"held": self.held, "pressed": self.held - self.prev, "released": self.prev - self.held}[h]
            return (int(b in s), N.BOOL)
        if h in self.p.get("enums", {}):
            return (self.p["enums"][h].index(b), N.U8)
        if name in ("true", "false"):
            return (int(name == "true"), N.BOOL)
        kind, where, key = self.lookup(name, env, owner)
        if kind == "env":
            return where[key]
        if kind == "single":
            a = self.singles.get(where)
            if key == "alive":
                return (int(a is not None and a.live), N.BOOL)
            if a is None or not a.live:
                raise RuntimeError(f"{where}.{key} read while no {where} is live")
            return a.fields[key]
        return where.fields[key] if kind == "obj" else where[key]

    def path_of(self, kind, where, key):
        """A written field's trace path (trace.md ▸ Record), for the write log."""
        if kind == "vars":
            return f"vars.{key}"
        if where is self.scene:
            return f"scene_fields.{key}"
        return f"actors.{where.kind}[{where.slot}].{key}"

    def write(self, name, v, env, owner):
        kind, where, key = self.lookup(name, env, owner)
        if kind == "env":
            where[key] = v
            return
        if kind == "single":
            where, kind = self.singles[where], "obj"
        if self.lines:
            self.wlog.append([self.path_of(kind, where, key), self.cur])
        store = where.fields if kind == "obj" else where
        store[key] = to_type(v, store[key][1])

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
        if tag == "call":
            args = [self.eval(a, env, owner) for a in e[2]]
            f = e[1]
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
            owner.at[label] = st[-1] if isinstance(st[-1], str) and st[-1].startswith("@") else st[0]
            self.cur = owner.at[label]
            yield from self.stmt(st, owner, env, label)
            if self.goto_pending and owner is self.goto_issuer:
                return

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
                if self.goto_pending and owner is self.goto_issuer:
                    return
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
        elif op == "wait":
            yield Wait("tick", self.ticks + st[1])
        elif op == "yield":
            yield Wait("tick", self.ticks + 1)
        elif op == "until":
            c = parse(st[1])
            if not truthy(self.eval(c, env, owner)):
                yield Wait("until", c, env)
        elif op == "press":
            yield Wait("press", st[1])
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
            self.goto_pending, self.goto_issuer = st[1], owner
            return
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
            return w.arg in self.held - self.prev
        return truthy(self.eval(w.arg, w.env, owner))

    def step(self, owner, gen_holder, idx):
        """Run a trail until it waits or ends; store it back."""
        g, w = gen_holder[idx]
        try:
            w = next(g) if w is None else g.send(None)
            gen_holder[idx] = (g, w)
        except StopIteration:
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

    def emit(self, event):
        for o in [self.scene] + self.owners():
            for i, h in enumerate(o.decl.get("handlers", [])):
                if h["on"] == ("event", event) and o.handlers[i] is None:
                    self.enter(o, i, {})

    def turn(self, o):
        for i, h in enumerate(o.decl.get("handlers", [])):
            if self.goto_pending:
                break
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
        if o.main is not None and not self.goto_pending:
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
                        for k, h in enumerate(x.decl.get("handlers", [])):
                            if h["on"][0] == "hit" and h["on"][1] == y.kind and x.handlers[k] is None:
                                env = {h["on"][2]: y}
                                if h.get("when") is None or truthy(self.eval(parse(h["when"]), env, x)):
                                    owner_env = env
                                    x.handlers[k] = (self.block(h["body"], x, owner_env, f"h{k}"), None)
                                    self.step(x, x.handlers, k)

    def overlap(self, a, b):
        # SPIKE CHOICE: hitboxes at floor(pos), sized by the sprite, strict overlap
        def box(o):
            w, h = o.decl.get("hitbox", o.decl["size"])
            return o.fields["pos.x"][0] >> 8, o.fields["pos.y"][0] >> 8, w, h
        ax, ay, aw, ah = box(a)
        bx, by, bw, bh = box(b)
        return ax < bx + bw and bx < ax + aw and ay < by + bh and by < ay + ah

    def poke(self, path, raw):
        """Set one compared field's raw value between ticks (a test's poke)."""
        head, _, rest = path.partition(".")
        if head == "vars":
            store, key = self.vars, rest
        else:
            m = re.fullmatch(r"(\w+)\[(\d+)\]\.(.+)", rest)
            assert head == "actors" and m, path
            kind, slot, key = m.group(1), int(m.group(2)), m.group(3)
            a = next(a for a in self.owners() if a.kind == kind and a.slot == slot)
            store = a.fields
        t = store[key][1]
        store[key] = (N.wrap(t, raw), t)

    def tick(self):
        for path, raw in self.pokes.get(self.ticks, []):          # before phase 1
            self.poke(path, raw)
        keys = self.script(self.ticks)
        self.prev, self.held = self.held, set(keys)            # phase 1
        self.goto_issuer = None
        for o in [self.scene] + self.owners():                    # phase 3
            if self.goto_pending:
                break
            self.turn(o)
        if not self.goto_pending:
            self.collisions()                                      # phase 4
        for a in self.actors:                                      # phase 5
            a.live = True
        if self.goto_pending:
            target, self.goto_pending = self.goto_pending, None
            self.start_scene(target)
        if self.disp:
            self.drain()
        self.ticks += 1                                            # phase 6 ends the tick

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
    o = ap.parse_args()
    prog, script, n, out = o.prog, o.script, int(o.ticks), o.out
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
