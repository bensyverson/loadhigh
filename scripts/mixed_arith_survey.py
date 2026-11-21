"""Counts the arithmetic sites of the corpus by operand-type pair and 04 §6 row.

For question 384 (the hard line on mixed-type arithmetic, rulings ▸ Fifty-first
round 8). Runs `crates/ldh-check/examples/mixed_arith.rs` over the corpus
programs (fixtures/parse/s4/*.ldh and fixtures/programs/*.ldh, what corpus_survey.sh
covers), the std modules (crates/ldh-std/std/*.ldh), the help examples
(crates/ldh-help/text, every ```ldh and ```ldh fixed block; a failing block is
meant to fail and is left out) and the design parts' ```ldh blocks
(project/design/*.md; a block that does not parse alone is skipped, and a block
identical to an earlier source is counted once). Each file or block is checked
alone, as `ldh check` checks it.

    python3 -I scripts/mixed_arith_survey.py            # the tables
    python3 -I scripts/mixed_arith_survey.py --list ROW  # the sites of a row
    python3 -I scripts/mixed_arith_survey.py --tsv       # every classified site
    python3 -I scripts/mixed_arith_survey.py --vectors   # S2's numeric vectors it changes

ROW is a row name the tables print (`signedness`, `width`, `int-fixed`,
`fx-px`, `widen-sub`, `widen-mul`, `const`, or `affected` for every site the
hard line changes). `--bin PATH` runs a built example instead of `cargo run`.
"""

import argparse
import collections
import hashlib
import json
import os
import re
import subprocess
import sys
import tempfile
from dataclasses import dataclass, field

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))

INT_TYPES = {"u8": (False, 8), "i8": (True, 8), "u16": (False, 16),
             "i16": (True, 16), "u32": (False, 32), "i32": (True, 32)}
FIXED = {"fx", "px"}
# A `Dir` is a unit `v2` in arithmetic (question 402 (a)).
VECTOR_COMPONENT = {"v2": "px", "vel2": "fx", "Dir": "px"}
ARITH_OPS = {"+", "-", "*", "/", "%", "+|", "-|", "&", "|", "^"}
# Rows whose operands are two different typed numbers: what the hard line refuses.
MIXED_ROWS = ("signedness", "width", "int-fixed", "fx-px")


# ---- parsing the example's rows ------------------------------------------

@dataclass
class Operand:
    ty: str            # a type name, `lit` for an integer literal, `litfx`, or `?`
    literal: bool = False
    const: bool = False
    value: int = None  # an integer literal's value, when it is one number

    @property
    def number(self):
        return self.ty in INT_TYPES or self.ty in FIXED or self.ty in ("lit", "litfx")


def parse_operand(text):
    """`u8`, `lit(5)`, `lit(-4)`, `lit(fx)`, `lit(2*3)`, `const(u8)`, `?` -> Operand."""
    m = re.fullmatch(r"lit\((.*)\)", text)
    if m:
        inner = m.group(1)
        if inner == "fx":
            return Operand("litfx", literal=True)
        try:
            value = int(inner, 0)
        except ValueError:
            value = None
        return Operand("lit", literal=True, value=value)
    m = re.fullmatch(r"const\((.*)\)", text)
    if m:
        inner = parse_operand(m.group(1)) if m.group(1) != "lit" else Operand("lit", literal=True)
        inner.const = True
        return inner
    if text == "lit":
        return Operand("lit", literal=True)
    return Operand(text)


@dataclass
class Site:
    path: str
    line: int
    kind: str          # bin, cmp, call, compound
    op: str
    operands: list
    result: str
    context: str
    text: str
    group: str = ""
    row: str = ""
    widen: str = ""    # `sub` or `mul` where 04 §6's widening row types it
    lit: bool = False  # a literal operand took the other side's type
    vector: bool = False
    stored: str = ""   # where a widened result goes


def parse_rows(text):
    """The example's output -> (sites, files {path: errors}, skipped {path: reason})."""
    sites, files, skipped = [], {}, {}
    for line in text.splitlines():
        parts = line.split("\t")
        if parts[0] == "file" and len(parts) == 3:
            files[parts[1]] = int(parts[2])
        elif parts[0] == "skip" and len(parts) == 3:
            skipped[parts[1]] = parts[2]
        elif parts[0] == "site" and len(parts) == 9:
            _, path, ln, kind, op, ops, result, ctx, src = parts
            sites.append(Site(path, int(ln), kind, op,
                              [parse_operand(o) for o in ops.split(",") if o],
                              result, ctx, src))
    return sites, files, skipped


# ---- 04 §6's rows ---------------------------------------------------------

def pair_row(a, b):
    """The 04 §6 row two operand types meet in, before any widening rule.

    Returns (row, literal_adapted, vector). Rows: `unknown`, `literals`,
    `non-numeric`, `same`, `width`, `signedness`, `int-fixed`, `fx-px`,
    `literal-fixed` (a bare literal beside fx/px).
    """
    vector = False
    ta, tb = a.ty, b.ty
    if ta in VECTOR_COMPONENT or tb in VECTOR_COMPONENT:
        vector = True
        ta = VECTOR_COMPONENT.get(ta, ta)
        tb = VECTOR_COMPONENT.get(tb, tb)
        if a.ty == b.ty:
            return "same", False, True
    if "?" in (ta, tb):
        return "unknown", False, vector
    na = ta in INT_TYPES or ta in FIXED or ta in ("lit", "litfx")
    nb = tb in INT_TYPES or tb in FIXED or tb in ("lit", "litfx")
    if not (na and nb):
        return "non-numeric", False, vector
    la, lb = ta in ("lit", "litfx"), tb in ("lit", "litfx")
    if la and lb:
        return "literals", False, vector
    if la or lb:
        lit, other = (ta, tb) if la else (tb, ta)
        if other in FIXED or lit == "litfx":
            return ("literal-fixed" if other in FIXED else "int-fixed-literal"), True, vector
        return "same", True, vector
    if ta == tb:
        return "same", False, vector
    if ta in FIXED and tb in FIXED:
        return "fx-px", False, vector
    if ta in FIXED or tb in FIXED:
        return "int-fixed", False, vector
    (sa, wa), (sb, wb) = INT_TYPES[ta], INT_TYPES[tb]
    if sa == sb:
        return "width", False, vector
    return "signedness", False, vector


def int_type_of(a, b):
    """The integer type a pair's arithmetic starts from, a literal taking the
    other side's: None if neither side is a typed integer."""
    for t in (a.ty, b.ty):
        if t in INT_TYPES:
            return t
    return None


def widen_rule(op, a, b):
    """`sub` or `mul` where 04 §6's widening `-` or `*` row types `a op b`."""
    if op not in ("-", "*"):
        return ""
    tys = (a.ty, b.ty)
    # Only integers and integer literals; two literals fold exactly.
    if any(t not in INT_TYPES and t != "lit" for t in tys):
        return ""
    ints = [t for t in tys if t in INT_TYPES]
    if not ints:
        return ""
    if op == "*":
        # `u32`/`i32` stay, wrapping: no width above them.
        return "" if max(INT_TYPES[t][1] for t in ints) == 32 else "mul"
    # A literal takes the other side's type, so `j - 1` on a `u8` is unsigned too.
    return "sub" if all(not INT_TYPES[t][0] for t in ints) else ""


RANK = ["unknown", "non-numeric", "literals", "same", "literal-fixed",
        "int-fixed-literal", "width", "fx-px", "int-fixed", "signedness"]


def classify(site):
    """Sets the site's row, widening rule, literal and vector flags."""
    ops = site.operands
    if len(ops) < 2:
        site.row = "unknown"
        return site
    if site.kind == "call" and site.op == "clamp" or len(ops) > 2:
        rows = [pair_row(x, y) for i, x in enumerate(ops) for y in ops[i + 1:]]
        # The furthest-apart pair decides, with its own literal flag.
        site.row, site.lit, _ = max(rows, key=lambda r: RANK.index(r[0]))
        site.vector = any(r[2] for r in rows)
    else:
        a, b = ops
        site.row, site.lit, site.vector = pair_row(a, b)
        if site.kind == "bin" and site.op in ("-", "*"):
            site.widen = widen_rule(site.op, a, b)
    if affected(site):
        site.stored = stored(site)
    return site


def stored(site):
    """Where a widened result goes: `cast:T`, `min/max>cast:T`, `untyped let`,
    `store:T`, `operand`, `compared`, `index`, `argument`, or `other`."""
    if site.kind == "compound":
        return "the place"
    steps = site.context.split(">")
    first = steps[0]
    if first.startswith("cast:"):
        return first
    if first.startswith("arg:") and first[4:] in ("min", "max", "clamp"):
        rest = [s for s in steps[1:] if not s.startswith("arg:")]
        return f"{first[4:]}>" + (rest[0] if rest else "?")
    if first == "let:-":
        return "untyped let"
    for p in ("let:", "assign:", "field:", "compound:"):
        if first.startswith(p):
            return "store:" + first[len(p):]
    if first.startswith("operand:"):
        op = first[len("operand:"):]
        return "compared" if op in ("<", ">", "<=", ">=", "==", "!=") else "operand"
    if first == "IndexExpr":
        return "index"
    if first == "return":
        return "return"
    if first == "TupleExpr":
        return "tuple"
    if first.startswith("arg:"):
        return "argument"
    return "other"


def cause(site):
    """Why the hard line changes an affected site: `widen-sub`, `widen-mul`,
    or its mixed row (a widening row on mixed types is named by the row)."""
    if site.row in MIXED_ROWS:
        return site.row
    return f"widen-{site.widen}"


def affected(site):
    """Whether the hard line, read literally, changes the site: two different
    typed numbers, or a widening row (which then keeps the operands' type)."""
    if site.widen:
        return True
    return site.row in MIXED_ROWS


# ---- the inputs -----------------------------------------------------------

FENCE = re.compile(r"^(\s*)```ldh(?:\s+(\S+).*)?\s*$")
CLOSE = re.compile(r"^\s*```\s*$")


def md_blocks(text):
    """The ```ldh and ```ldh fixed blocks of a Markdown text, as (line, code),
    `line` the 1-based line of the first code line; failing blocks are left out."""
    out, lines, i = [], text.split("\n"), 0
    while i < len(lines):
        m = FENCE.match(lines[i])
        if not m:
            i += 1
            continue
        indent, tag = m.group(1), m.group(2)
        j, body = i + 1, []
        while j < len(lines) and not CLOSE.match(lines[j]):
            ln = lines[j]
            body.append(ln[len(indent):] if ln.startswith(indent) else ln.lstrip())
            j += 1
        if tag in (None, "fixed"):
            out.append((i + 2, "".join(b + "\n" for b in body)))
        i = j + 1
    return out


def inputs():
    """(group, origin path, first line, source) for every program and block."""
    def glob(d, ext):
        full = os.path.join(ROOT, d)
        names = []
        for base, _, fs in os.walk(full):
            names += [os.path.join(base, f) for f in fs if f.endswith(ext)]
        return sorted(names)

    for d in ("fixtures/parse/s4", "fixtures/programs"):
        for p in glob(d, ".ldh"):
            yield "corpus", p, 1, open(p, encoding="utf-8").read()
    for p in glob("crates/ldh-std/std", ".ldh"):
        yield "std", p, 1, open(p, encoding="utf-8").read()
    for group, d in (("help", "crates/ldh-help/text"), ("design", "project/design")):
        for p in glob(d, ".md"):
            for line, code in md_blocks(open(p, encoding="utf-8").read()):
                yield group, p, line, code


def run(bin_path):
    """Writes every input to a scratch directory, runs the example, and maps its
    rows back to their origins. Returns (sites, files, skipped, dupes)."""
    seen, origin, files = set(), {}, []
    dupes = 0
    tmp = tempfile.mkdtemp(prefix="mixed-arith-")
    for n, (group, path, line, code) in enumerate(inputs()):
        digest = hashlib.sha256(code.encode()).hexdigest()
        if digest in seen:
            dupes += 1
            continue
        seen.add(digest)
        name = os.path.join(tmp, f"{n:04d}.ldh")
        with open(name, "w", encoding="utf-8") as f:
            f.write(code)
        origin[name] = (group, os.path.relpath(path, ROOT), line)
        files.append(name)
    cmd = [bin_path] if bin_path else ["cargo", "run", "-q", "-p", "ldh-check",
                                       "--example", "mixed_arith", "--"]
    out = subprocess.run(cmd + files, cwd=ROOT, capture_output=True, text=True, check=True).stdout
    for name in files:
        os.remove(name)
    os.rmdir(tmp)
    sites, checked, skipped = parse_rows(out)
    for s in sites:
        group, path, first = origin[s.path]
        s.group, s.path, s.line = group, path, first + s.line - 1
    checked = {origin[k]: v for k, v in checked.items()}
    skipped = {origin[k]: v for k, v in skipped.items()}
    return sites, checked, skipped, dupes


# ---- the report -----------------------------------------------------------

GROUPS = ("corpus", "std", "help", "design")


def tables(sites, checked, skipped, dupes):
    """The report's tables as text."""
    out = []
    w = out.append
    by_group = collections.Counter(g for g, _, _ in checked)
    skip_group = collections.Counter(g for g, _, _ in skipped)
    errs = collections.Counter(g for (g, _, _), e in checked.items() if e)
    w("## Inputs")
    w("")
    w("| group | checked | with checker errors | skipped (syntax) |")
    w("|---|---|---|---|")
    for g in GROUPS:
        w(f"| {g} | {by_group[g]} | {errs[g]} | {skip_group[g]} |")
    w(f"\n{dupes} blocks identical to an earlier input were counted once.\n")

    w("## Sites by kind and row (typed / literal operand)")
    w("")
    rows = ["same", "width", "signedness", "int-fixed", "fx-px", "literal-fixed",
            "int-fixed-literal", "literals", "non-numeric", "unknown"]
    kinds = ["bin", "cmp", "call", "compound"]
    w("| row | " + " | ".join(kinds) + " | total |")
    w("|---|" + "---|" * (len(kinds) + 1))
    for r in rows:
        cells, total = [], [0, 0]
        for k in kinds:
            t = sum(1 for s in sites if s.kind == k and s.row == r and not s.lit)
            li = sum(1 for s in sites if s.kind == k and s.row == r and s.lit)
            total[0] += t
            total[1] += li
            cells.append(f"{t} / {li}")
        w(f"| {r} | " + " | ".join(cells) + f" | {total[0]} / {total[1]} |")
    w(f"\n{len(sites)} sites in all.\n")

    w("## Sites by group: mixed rows, widening rows, affected")
    w("")
    w("| group | sites | signedness | width | int-fixed | fx-px | widen-sub | widen-mul | affected |")
    w("|---|---|---|---|---|---|---|---|---|")
    for g in GROUPS + ("all",):
        ss = [s for s in sites if g == "all" or s.group == g]
        c = lambda f: sum(1 for s in ss if f(s))
        w(f"| {g} | {len(ss)} | " + " | ".join(str(c(lambda s, r=r: s.row == r and not s.lit))
                                           for r in MIXED_ROWS)
          + f" | {c(lambda s: s.widen == 'sub')} | {c(lambda s: s.widen == 'mul')}"
          + f" | {c(affected)} |")
    w("")

    w("## Typed pairs in the mixed rows (by kind)")
    w("")
    pairs = collections.Counter(
        (s.row, s.kind, s.op if s.kind != "cmp" else "cmp",
         ",".join(o.ty for o in s.operands))
        for s in sites if s.row in MIXED_ROWS and not s.lit)
    w("| row | kind | op | operand types | sites |")
    w("|---|---|---|---|---|")
    for (r, k, op, tys), n in sorted(pairs.items(), key=lambda kv: (kv[0][0], -kv[1])):
        w(f"| {r} | {k} | `{op}` | {tys} | {n} |")
    w("")

    w("## Affected sites: where the result goes")
    w("")
    wide = collections.Counter((cause(s), "lit" if s.lit else "typed", s.stored)
                               for s in sites if affected(s))
    w("| cause | operands | goes to | sites |")
    w("|---|---|---|---|")
    for (r, l, st), n in sorted(wide.items(), key=lambda kv: (kv[0][0], kv[0][1], -kv[1])):
        w(f"| {r} | {l} | {st} | {n} |")
    w("")

    w("## Top-level constants as operands (question 380)")
    w("")
    consts = collections.Counter((",".join(o.ty for o in s.operands if o.const), s.row)
                                 for s in sites if any(o.const for o in s.operands))
    w("| constant's type | row | sites |")
    w("|---|---|---|")
    for (t, r), n in sorted(consts.items(), key=lambda kv: -kv[1]):
        w(f"| {t} | {r} | {n} |")
    return "\n".join(out)


def vector_counts(lines):
    """S2's numeric vectors (fixtures/traces/numeric/vectors.jsonl) by what the
    hard line does to them: `arith` in all, `same` (operands and result one
    type), `widened` (one type in, a wider type out), `mixed` (two types),
    `mixed <row>` by pair_row, and each other kind by name."""
    c = collections.Counter()
    for line in lines:
        if not line.strip():
            continue
        v = json.loads(line)
        if v.get("kind") != "arith":
            c[v.get("kind")] += 1
            continue
        c["arith"] += 1
        ta, tb, tc = v["ta"], v["tb"], v["tc"]
        if ta != tb:
            c["mixed"] += 1
            c["mixed " + pair_row(Operand(ta), Operand(tb))[0]] += 1
        elif tc != ta:
            c["widened"] += 1
        else:
            c["same"] += 1
    return c


def select(sites, row):
    if row == "affected":
        return [s for s in sites if affected(s)]
    if row in ("widen-sub", "widen-mul"):
        return [s for s in sites if s.widen == row[6:]]
    if row == "const":
        return [s for s in sites if any(o.const for o in s.operands)]
    return [s for s in sites if s.row == row and not s.lit]


def site_line(s):
    ops = ",".join(("const " if o.const else "") + (o.ty if not o.literal else "lit") for o in s.operands)
    extra = f" widen={s.widen} -> {s.stored}" if s.widen else ""
    return f"{s.path}:{s.line}\t{s.kind} {s.op}\t{ops} -> {s.result}{extra}\t{s.text}"


def main(argv=None):
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--bin", help="a built mixed_arith example to run instead of cargo run")
    ap.add_argument("--list", metavar="ROW", help="print the sites of ROW")
    ap.add_argument("--tsv", action="store_true", help="print every classified site")
    ap.add_argument("--vectors", action="store_true",
                    help="count S2's numeric vectors the hard line changes")
    args = ap.parse_args(argv)
    if args.vectors:
        path = os.path.join(ROOT, "fixtures/traces/numeric/vectors.jsonl")
        with open(path, encoding="utf-8") as f:
            for k, n in sorted(vector_counts(f).items()):
                print(f"{n}\t{k}")
        return 0
    sites, checked, skipped, dupes = run(args.bin)
    for s in sites:
        classify(s)
    if args.list:
        for s in select(sites, args.list):
            print(site_line(s))
    elif args.tsv:
        for s in sites:
            print("\t".join([s.group, f"{s.path}:{s.line}", s.kind, s.op,
                             ",".join(o.ty for o in s.operands), s.result, s.row,
                             "lit" if s.lit else "typed", s.widen or "-", s.stored or "-",
                             s.text]))
    else:
        print(tables(sites, checked, skipped, dupes))
    return 0


if __name__ == "__main__":
    sys.exit(main())
