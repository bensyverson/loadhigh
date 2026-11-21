"""Counts the sites the core language's new refusals would reach, over the corpus.

For design part 12 and rulings ▸ Fifty-fourth round (conditions are bool; an
`if` operand's arms are one type; a value wider than its parameter or field is
D-NARROWING; an event whose emits pass only literals has a typed payload) and
Fifty-fifth round 2's open "Unknown as poison" question. Runs
`crates/ldh-check/examples/core_rules_survey.rs` over the same inputs as
scripts/mixed_arith_survey.py (its `inputs()`: fixtures/parse/s4 and fixtures/programs,
the std modules, the help examples, the design parts' blocks; each checked
alone, a duplicate block counted once).

    python3 -I scripts/core_rules_survey.py              # the counts
    python3 -I scripts/core_rules_survey.py --list RULE  # every site of a rule

RULE is `cond`, `ifarm`, `wider`, `event` or `unknown`. `--bin PATH` runs a
built example instead of `cargo run`.
"""

import argparse
import collections
import hashlib
import os
import subprocess
import sys
import tempfile

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)

import mixed_arith_survey as base  # noqa: E402

ROOT = base.ROOT
RULES = ("cond", "ifarm", "wider", "event", "unknown")


def parse_rows(text):
    """The example's output as (sites, files) where sites are dicts and files
    maps a path to its error count, or None when it was skipped."""
    sites, files = [], {}
    for line in text.splitlines():
        f = line.split("\t")
        tag = f[0]
        if tag == "file":
            files[f[1]] = int(f[2])
        elif tag == "skip":
            files[f[1]] = None
        elif tag == "cond":
            sites.append(dict(rule="cond", path=f[1], line=int(f[2]), kind=f[3], ty=f[4], text=f[5]))
        elif tag == "ifarm":
            sites.append(dict(rule="ifarm", path=f[1], line=int(f[2]), op=f[3], arms=f[4],
                              partner=f[5], mixed=f[6], text=f[7]))
        elif tag == "bound":
            sites.append(dict(rule="bound", path=f[1], line=int(f[2]), kind=f[3], place=f[4],
                              got=f[5], want=f[6], wider=f[7] == "yes", text=f[8]))
        elif tag == "event":
            sites.append(dict(rule="event", path=f[1], line=int(f[2]), name=f[3], emits=int(f[4]),
                              literal_only=f[5] == "yes", binders=int(f[6])))
        elif tag == "expr":
            sites.append(dict(rule="expr", path=f[1], line=int(f[2]), node=f[3], state=f[4],
                              text=f[5]))
    return sites, files


def run(bin_path):
    """Writes every input to a scratch directory, runs the example, and maps
    its rows back to their origins. Returns (sites, files, dupes)."""
    seen, origin, names, dupes = set(), {}, [], 0
    tmp = tempfile.mkdtemp(prefix="core-rules-")
    for n, (group, path, line, code) in enumerate(base.inputs()):
        digest = hashlib.sha256(code.encode()).hexdigest()
        if digest in seen:
            dupes += 1
            continue
        seen.add(digest)
        name = os.path.join(tmp, f"{n:04d}.ldh")
        with open(name, "w", encoding="utf-8") as f:
            f.write(code)
        origin[name] = (group, os.path.relpath(path, ROOT), line)
        names.append(name)
    cmd = [bin_path] if bin_path else ["cargo", "run", "-q", "-p", "ldh-check",
                                       "--example", "core_rules_survey", "--"]
    out = subprocess.run(cmd + names, cwd=ROOT, capture_output=True, text=True, check=True).stdout
    for name in names:
        os.remove(name)
    os.rmdir(tmp)
    sites, files = parse_rows(out)
    for s in sites:
        s["group"], s["file"], first = origin[s["path"]]
        s["line"] += first - 1
        s["clean"] = files.get(s["path"]) == 0
    return sites, {origin[p]: e for p, e in files.items()}, dupes


def where(s):
    return f"{s['file']}:{s['line']}"


def select(sites, rule):
    """The sites of a rule, as they count."""
    if rule == "cond":
        return [s for s in sites if s["rule"] == "cond"]
    if rule == "ifarm":
        return [s for s in sites if s["rule"] == "ifarm" and s["mixed"] != "no"]
    if rule == "wider":
        return [s for s in sites if s["rule"] == "bound" and s["wider"]]
    if rule == "event":
        return [s for s in sites if s["rule"] == "event" and s["literal_only"]]
    return [s for s in sites if s["rule"] == "expr" and s["clean"]]


def site_line(s):
    r = s["rule"]
    if r == "cond":
        return f"{where(s)}  {s['kind']} on {s['ty']}  {s['text']}"
    if r == "ifarm":
        return f"{where(s)}  operand of {s['op']} beside {s['partner']}, arms {s['arms']} ({s['mixed']})  {s['text']}"
    if r == "bound":
        return f"{where(s)}  {s['kind']} {s['place']}: {s['got']} into {s['want']}  {s['text']}"
    if r == "event":
        return f"{where(s)}  event {s['name']}, {s['emits']} emit(s), {s['binders']} binder handler(s)"
    return f"{where(s)}  {s['node']} {s['state']}  {s['text']}"


def tables(sites, files, dupes):
    clean = sum(1 for e in files.values() if e == 0)
    skipped = sum(1 for e in files.values() if e is None)
    print(f"inputs: {len(files)} checked alone ({clean} clean, {skipped} skipped by a syntax "
          f"error), {dupes} duplicate blocks left out")
    cond = select(sites, "cond")
    unknown_cond = [s for s in cond if s["ty"] == "?"]
    print(f"\ncond: conditions whose type is not bool: {len(cond) - len(unknown_cond)} "
          f"({sum(1 for s in cond if s['ty'] != '?' and s['clean'])} in clean files); "
          f"typed Unknown: {len(unknown_cond)}")
    for key, n in sorted(collections.Counter((s["kind"], s["ty"]) for s in cond).items()):
        print(f"  {key[0]:7} {key[1]:12} {n}")
    arms = [s for s in sites if s["rule"] == "ifarm"]
    print(f"\nifarm: `if` operands: {len(arms)}; arms of two types or not the partner's: "
          f"{len(select(sites, 'ifarm'))}")
    for key, n in sorted(collections.Counter(s["mixed"] for s in select(sites, "ifarm")).items()):
        print(f"  {key:8} {n}")
    bound = [s for s in sites if s["rule"] == "bound"]
    wider = select(sites, "wider")
    print(f"\nwider: arguments, spawn arguments and fields bound to a declared place: {len(bound)}; "
          f"wider than the place: {len(wider)}")
    for kind, n in sorted(collections.Counter(s["kind"] for s in wider).items()):
        print(f"  {kind:10} {n}")
    print(f"  value typed Unknown, so not judged: {sum(1 for s in bound if s['got'] == '?')}; "
          f"literals, which D-LITERAL-RANGE judges: {sum(1 for s in bound if s['got'] in ('lit', 'litfx'))}")
    events =[s for s in sites if s["rule"] == "event"]
    lit = select(sites, "event")
    print(f"\nevent: events emitted with values: {len(events)}; only literals: {len(lit)} "
          f"({sum(1 for s in lit if s['binders'])} with a handler that binds the value)")
    unknown = select(sites, "unknown")
    print(f"\nunknown: expressions typed Unknown or never typed in clean programs: {len(unknown)}")
    for key, n in sorted(collections.Counter((s["node"], s["state"]) for s in unknown).items()):
        print(f"  {key[0]:18} {key[1]:8} {n}")
    per_file = collections.Counter(s["file"] for s in unknown)
    print(f"  across {len(per_file)} files")


def main(argv=None):
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("--list", choices=RULES, metavar="RULE")
    ap.add_argument("--bin")
    args = ap.parse_args(argv)
    sites, files, dupes = run(args.bin)
    if args.list:
        for s in select(sites, args.list):
            print(site_line(s))
    else:
        tables(sites, files, dupes)


if __name__ == "__main__":
    main()
