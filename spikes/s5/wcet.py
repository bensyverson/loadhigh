"""Static cycle bounds for a routine of a built ROM: the shortest and longest
path from its entry to its `ret`, summing each instruction's M-cycles along
the path (spikes/s5/opcodes.json, from `gbcli opcode`).

The lowered code is the pattern table's rows written out instruction by
instruction (patterns.md ▸ intro: "nothing is peephole-merged across rows"),
so the sum along a path is the sum of the rows' costs along it; where a row's
stated M disagrees with its own instructions, this model follows the
instructions (rows.py checks the rows that matter against the table).

A call costs its instruction plus the callee's bound, computed once per
callee (context-free: the callee's worst path is charged at every call site).
A loop needs a bound: `Analyzer(loops={label: (lo, hi)})` caps the visits of
the loop whose header sits at that label (a local label like `Touch.loop`, or
`Name+off`). An unbounded loop or an indirect jump with no annotation is an
error that names its address and nearest label, so nothing is guessed.
`fixed={label: (lo, hi)}` replaces a callee's analysis with given costs
(S3's SP-threaded drain, the HRAM DMA routine).
"""
import json, os, sys
from functools import lru_cache

HERE = os.path.dirname(os.path.abspath(__file__))
OPS = json.load(open(os.path.join(HERE, "opcodes.json")))
INF = float("inf")
sys.setrecursionlimit(200000)

COND_JR = {0x20, 0x28, 0x30, 0x38}
COND_JP = {0xC2, 0xCA, 0xD2, 0xDA}
COND_CALL = {0xC4, 0xCC, 0xD4, 0xDC}
COND_RET = {0xC0, 0xC8, 0xD0, 0xD8}
RST = {0xC7, 0xCF, 0xD7, 0xDF, 0xE7, 0xEF, 0xF7, 0xFF}


class Rom:
    def __init__(self, gb_path):
        self.data = open(gb_path, "rb").read()
        self.sym, self.names = {}, {}
        with open(gb_path[:-3] + ".sym") as f:
            for line in f:
                p = line.split()
                if len(p) != 2 or ":" not in p[0]:
                    continue
                bank, addr = p[0].split(":")
                a = int(addr, 16)
                if int(bank, 16) == 0 or a >= 0x8000:
                    self.sym[p[1]] = a
                    if a < 0x8000:
                        self.names.setdefault(a, p[1])
        self._sorted = sorted(self.names)

    def addr(self, label):
        if label.startswith("$"):
            return int(label[1:], 16)
        if "+" in label:
            base, off = label.split("+")
            return self.sym[base] + int(off, 0)
        return self.sym[label]

    def near(self, a):
        if a >= 0x8000:
            return f"${a:04X}"
        best = None
        for x in self._sorted:
            if x > a:
                break
            best = x
        return f"{self.names[best]}+{a - best}" if best is not None else f"${a:04X}"

    def decode(self, pc):
        """(m_taken, m_not, length, kind, target): kind is one of seq, jr, jrc,
        jp, jpc, call, callc, ret, retc, jphl, rst, halt."""
        op = self.data[pc]
        if op == 0xCB:
            e = OPS["cb"][self.data[pc + 1]]
            return e["m"], e["m"], 2, "seq", None
        e = OPS["base"][op]
        m, mn, n = e["m"], e.get("m_n", e["m"]), e["bytes"]
        if op == 0x18 or op in COND_JR:
            d = self.data[pc + 1]
            t = pc + 2 + (d - 256 if d > 127 else d)
            return m, mn, n, ("jr" if op == 0x18 else "jrc"), t
        if op == 0xC3 or op in COND_JP or op == 0xCD or op in COND_CALL:
            t = self.data[pc + 1] | self.data[pc + 2] << 8
            kind = {0xC3: "jp", 0xCD: "call"}.get(op) or ("jpc" if op in COND_JP else "callc")
            return m, mn, n, kind, t
        if op in (0xC9, 0xD9):
            return m, mn, n, "ret", None
        if op in COND_RET:
            return m, mn, n, "retc", None
        if op == 0xE9:
            return m, mn, n, "jphl", None
        if op in RST:
            return m, mn, n, "rst", op & 0x38
        if op in (0x76, 0x10):
            return m, mn, n, "halt", None
        return m, mn, n, "seq", None


class Unbounded(Exception):
    pass


class Analyzer:
    def __init__(self, rom, loops=None, fixed=None, indirect=None, dead=()):
        self.rom = rom
        # dead: traps that never return (an overflow's jr @); no path goes there
        self.dead = {rom.addr(k) for k in dead if k in rom.sym}
        self.loops = {rom.addr(k): v for k, v in (loops or {}).items()}
        self.fixed = {rom.addr(k): v for k, v in (fixed or {}).items()}
        # indirect: {label of a `jp hl`/`rst` site: [target labels]}
        self.indirect = {rom.addr(k): [rom.addr(t) for t in v] for k, v in (indirect or {}).items()}
        self.memo = {}
        self.picks = {}
        self.missing = None

    # -- the routine's control-flow graph, instruction by instruction ------
    def _succ(self, pc):
        """[(next_pc or None for exit, edge M, callee or None)]."""
        return [e for e in self._succ1(pc) if e[0] not in self.dead and e[2] not in self.dead]

    def _succ1(self, pc):
        m, mn, n, kind, t = self.rom.decode(pc)
        nxt = pc + n
        if kind == "seq":
            return [(nxt, m, None)]
        if kind == "jr" or kind == "jp":
            return [(t, m, None)]
        if kind in ("jrc", "jpc"):
            return [(t, m, None), (nxt, mn, None)]
        if kind == "call":
            return [(nxt, m, t)]
        if kind == "callc":
            return [(nxt, m, t), (nxt, mn, None)]
        if kind == "ret":
            return [(None, m, None)]
        if kind == "retc":
            return [(None, m, None), (nxt, mn, None)]
        if kind == "rst" and t != 0x08:
            return [(nxt, m, t)]
        if pc in self.indirect:    # jp hl, or rst $08 (= jp hl): each target is a tail
            extra = m + (1 if kind == "rst" else 0)
            return [(x, extra, None) for x in self.indirect[pc]]
        raise Unbounded(f"indirect jump at {self.rom.near(pc)} with no annotation")

    def _graph(self, entry, stop=None):
        succ, order, seen = {}, [], set()
        stack = [entry]
        while stack:
            pc = stack.pop()
            if pc in seen or pc == stop:
                continue
            seen.add(pc)
            order.append(pc)
            succ[pc] = self._succ(pc)
            for s, _, _ in succ[pc]:
                if s is not None and s not in seen:
                    stack.append(s)
        return succ

    def _loops(self, entry, succ):
        """Back edges by DFS; the natural loop body of each header."""
        back, color = set(), {}
        stack = [(entry, iter(succ[entry]))]
        color[entry] = 1
        while stack:
            pc, it = stack[-1]
            for s, _, _ in it:
                if s is None or s not in succ:
                    continue
                if color.get(s) == 1:
                    back.add((pc, s))
                elif s not in color:
                    color[s] = 1
                    stack.append((s, iter(succ[s])))
                    break
            else:
                color[pc] = 2
                stack.pop()
        pred = {}
        for a, ss in succ.items():
            for s, _, _ in ss:
                if s is not None:
                    pred.setdefault(s, set()).add(a)
        body = {}
        for t, h in back:
            nodes, work = {h, t}, [t]
            while work:
                x = work.pop()
                for p in pred.get(x, ()):
                    if p not in nodes:
                        nodes.add(p)
                        work.append(p)
            body.setdefault(h, set()).update(nodes)
        for h in body:
            if h not in self.loops:
                if self.missing is None:
                    raise Unbounded(f"loop at {self.rom.near(h)} has no bound")
                self.missing.add(self.rom.near(h))    # survey mode: assume one visit
                self.loops[h] = (1, 1)
        return back, body

    # -- bounds ------------------------------------------------------------
    def bound(self, label_or_addr, mode="max", stop=None):
        """Shortest ("min") or longest ("max") path from the entry to its
        `ret`; with `stop`, to the first arrival at that label instead (a
        gbcli `measure FROM..TO` span), where a `ret` before it is no path."""
        entry = label_or_addr if isinstance(label_or_addr, int) else self.rom.addr(label_or_addr)
        stop = self.rom.addr(stop) if isinstance(stop, str) else stop
        key = (entry, mode, stop)
        if key in self.memo:
            return self.memo[key]
        if entry in self.fixed:
            lo, hi = self.fixed[entry]
            self.memo[key] = hi if mode == "max" else lo
            return self.memo[key]
        succ = self._graph(entry, stop)
        back, body = self._loops(entry, succ)
        best = max if mode == "max" else min
        worst = -INF if mode == "max" else INF

        totals = {h: v[2] for h, v in self.loops.items() if len(v) > 2 and h in body}
        pick = {}

        @lru_cache(maxsize=None)
        def go(pc, state):
            d = {k: v for k, v in state if not isinstance(k, tuple)}
            tot = {k: v for k, v in state if isinstance(k, tuple)}
            out = worst

            def take(v, edge):
                nonlocal out
                if best(out, v) != out or out in (INF, -INF):
                    out = v
                    pick[(pc, state)] = edge
            for s, m, callee in succ[pc]:
                if callee is not None and callee == stop:   # the span ends on the callee's entry
                    take(m, (None, None, None))
                    continue
                cost = m + (self.bound(callee, mode) if callee is not None else 0)
                if s is None and stop is not None:
                    continue
                if s is not None and s == stop:
                    take(cost, (None, None, callee))
                    continue
                if s is None:
                    if all(d[h] >= self.loops[h][0] for h in d):
                        take(cost, (None, None, callee))
                    continue
                nd = dict(d)
                ok = True
                for h in list(nd):
                    if s not in body[h]:          # leaving loop h
                        if nd[h] < self.loops[h][0]:
                            ok = False
                        del nd[h]
                if not ok:
                    continue
                nt = dict(tot)
                if s in body:
                    if (pc, s) in back:
                        nd[s] = nd.get(s, 1) + 1
                        if nd[s] > self.loops[s][1]:
                            continue
                    elif s not in nd:
                        nd[s] = 1
                    if s in totals:          # a cap on the header's visits per call
                        nt[("t", s)] = nt.get(("t", s), 0) + 1
                        if nt[("t", s)] > totals[s]:
                            continue
                st = sorted(nd.items()) + sorted(nt.items())
                take(cost + go(s, tuple(st)), (s, tuple(st), callee))
            return out

        init = ((entry, 1),) if entry in body else ()
        if entry in totals:
            init = init + ((("t", entry), 1),)
        r = go(entry, init)
        if r in (INF, -INF):
            raise Unbounded(f"no feasible path through {self.rom.near(entry)}")
        self.memo[key] = r
        self.picks[key] = (pick, entry, init)
        return r

    def trace(self, label_or_addr, mode="max", stop=None):
        """The chosen path's calls: {callee: [count, M each]}, and the path's
        own instruction M outside them."""
        entry = label_or_addr if isinstance(label_or_addr, int) else self.rom.addr(label_or_addr)
        stop = self.rom.addr(stop) if isinstance(stop, str) else stop
        total = self.bound(entry, mode, stop)
        if (entry, mode, stop) not in self.picks:
            return {}, total
        pick, pc, state = self.picks[(entry, mode, stop)]
        calls, own = {}, total
        while pc is not None:
            s, st, callee = pick[(pc, state)]
            if callee is not None:
                c = self.bound(callee, mode)
                name = self.rom.near(callee)
                calls.setdefault(name, [0, c])[0] += 1
                own -= c
            pc, state = s, st
        return calls, own

    def span(self, label_or_addr, stop=None):
        return self.bound(label_or_addr, "min", stop), self.bound(label_or_addr, "max", stop)


def call_return(rom, from_label, callee):
    """The address just after the first `call callee` at or after from_label:
    the TO of a `gbcli measure callee..TO` span for that call site."""
    pc, target = rom.addr(from_label), rom.addr(callee)
    for _ in range(4000):
        m, mn, n, kind, t = rom.decode(pc)
        if kind in ("call", "callc") and t == target:
            return pc + n
        pc += n
    raise KeyError(f"no call {callee} after {from_label}")


def rst_sites(rom, label, stop_kind="ret"):
    """The `rst $08` (jp hl) sites of a compiled walk routine, in order, up to
    its closing `ret` (the CW_R/CW_T macros leave no labels of their own)."""
    pc, out = rom.addr(label), []
    while True:
        m, mn, n, kind, t = rom.decode(pc)
        if kind == "rst" and t == 0x08:
            out.append(pc)
        if kind == "ret":
            return out
        pc += n
