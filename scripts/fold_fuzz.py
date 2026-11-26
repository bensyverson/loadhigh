#!/usr/bin/env python3
"""Differential fuzz of the constant folder's `fn` evaluation (leaf 16wyem).

Generates a game whose `let` tables are built by random `fn`s (lets, ifs,
returns, comparisons, shifts, min/max/abs/sign, casts, wrap and saturating
operators over u8/i8/u16/i16), then checks the folded ROM against the
interpreter: `ldh test --on rom` runs the interpreter beside the ROM tick by
tick and fails on the first field that differs. A program whose interpreter
faults at power-on must be refused by `ldh build`, never built with a folded
value (D-LET-FAULTS).

  python3 -I scripts/fold_fuzz.py [--seeds 0-40] [--ldh target/debug/ldh]

Needs LDH_GBCLI. Prints one line per seed and exits 1 on a divergence.
"""

import argparse
import os
import random
import subprocess
import sys
import tempfile

INTS = ["u8", "i8", "u16", "i16"]
RANGE = {"u8": (0, 255), "i8": (-128, 127), "u16": (0, 65535), "i16": (-32768, 32767)}


class Gen:
    def __init__(self, rng):
        self.rng = rng
        self.vars = []  # (name, type)
        self.n = 0

    def lit(self, ty):
        lo, hi = RANGE[ty]
        r = self.rng
        pick = r.choice(["small", "edge", "any"])
        if pick == "small":
            v = r.randint(max(lo, -4), min(hi, 9))
        elif pick == "edge":
            v = r.choice([lo, hi, lo + 1, hi - 1, 0 if lo <= 0 else lo, 127, 128, 255, 256])
            v = max(lo, min(hi, v))
        else:
            v = r.randint(lo, hi)
        return f"({v} as {ty})"

    def expr(self, ty, d):
        r = self.rng
        cands = [v for v, t in self.vars if t == ty]
        if d <= 0 or r.random() < 0.15:
            if cands and r.random() < 0.7:
                return r.choice(cands)
            return self.lit(ty)
        k = r.choice(
            ["arith", "wrap", "wrap", "sat", "bit", "shift", "ifx", "cast", "minmax", "abs", "sign", "neg", "var"]
        )
        e = lambda t=ty: self.expr(t, d - 1)
        if k == "arith":
            op = r.choice(["+", "-", "*", "/", "%"])
            if op in "/%":
                return f"({e()} {op} {r.randint(1, 9)})"
            return f"({e()} {op} {e()})"
        if k == "wrap":
            return f"({e()} {r.choice(['+%', '-%', '*%'])} {e()})"
        if k == "sat" and RANGE[ty][0] < 0:
            k = "wrap"
        if k == "sat":
            return f"({e()} {r.choice(['+|', '-|'])} {e()})"
        if k == "bit":
            return f"({e()} {r.choice(['&', '|', '^'])} {e()})"
        if k == "shift":
            bits = int(ty[1:])
            cnt = str(r.choice([0, 1, 3, bits // 2, bits - 1, bits - 2])) if r.random() < 0.7 else f"({self.expr('u8', d - 1)} % {bits})"
            return f"({e()} {r.choice(['<<', '>>'])} {cnt})"
        if k == "ifx":
            return f"(if {self.cond(d - 1)} {{ {e()} }} else {{ {e()} }})"
        if k == "cast":
            src = r.choice(INTS)
            return self.cast(self.expr(src, d - 1), src, ty)
        if k == "minmax":
            return f"{r.choice(['min', 'max'])}({e()}, {e()})"
        if k == "abs":
            if RANGE[ty][0] < 0:
                return f"abs({e()})"
            return e()
        if k == "sign":
            src = r.choice([t for t in INTS if RANGE[t][0] < 0])
            if RANGE[ty][0] < 0:
                return f"(sign({self.expr(src, d - 1)}) as {ty})"
            return e()
        if k == "neg":
            if RANGE[ty][0] < 0:
                return f"(-{e()})"
            return e()
        return e()

    def cast(self, x, src, ty):
        lo, hi = max(RANGE[ty][0], RANGE[src][0]), min(RANGE[ty][1], RANGE[src][1])
        if (lo, hi) != RANGE[src]:
            x = f"min(max({x}, ({lo} as {src})), ({hi} as {src}))"
        return f"({x} as {ty})"

    def cond(self, d):
        r = self.rng
        k = r.choice(["cmp", "cmp", "and", "or", "not"])
        if k == "cmp" or d <= 0:
            t = r.choice(INTS)
            t2 = t if r.random() < 0.6 else r.choice(INTS)
            rhs = self.expr(t, d) if t2 == t else f"({self.expr(t2, d)} as {t2})"
            return f"({self.expr(t, d)} {r.choice(['<', '<=', '>', '>=', '==', '!='])} {rhs})"
        if k == "not":
            return f"(!{self.cond(d - 1)})"
        return f"({self.cond(d - 1)} {'&&' if k == 'and' else '||'} {self.cond(d - 1)})"

    def body(self, ret, params):
        r = self.rng
        self.vars = list(params)
        out = []
        for _ in range(r.randint(0, 3)):
            t = r.choice(INTS)
            self.n += 1
            nm = f"l{self.n}"
            out.append(f"  let {nm} = {self.expr(t, 3)}")
            # a let's type is its value's: annotate through a cast to keep it exact
            out[-1] = f"  let {nm}: {t} = {self.expr(t, 3)}"
            self.vars.append((nm, t))
        for _ in range(r.randint(0, 2)):
            out.append(f"  if {self.cond(2)} {{ return {self.expr(ret, 3)} }}")
        out.append(f"  return {self.expr(ret, 3)}")
        return "\n".join(out)


def program(seed):
    rng = random.Random(seed)
    g = Gen(rng)
    fns, tables, reads = [], [], []
    for k in range(rng.randint(1, 3)):
        ret = rng.choice(INTS)
        pty = rng.choice(["u8", "i8", "u16", "i16"])
        params = [("p", pty)]
        if rng.random() < 0.5:
            params.append(("q", rng.choice(INTS)))
        sig = ", ".join(f"{n}: {t}" for n, t in params)
        fns.append(f"fn f{k}({sig}) -> {ret} {{\n{g.body(ret, params)}\n}}")
        n = rng.choice([8, 40, 200, 256, 257, 300])
        # the argument: the loop index narrowed or widened to each parameter
        args = []
        for i, (_, t) in enumerate(params):
            a = "i" if i == 0 else "(i % 7)"
            if t in ("u8", "i8"):
                a = f"(({a}) as u16 % {128 if t == 'i8' else 256}) as {t}"
            elif t == "u16":
                a = f"({a}) as u16 * {rng.choice([1, 1, 3, 251])}" if n < 300 else f"({a}) as u16"
            else:
                a = f"(({a}) as i16 - {n // 2}) * {rng.choice([1, 7, 100])}"
            args.append(a)
        tables.append(f"let T{k}: {ret}[{n}] = [for i in 0..{n}: f{k}({', '.join(args)})]")
        reads.append((k, ret, n))
    vs = "\n".join(f"var o{k}: {t} = 0" for k, t, _ in reads)
    rd = "\n".join(f"    o{k} = T{k}[(t % {n}) as u16]" for k, _, n in reads)
    src = f"""game Fz {{ target: dmg, edition: 1 }}
{chr(10).join(fns)}
{chr(10).join(tables)}
{vs}
var t: u16 = 0
scene S {{
  every frame {{
{rd}
    t += 1
  }}
  loop {{ yield }}
}}
start S
"""
    ticks = max(n for _, _, n in reads) + 2
    return src, ticks


def run(cmd, env):
    return subprocess.run(cmd, capture_output=True, text=True, env=env, timeout=600)


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--seeds", default="0-20")
    ap.add_argument("--ldh", default="target/debug/ldh")
    ap.add_argument("--keep", default="")
    a = ap.parse_args()
    lo, hi = (int(x) for x in a.seeds.split("-"))
    env = dict(os.environ)
    bad = 0
    for seed in range(lo, hi + 1):
        src, ticks = program(seed)
        d = a.keep or tempfile.mkdtemp(prefix="foldfuzz")
        d = os.path.join(d, f"s{seed}")
        os.makedirs(d, exist_ok=True)
        open(os.path.join(d, "fz.ldh"), "w").write(src)
        open(os.path.join(d, "tests.ldh"), "w").write(
            f'test F1 "agree" {{\n  tick {ticks}\n}}\n'
        )
        chk = run([a.ldh, "check", d], env)
        if chk.returncode != 0:
            print(f"seed {seed}: generator error: {chk.stdout.strip()[:200]} {chk.stderr.strip()[:200]}")
            continue
        interp = run([a.ldh, "run", d, "--logic-ticks", str(ticks)], env)
        faults = "debug check" in interp.stdout + interp.stderr
        build = run([a.ldh, "build", d, "--out", os.path.join(d, "out.gb")], env)
        if faults:
            if build.returncode == 0:
                bad += 1
                print(f"seed {seed}: FINDING interpreter faults but ROM builds ({d})")
            else:
                print(f"seed {seed}: faults, refused")
            continue
        if build.returncode != 0:
            print(f"seed {seed}: valid program refused ({d}): {(build.stdout + build.stderr).strip()[:300]}")
            continue
        t = run([a.ldh, "test", d, "--on", "rom"], env)
        ok = t.returncode == 0 and "1 pass, 0 fail, 0 diverged" in t.stdout
        if not ok:
            bad += 1
            print(f"seed {seed}: FINDING {t.stdout.strip()[-400:]} ({d})")
        else:
            print(f"seed {seed}: agree")
    sys.exit(1 if bad else 0)


if __name__ == "__main__":
    main()
