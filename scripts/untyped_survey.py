"""Lists the programs the checker accepts that have no typed AST.

The interpreter runs only the typed AST (design part 12 ▸ The typed AST), so
such a program cannot run. Since the cut-over (part 12 Revision 61) every
refusal of the elaborator refuses the program, so what is left is an
elaborator defect, or nothing; since Revision 65 a defect nothing else
refuses is D-CHECKER-GAP (fail closed), so the list should be empty. Runs
`crates/ldh-check/examples/untyped_survey.rs` over the inputs of
scripts/mixed_arith_survey.py (spikes/s4 and fixtures/programs, the std
modules, the help examples, the design parts' blocks; each checked alone, a
duplicate counted once), fixtures/parse's programs, and every program
ldh-interp's tests check
(their support's `check`, with LDH_UNTYPED_SURVEY set; ignored tests too),
and groups them by the elaborator's first reason.

    python3 -I scripts/untyped_survey.py             # the grouped list
    python3 -I scripts/untyped_survey.py --no-tests  # skip ldh-interp's tests

Each reason is classed by REASONS below as `elaborator` (the elaborator is
wrong), `today` (today's checker is wrong to accept it) or `?`.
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

# (regex over a reason row's text, class, note). The first match wins. Classed
# by leaf hNndjM on 2026-11-13; `blocked` is neither checker's fault: a std
# module ldh-std does not embed yet (ldh_std::UNEMBEDDED), whose members
# today's checker leaves untyped by design.
REASONS = [
    (r"spawn into a pool parameter|a spawn through a pool parameter", "elaborator",
     "leaf ggrXPO"),
    (r"a std module's member|a written type ldh-ir cannot say: Playfield|"
     r"a global with no type: field", "blocked", "std module not embedded"),
    (r"oam\.drawn_within", "today",
     "rulings ▸ Eightieth round 1: D-UNKNOWN-NAME until designed; today types it Unknown"),
    (r"D-ANNOTATION-NEEDED .* shifts it by a count that is not a constant", "today",
     "04 §6 Revision 77"),
    (r"D-LITERAL-RANGE|D-NEGATE-UNSIGNED", "today", "an elaborator rule today lacks"),
    (r"D-TYPE-MISMATCH .*with Dir\?", "today", "narrowing by comparison is gone"),
    (r"D-TYPE-MISMATCH expected fx in local c, found u8", "today",
     "a literal-only local's type"),
    (r"D-NARROWING .*rand", "today", "today types bag.rand Unknown"),
    (r"D-UNKNOWN-NAME .* is not declared", "today", "a name no declaration gives"),
    (r"a row of \d+ cells in a table of \d+ columns", "today", "more cells than columns"),
    (r"a setting with no font", "today", "rulings ▸ Sixty-fourth round 2"),
    (r"expected a union in an is test", "today", "rulings ▸ Sixty-fifth round 1"),
]


def parse_rows(text):
    """The example's rows as (files, reasons): files maps a path to
    (errors, typed) or None when skipped; reasons maps a path to its
    [(kind, text)]."""
    files, reasons = {}, collections.defaultdict(list)
    for line in text.splitlines():
        f = line.split("\t")
        if f[0] == "file" and len(f) == 4:
            files[f[1]] = (int(f[2]), f[3] == "yes")
        elif f[0] == "skip" and len(f) >= 3:
            files[f[1]] = None
        elif f[0] == "untyped" and len(f) == 4:
            reasons[f[1]].append((f[2], f[3]))
    return files, dict(reasons)


def classify(rows):
    """The class and note of a program's reasons, from its first matching row."""
    for _, text in rows:
        bare = strip_source(text)
        for pattern, cls, note in REASONS:
            if re.search(pattern, text) or re.search(pattern, bare):
                return cls, note
    return "?", ""


def key(rows):
    """A program's grouping key: its first reason with the source text cut."""
    kind, text = rows[0]
    return f"{kind}: " + strip_source(text)


def strip_source(text):
    """A reason row's text without its first `[source text]`."""
    return re.sub(r"\[[^\]]*\]\s*", "", text, count=1)


def parse_fixtures():
    """fixtures/parse's programs (the s4, design and checker cases
    core_elab_corpus.rs also reads), as (group, path, line, source)."""
    for d in ("s4", "design", "checker"):
        full = os.path.join(ROOT, "fixtures", "parse", d)
        for name in sorted(os.listdir(full)):
            if name.endswith(".ldh"):
                p = os.path.join(full, name)
                yield "fixture", p, 1, open(p, encoding="utf-8").read()


def interp_programs(tmp):
    """Runs ldh-interp's tests with the survey hook; returns the paths written."""
    out = os.path.join(tmp, "interp")
    os.mkdir(out)
    env = dict(os.environ, LDH_UNTYPED_SURVEY=out)
    subprocess.run(["cargo", "test", "-q", "-p", "ldh-interp", "--test", "it", "--",
                    "--include-ignored"], cwd=ROOT, env=env, capture_output=True, text=True)
    return sorted(os.path.join(out, n) for n in os.listdir(out))


def run(with_tests):
    subprocess.run(["cargo", "build", "-q", "-p", "ldh-check", "--example", "untyped_survey"],
                   cwd=ROOT, check=True)
    exe = os.path.join(ROOT, "target", "debug", "examples", "untyped_survey")
    tmp = tempfile.mkdtemp(prefix="untyped-survey-")
    seen, origin, paths = set(), {}, []
    for n, (group, path, line, code) in enumerate(list(base.inputs()) + list(parse_fixtures())):
        digest = hashlib.sha256(code.encode()).hexdigest()
        if digest in seen:
            continue
        seen.add(digest)
        name = os.path.join(tmp, f"{n:04d}.ldh")
        with open(name, "w", encoding="utf-8") as f:
            f.write(code)
        origin[name] = (group, f"{os.path.relpath(path, ROOT)}:{line}")
        paths.append(name)
    if with_tests:
        for p in interp_programs(tmp):
            # A test checks a program more than once; count it once.
            if os.path.isfile(p):
                digest = hashlib.sha256(open(p, "rb").read()).hexdigest()
                if digest in seen:
                    continue
                seen.add(digest)
            origin[p] = ("interp", os.path.basename(p))
            paths.append(p)
    text = subprocess.run([exe] + paths, cwd=ROOT, capture_output=True, text=True,
                          check=True).stdout
    files, reasons = parse_rows(text)
    return files, reasons, origin, tmp


def report(files, reasons, origin):
    out = []
    w = out.append
    groups = collections.Counter(origin[p][0] for p in files)
    accepted = collections.Counter(origin[p][0] for p, v in files.items() if v and v[0] == 0)
    untyped = collections.Counter(origin[p][0] for p in reasons)
    w("group    programs  accepted  untyped")
    for g in sorted(groups):
        w(f"{g:<8} {groups[g]:>8}  {accepted[g]:>8}  {untyped[g]:>7}")
    by_class = collections.defaultdict(lambda: collections.defaultdict(list))
    for p, rows in reasons.items():
        cls, note = classify(rows)
        by_class[cls][(key(rows), note)].append(p)
    for cls in sorted(by_class):
        total = sum(len(v) for v in by_class[cls].values())
        w(f"\n== {cls}: {total}")
        for (k, note), ps in sorted(by_class[cls].items()):
            w(f"- {k}" + (f"  ({note})" if note else "") + f"  x{len(ps)}")
            for p in sorted(ps, key=lambda p: origin[p]):
                g, where = origin[p]
                w(f"    {g}  {where}")
    return "\n".join(out)


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--no-tests", action="store_true", help="skip ldh-interp's tests")
    ap.add_argument("--keep", action="store_true", help="keep the scratch directory")
    a = ap.parse_args()
    files, reasons, origin, tmp = run(not a.no_tests)
    print(report(files, reasons, origin))
    if a.keep:
        print(f"\nscratch: {tmp}")
    else:
        subprocess.run(["rm", "-rf", tmp], check=True)


if __name__ == "__main__":
    main()
