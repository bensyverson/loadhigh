"""Ranks the backend's named refusals by the programs that meet them.

Every refusal of the lowering is `LowerError::Unsupported` ("the backend does
not lower X yet", crates/ldh-lower/src/error.rs). Runs
`crates/ldh-lower/examples/build_survey.rs` (the lowering only, no gbcli) over
the inputs of scripts/untyped_survey.py: fixtures/parse/s4 and fixtures/programs, the
std modules, the help examples, the design parts' blocks (each checked alone,
a duplicate counted once), fixtures/parse's programs, and every program with a
typed AST that ldh-interp's tests check (their support's `check`, with
LDH_BUILD_SURVEY set; ignored tests too). Groups the first refusal each
program meets by construct.

    python3 -I scripts/build_survey.py              # the ranked table
    python3 -I scripts/build_survey.py --no-tests   # skip ldh-interp's tests
    python3 -I scripts/build_survey.py --list       # the programs of each row

The lowering stops at its first error, so a program shows one refusal and
the rest of its refusals are hidden: the counts are programs blocked at
their first refusal, a lower bound for any later one. There is no second
pass; fixing a refusal and rerunning is the only way to see the next.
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

import untyped_survey as u  # noqa: E402

ROOT = u.ROOT
base = u.base


def parse_rows(text):
    """The example's rows as {path: (kind, what, at)}; kind is ok, refuse,
    other, untyped or skip, and what is the refusal's construct (or the other
    error's text, or the skip reason)."""
    rows = {}
    for line in text.splitlines():
        f = line.split("\t")
        if f[0] in ("ok", "untyped") and len(f) == 2:
            rows[f[1]] = (f[0], "", "")
        elif f[0] == "refuse" and len(f) == 4:
            rows[f[1]] = ("refuse", f[2], f[3])
        elif f[0] in ("other", "skip") and len(f) == 3:
            rows[f[1]] = (f[0], f[2], "")
    return rows


def normalize(what):
    """A refusal's grouping key: digits as N, and a `where` (a procedure or
    scene name in quotes) cut, so one construct is one row."""
    what = re.sub(r"\d+", "N", what)
    return re.sub(r'"[^"]*"', '"_"', what)


def rank(rows, origin):
    """[(key, [paths])] of the refused programs, most programs first, then
    by key."""
    groups = collections.defaultdict(list)
    for p, (kind, what, _) in rows.items():
        if kind == "refuse":
            groups[normalize(what)].append(p)
    return sorted(groups.items(), key=lambda kv: (-len(kv[1]), kv[0]))


def run(with_tests):
    subprocess.run(["cargo", "build", "-q", "-p", "ldh-lower", "--example", "build_survey"],
                   cwd=ROOT, check=True)
    exe = os.path.join(ROOT, "target", "debug", "examples", "build_survey")
    tmp = tempfile.mkdtemp(prefix="build-survey-")
    seen, origin, paths = set(), {}, []
    for n, (group, path, line, code) in enumerate(list(base.inputs()) + list(u.parse_fixtures())):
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
        out = os.path.join(tmp, "interp")
        os.mkdir(out)
        env = dict(os.environ, LDH_BUILD_SURVEY=out)
        subprocess.run(["cargo", "test", "-q", "-p", "ldh-interp", "--test", "it", "--",
                        "--include-ignored"], cwd=ROOT, env=env, capture_output=True, text=True)
        for p in sorted(os.path.join(out, x) for x in os.listdir(out)):
            if os.path.isfile(p):
                digest = hashlib.sha256(open(p, "rb").read()).hexdigest()
                if digest in seen:
                    continue
                seen.add(digest)
            origin[p] = ("interp", os.path.basename(p))
            paths.append(p)
    text = subprocess.run([exe] + paths, cwd=ROOT, capture_output=True, text=True,
                          check=True).stdout
    return parse_rows(text), origin, tmp


def report(rows, origin, listing):
    out = []
    w = out.append
    kinds = collections.defaultdict(collections.Counter)
    for p, (kind, _, _) in rows.items():
        kinds[origin[p][0]][kind] += 1
    cols = ["ok", "refuse", "other", "untyped", "skip"]
    w(f"{'group':<8} " + " ".join(f"{c:>8}" for c in cols))
    total = collections.Counter()
    for g in sorted(kinds):
        w(f"{g:<8} " + " ".join(f"{kinds[g][c]:>8}" for c in cols))
        total.update(kinds[g])
    w(f"{'all':<8} " + " ".join(f"{total[c]:>8}" for c in cols))
    ranked = rank(rows, origin)
    real = lambda ps: [p for p in ps if origin[p][0] != "interp"]  # noqa: E731
    w(f"\nfirst refusals: {sum(len(v) for _, v in ranked)} programs, {len(ranked)} constructs")
    w("(interp = ldh-interp's test snippets, many of them one-line probes; real =")
    w(" every other group: corpus, std, help, design, fixtures)")
    for title, order in (("by all programs", ranked),
                         ("by real programs", sorted(
                             ranked, key=lambda kv: (-len(real(kv[1])), -len(kv[1]), kv[0])))):
        w(f"\n== {title}")
        w("   all  real  construct")
        for k, ps in order:
            w(f"{len(ps):>6}{len(real(ps)):>6}  {k}")
            if listing:
                for p in sorted(ps, key=lambda p: origin[p]):
                    w(f"          {origin[p][0]}  {origin[p][1]}")
    others = [(p, r) for p, r in rows.items() if r[0] == "other"]
    for p, (_, what, _) in sorted(others, key=lambda t: origin[t[0]]):
        w(f"\nother: {origin[p][0]} {origin[p][1]}: {what}")
    return "\n".join(out)


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--no-tests", action="store_true", help="skip ldh-interp's tests")
    ap.add_argument("--list", action="store_true", help="list each row's programs")
    ap.add_argument("--keep", action="store_true", help="keep the scratch directory")
    a = ap.parse_args()
    rows, origin, tmp = run(not a.no_tests)
    print(report(rows, origin, a.list))
    if a.keep:
        print(f"\nscratch: {tmp}")
    else:
        subprocess.run(["rm", "-rf", tmp], check=True)


if __name__ == "__main__":
    main()
