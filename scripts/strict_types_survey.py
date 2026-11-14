"""Counts the sites rulings ▸ Eighty-first round changes, over the corpus.

The round (2026-11-14): (1) an event's payload types are declared, not
inferred from its `emit`s; (2) a literal-only local takes its literal's own
type at its declaration and no later line widens it; (3) a literal fitting
its place, and a local typed from a typed value, stay. This survey reads
only; it changes no checker behavior. It runs
`crates/ldh-check/examples/strict_types_survey.rs`, which reads the
elaborator's results, over:

- corpus: spikes/**/*.ldh, fixtures/programs, fixtures/parse
- std: crates/ldh-std/std
- help: the ```ldh blocks of crates/ldh-help/text
- design: the ```ldh blocks of project/design (mixed_arith_survey's md_blocks)
- tests: every Rust string literal in crates/*/tests/ and crates/*/src/**/tests*.rs
  that parses as a program (a literal built by `format!` or `concat!`, or
  read from a file, is not seen; a file read is a fixture counted above)

Each program is checked alone; an identical source is counted once, at its
first origin in the order above (so fixtures/parse's copies of design
blocks count as design). Sites count only in programs the checker accepts.

    python3 -I scripts/strict_types_survey.py              # the counts
    python3 -I scripts/strict_types_survey.py --list KIND  # file:line list
    python3 -I scripts/strict_types_survey.py --list KIND --refused

KIND is `event` (a: events whose payload types are inferred), `local` (b:
literal-only locals whose type is not their initializer literal's own),
`global` (c: top-level `let`s with no written type whose type is not their
literal's own), `ambiguous` (sites the ruling leaves open) or `all`.
`--bin PATH` runs a built example instead of `cargo run`.
"""

import argparse
import collections
import hashlib
import os
import re
import subprocess
import sys
import tempfile

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)

import mixed_arith_survey as base  # noqa: E402

ROOT = base.ROOT
KINDS = ("event", "local", "global", "ambiguous", "all")
GROUPS = ("corpus", "std", "help", "design", "tests")
# A literal worth checking as a program names one of these.
PROGRAM_WORDS = re.compile(r"\b(let|var|emit|scene|actor|proc|fn|task|game|on|table|enum|record|union)\b")


# ---- rows -------------------------------------------------------------------

def parse_rows(text):
    """The example's output as (files, rows): files maps a path to (errors,
    typed), or None when skipped; rows are dicts with a `kind`."""
    files, rows = {}, []
    for line in text.splitlines():
        f = line.split("\t")
        tag = f[0]
        if tag == "file" and len(f) == 4:
            files[f[1]] = (int(f[2]), f[3] == "yes")
        elif tag == "skip" and len(f) >= 3:
            files[f[1]] = None
        elif tag == "local" and len(f) == 9:
            rows.append(dict(kind="local", path=f[1], line=int(f[2]), init=f[3], own=f[4],
                             ty=f[5], writes=f[6], value=f[7], text=f[8]))
        elif tag == "global" and len(f) == 7:
            rows.append(dict(kind="global", path=f[1], line=int(f[2]), name=f[3], own=f[4],
                             ty=f[5], text=f[6]))
        elif tag == "event" and len(f) == 5:
            rows.append(dict(kind="event", path=f[1], line=int(f[2]), name=f[3],
                             payload=f[4].split(",")))
        elif tag == "emit" and len(f) == 6:
            rows.append(dict(kind="emit", path=f[1], line=int(f[2]), name=f[3],
                             args=f[4].split(";"), text=f[5]))
        elif tag == "diag" and len(f) == 5:
            rows.append(dict(kind="diag", path=f[1], line=int(f[2]), code=f[3], text=f[4]))
    return files, rows


def accepted(rows, files):
    """The rows of programs the checker accepts (no error, a typed AST)."""
    return [r for r in rows if files.get(r["path"]) == (0, True)]


def literal_locals(rows):
    """The literal-only locals the rule types: a `bool` literal's local is a
    `bool` whatever follows, so it is left out."""
    return [r for r in rows if r["kind"] == "local" and r["value"] not in ("true", "false")]


def refused(rows, files):
    """The rows of programs that parse and the checker refuses: a site there
    is a test or an example the change rewrites, though its types may be
    partial."""
    return [r for r in rows if files.get(r["path"]) not in (None, (0, True))]


def select(rows, kind):
    """The sites of one kind, as they count."""
    if kind == "event":
        return [r for r in rows if r["kind"] == "event"]
    if kind == "local":
        return [r for r in literal_locals(rows) if r["init"] != "?" and r["ty"] != r["init"]]
    if kind == "global":
        return [r for r in rows if r["kind"] == "global" and r["own"] != "?"
                and r["ty"] != r["own"]]
    if kind == "ambiguous":
        return ambiguous(rows)
    return select(rows, "event") + select(rows, "local") + select(rows, "global")


def emits_of(rows):
    """Each event's `emit` rows, by (path, event)."""
    out = collections.defaultdict(list)
    for r in rows:
        if r["kind"] == "emit":
            out[(r["path"], r["name"])].append(r)
    return out


def ambiguous(rows):
    """Sites the ruling leaves open: a literal-only local with no own type
    (its literals give none, so item 2 cannot type it), and an event whose
    `emit`s pass values of two types at one position (which one its
    declaration takes is a choice)."""
    out = [r for r in literal_locals(rows) if r["init"] == "?"]
    emits = emits_of(rows)
    for ev in (r for r in rows if r["kind"] == "event"):
        es = emits[(ev["path"], ev["name"])]
        positions = collections.defaultdict(set)
        for e in es:
            for i, a in enumerate(e["args"]):
                if a not in ("lit", "?"):
                    positions[i].add(a)
        if any(len(ts) > 1 for ts in positions.values()):
            out.append(dict(ev, why="emits pass " + "; ".join(
                f"value {i + 1}: {', '.join(sorted(ts))}" for i, ts in sorted(positions.items())
                if len(ts) > 1)))
    return out


def literal_only_events(rows):
    """Events whose `emit`s pass only literals: today's default (`u8`, or
    `fx`) alone chose their payload types."""
    emits = emits_of(rows)
    return [ev for ev in rows if ev["kind"] == "event" and emits[(ev["path"], ev["name"])]
            and all(a == "lit" for e in emits[(ev["path"], ev["name"])] for a in e["args"])]


def reconcile(rows):
    """W-WIDENED-LOCAL warnings against local sites widened by a typed
    write, by file and line: (matched, unmatched)."""
    sites = {(r["path"], r["line"]) for r in select(rows, "local") if "typed" in r["writes"]}
    warns = [r for r in rows if r["kind"] == "diag" and r["code"] == "W-WIDENED-LOCAL"]
    matched = sum(1 for w in warns if (w["path"], w["line"]) in sites)
    return matched, len(warns) - matched


def annotation(text, ty):
    """The declaration `text` with its type written."""
    code = text.split("//")[0].strip()
    return re.sub(r"^(let|var)\s+(\w+)", lambda m: f"{m.group(1)} {m.group(2)}: {ty}", code, count=1)


# ---- Rust string literals ----------------------------------------------------

ESCAPES = {"n": "\n", "t": "\t", "r": "\r", "0": "\0", "\\": "\\", '"': '"', "'": "'"}


def rust_strings(text):
    """Every string literal of Rust source `text`, raw or escaped, as (line,
    value), comments and char literals skipped. A `\\` line continuation is
    honored; a `\\u{…}` escape is decoded."""
    out, i, n, line = [], 0, len(text), 1
    while i < n:
        c = text[i]
        if c == "\n":
            line += 1
            i += 1
        elif text.startswith("//", i):
            j = text.find("\n", i)
            i = n if j < 0 else j
        elif text.startswith("/*", i):
            j = text.find("*/", i + 2)
            j = n if j < 0 else j + 2
            line += text.count("\n", i, j)
            i = j
        elif c == "'":
            # A char literal ('"', '\''), or a lifetime ('a).
            m = re.match(r"'(\\.|[^\\'])'", text[i:])
            i += len(m.group(0)) if m else 1
        elif c == "r" and re.match(r'r#*"', text[i:]) and not (i and (text[i - 1].isalnum() or text[i - 1] == "_")):
            hashes = re.match(r"r(#*)\"", text[i:]).group(1)
            start = i + 2 + len(hashes)
            end = text.find('"' + hashes, start)
            end = n if end < 0 else end
            out.append((line, text[start:end]))
            line += text.count("\n", i, end)
            i = end + 1 + len(hashes)
        elif c == '"':
            j, buf, first = i + 1, [], line
            while j < n and text[j] != '"':
                if text[j] == "\\" and j + 1 < n:
                    e = text[j + 1]
                    if e == "\n":
                        line += 1
                        j += 2
                        while j < n and text[j] in " \t\n":
                            line += text[j] == "\n"
                            j += 1
                        continue
                    if e == "u":
                        m = re.match(r"u\{([0-9a-fA-F]+)\}", text[j + 1:])
                        if m:
                            buf.append(chr(int(m.group(1), 16)))
                            j += 1 + len(m.group(0))
                            continue
                    if e == "x":
                        buf.append(chr(int(text[j + 2:j + 4], 16)))
                        j += 4
                        continue
                    buf.append(ESCAPES.get(e, e))
                    j += 2
                    continue
                if text[j] == "\n":
                    line += 1
                buf.append(text[j])
                j += 1
            out.append((first, "".join(buf)))
            i = j + 1
        else:
            i += 1
    return out


# ---- inputs -----------------------------------------------------------------

def _glob(d, pred):
    names = []
    for b, _, fs in os.walk(os.path.join(ROOT, d)):
        names += [os.path.join(b, f) for f in fs if pred(os.path.join(b, f))]
    return sorted(names)


def inputs():
    """(group, source, origin path, first line, code) for every program, in
    the order an identical one is credited."""
    def read(p):
        with open(p, encoding="utf-8") as f:
            return f.read()

    for p in _glob("spikes", lambda p: p.endswith(".ldh")):
        rel = os.path.relpath(p, ROOT).split(os.sep)
        yield "corpus", "/".join(rel[:2]), p, 1, read(p)
    for p in _glob("fixtures/programs", lambda p: p.endswith(".ldh")):
        yield "corpus", "fixtures/programs", p, 1, read(p)
    for p in _glob("crates/ldh-std/std", lambda p: p.endswith(".ldh")):
        yield "std", "std", p, 1, read(p)
    for group, d in (("help", "crates/ldh-help/text"), ("design", "project/design")):
        for p in _glob(d, lambda p: p.endswith(".md")):
            source = "help" if group == "help" else "design/" + os.path.basename(p)
            for line, code in base.md_blocks(read(p)):
                yield group, source, p, line, code
    for p in _glob("fixtures/parse", lambda p: p.endswith(".ldh")):
        rel = os.path.relpath(p, ROOT).split(os.sep)
        yield "corpus", "/".join(rel[:3]), p, 1, read(p)

    def test_file(p):
        rel = os.path.relpath(p, ROOT).split(os.sep)
        return (p.endswith(".rs") and len(rel) > 2 and rel[0] == "crates"
                and (rel[2] == "tests" or os.path.basename(p).startswith("tests")))

    for p in _glob("crates", test_file):
        crate = os.path.relpath(p, ROOT).split(os.sep)[1]
        for line, code in rust_strings(read(p)):
            if PROGRAM_WORDS.search(code):
                yield "tests", "tests/" + crate, p, line, code


def run(bin_path):
    """Writes every input to a scratch directory, runs the example, and maps
    its rows back to their origins. Returns (files, rows, dupes)."""
    seen, origin, names, dupes = set(), {}, [], 0
    tmp = tempfile.mkdtemp(prefix="strict-types-")
    for n, (group, source, path, line, code) in enumerate(inputs()):
        digest = hashlib.sha256(code.encode()).hexdigest()
        if digest in seen:
            dupes += 1
            continue
        seen.add(digest)
        name = os.path.join(tmp, f"{n:05d}.ldh")
        with open(name, "w", encoding="utf-8") as f:
            f.write(code)
        origin[name] = (group, source, os.path.relpath(path, ROOT), line)
        names.append(name)
    if bin_path:
        exe = bin_path
    else:
        subprocess.run(["cargo", "build", "-q", "-p", "ldh-check", "--example",
                        "strict_types_survey"], cwd=ROOT, check=True)
        exe = os.path.join(ROOT, "target", "debug", "examples", "strict_types_survey")
    text = []
    for k in range(0, len(names), 500):
        text.append(subprocess.run([exe] + names[k:k + 500], cwd=ROOT, capture_output=True,
                                   text=True, check=True).stdout)
    for name in names:
        os.remove(name)
    os.rmdir(tmp)
    files, rows = parse_rows("".join(text))
    for r in rows:
        r["group"], r["source"], r["file"], first = origin[r["path"]]
        r["line"] += first - 1
    return files, rows, origin, dupes


# ---- the report ---------------------------------------------------------------

def where(r):
    return f"{r['file']}:{r['line']}"


def site_line(r, emits):
    if r["kind"] == "local":
        return (f"{where(r)}  {r['text']}  is {r['ty']}, its literal {r['init']} "
                f"(writes: {r['writes']}); needs `{annotation(r['text'], r['ty'])}`")
    if r["kind"] == "global":
        return f"{where(r)}  {r['text']}  is {r['ty']}, its literal {r['own']}"
    es = emits[(r["path"], r["name"])]
    lines = [f"{where(r)}  event {r['name']}({', '.join(r['payload'])}), {len(es)} emit(s)"
             + (f"  [{r['why']}]" if "why" in r else "")]
    for e in sorted(es, key=lambda e: e["line"]):
        lines.append(f"    {where(e)}  {e['text']}  ({', '.join(e['args'])})")
    return "\n".join(lines)


def tables(files, rows, origin, dupes):
    out = []
    w = out.append
    by_group = collections.Counter(origin[p][0] for p in files)
    ok = {p for p, v in files.items() if v == (0, True)}
    acc = accepted(rows, files)
    w(f"inputs: {len(files)} programs checked alone, {dupes} duplicates left out; "
      f"{len(ok)} accepted, {sum(1 for v in files.values() if v is None)} skipped by a "
      f"syntax error, the rest refused (sites count in accepted programs only)")
    w("")
    w("group     programs  accepted  (a)events  emits  (b)locals  of  literal-only  "
      "(c)globals  of  untyped-let  ambiguous")
    emits = emits_of(acc)
    amb = ambiguous(acc)
    for g in GROUPS:
        gr = [r for r in acc if r["group"] == g]
        ev = select(gr, "event")
        n_emits = sum(len(emits[(e["path"], e["name"])]) for e in ev)
        lits = literal_locals(gr)
        globs = [r for r in gr if r["kind"] == "global"]
        w(f"{g:<9} {by_group[g]:>8}  {sum(1 for p in ok if origin[p][0] == g):>8}  "
          f"{len(ev):>9}  {n_emits:>5}  {len(select(gr, 'local')):>9}  {len(lits):>12}  "
          f"{len(select(gr, 'global')):>10}  {len(globs):>11}  "
          f"{sum(1 for r in amb if r['group'] == g):>9}")
    w("")
    loc = select(acc, "local")
    w(f"(b) by what moved the type: " + ", ".join(
        f"{k} {n}" for k, n in sorted(collections.Counter(r["writes"] for r in loc).items())))
    w(f"(b) by change: " + ", ".join(
        f"{a}->{b} {n}" for (a, b), n in sorted(collections.Counter(
            (r["init"], r["ty"]) for r in loc).items())))
    lit_globals = [r for r in acc if r["kind"] == "global" and r["own"] != "?"]
    w(f"(c) untyped top-level lets: {sum(1 for r in acc if r['kind'] == 'global')}, of them "
      f"one literal: {len(lit_globals)}, typed other than its literal: "
      f"{len(select(acc, 'global'))} (a top-level `var` needs a written type: 02)")
    ev = select(acc, "event")
    lit_only = literal_only_events(acc)
    w(f"(a) events carrying values: {len(ev)}, all inferred (no declaration syntax exists); "
      f"only literals emitted: {len(lit_only)}")
    matched, unmatched = reconcile(acc)
    w(f"check: W-WIDENED-LOCAL warnings in accepted programs {matched + unmatched}, "
      f"at a (b) site widened by a typed write {matched}, elsewhere {unmatched}")
    ref = refused(rows, files)
    w("")
    w("in refused programs (the rules' own refusal tests among them; --list KIND --refused):")
    for g in GROUPS:
        gr = [r for r in ref if r["group"] == g]
        if gr:
            w(f"  {g:<8} (a) {len(select(gr, 'event')):>4}  (b) {len(select(gr, 'local')):>4} "
              f"of {len(literal_locals(gr)):>4}  (c) {len(select(gr, 'global')):>3}")
    w("")
    w("sources with the most sites (a + b + c):")
    per = collections.Counter(r["source"] for r in select(acc, "all"))
    for src, n in per.most_common(8):
        w(f"  {src:<40} {n}")
    w("")
    w(f"ambiguous: literal-only locals with no own type "
      f"{sum(1 for r in amb if r['kind'] == 'local')}, events whose emits pass two types "
      f"{sum(1 for r in amb if r['kind'] == 'event')} (--list ambiguous)")
    return "\n".join(out)


def main(argv=None):
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("--list", choices=KINDS, metavar="KIND")
    ap.add_argument("--refused", action="store_true",
                    help="list the sites in refused programs instead")
    ap.add_argument("--bin")
    args = ap.parse_args(argv)
    files, rows, origin, dupes = run(args.bin)
    acc = accepted(rows, files)
    if args.list:
        if args.refused:
            acc = refused(rows, files)
        emits = emits_of(acc)
        picked = select(acc, args.list)
        for r in sorted(picked, key=lambda r: (r["file"], r["line"])):
            print(site_line(r, emits))
    else:
        print(tables(files, rows, origin, dupes))


if __name__ == "__main__":
    main()
