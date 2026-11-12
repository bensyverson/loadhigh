#!/usr/bin/env python3
# /// script
# requires-python = ">=3.10"
# dependencies = ["lark==1.3.1", "interegular==0.3.3"]
# ///
"""Freeze the spikes' outputs as fixtures/, the data the Rust crates must reproduce.

Usage (from the repo root):
  uv run --no-cache scripts/freeze_fixtures.py [syntax|traces|all]

`syntax` rewrites fixtures/parse and fixtures/diagnostics (needs lark);
`traces` rewrites fixtures/traces (needs neither lark nor gbcli);
`all`, the default, does both. Each set's directory is deleted and written
afresh, so a renamed test or a moved design block leaves no stale file, and
its section of fixtures/MANIFEST.json (the counts) is rewritten. fixtures/README.md
documents the format and provenance; it holds no counts and is not written here.

parse: spikes/s4/*.ldh, every ```ldh block in project/design/*.md, and every
check_code input in scripts/test_ldh_grammar_*.py that a test expects to
pass. Each is checked with ldh_grammar_check.check_code first; one that fails is
printed and left out, and the run exits 1.

diagnostics: every check_code input a test expects to fail, with exactly what the
test asserts about it, recorded by running the test suite with check_code
wrapped (a test may assert a code, a position, or only that it fails); and
spikes/s6/errors/*.ldh with the rendering spikes/s6/diagnostics.md gives each.
The suite must pass, or nothing is frozen.

traces: spikes/s2/interp.py's JSONL traces for the cases in TRACES, each with
its key script and pokes as data and its ROM-side layout; and num.py's
interpreter-side numeric vectors.
"""

import importlib
import io
import json
import os
import re
import shutil
import subprocess
import sys
import unittest

sys.dont_write_bytecode = True

HERE = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(HERE)
FIXTURES = os.path.join(REPO, "fixtures")
S2 = os.path.join(REPO, "spikes", "s2")
BUTTONS = ["a", "b", "select", "start", "right", "left", "up", "down"]  # interp.BUTTONS' order

_CODE = re.compile(r"^D-[A-Z0-9]+(?:-[A-Z0-9]+)*$")
_POSITION = re.compile(r"^(\d+):(?:(\d+):)?$")


# ---- helpers (tested in test_freeze_fixtures.py) ---------------------------------

def parse_position(prefix):
    """`L:C:` or `L:`, a prefix a test asserted with startswith, as (line, column or None)."""
    m = _POSITION.match(prefix)
    if not m:
        raise ValueError(f"not a position prefix: {prefix!r}")
    return int(m.group(1)), int(m.group(2)) if m.group(2) else None


class Record:
    """One check_code call made by a test: its input, its result, and what the
    test then asserted about the result (logged by RecordedStr)."""

    def __init__(self, test, code, message, source=None):
        self.test, self.code, self.message, self.source = test, code, message, source
        self.contains = []   # (needle, result of `needle in message`)
        self.prefixes = []   # (prefix, result of message.startswith(prefix))


class RecordedStr(str):
    """check_code's message, logging each membership and prefix test on its Record."""

    def __new__(cls, value, record):
        s = super().__new__(cls, value)
        s.record = record
        return s

    def __contains__(self, needle):
        hit = str.__contains__(self, needle)
        self.record.contains.append((needle, hit))
        return hit

    def startswith(self, prefix, *args):
        hit = str.startswith(self, prefix, *args)
        self.record.prefixes.append((prefix, hit))
        return hit


def expectation(rec):
    """The sidecar for a failing input: what the test asserted, and the checker's
    message for reference (not asserted)."""
    present = [n for n, hit in rec.contains if hit]
    lacks = [n for n, hit in rec.contains if not hit]
    codes = [n for n in present if _CODE.match(n)]
    if len(codes) > 1:
        raise ValueError(f"{rec.test}: asserts two codes {codes}")
    if any(not hit for _, hit in rec.prefixes):
        raise ValueError(f"{rec.test}: asserts a prefix the message lacks")
    line = column = None
    for prefix, _ in rec.prefixes:
        l, c = parse_position(prefix)
        if line is not None and (l != line or (c is not None and column is not None and c != column)):
            raise ValueError(f"{rec.test}: asserts two positions")
        line, column = l, c if c is not None else column
    return {
        "test": rec.test,
        "code": codes[0] if codes else None,
        "line": line,
        "column": column,
        "contains": [n for n in present if n not in codes],
        "lacks": lacks,
        "checker_message": str.__str__(rec.message),
    }


def grammar_test_files(directory):
    """Every `test_ldh_grammar_*.py` in `directory`, by name: the files whose tests
    call the grammar checker and so supply fixtures."""
    return sorted(os.path.join(directory, f) for f in os.listdir(directory)
                  if re.fullmatch(r"test_ldh_grammar_\w+\.py", f))


def case_names(tests):
    """File stems for calls in order: `Class.name`, numbered `.1`, `.2` … when one
    test made several calls."""
    counts = {}
    for t in tests:
        counts[t] = counts.get(t, 0) + 1
    seen, out = {}, []
    for t in tests:
        cls, _, meth = t.rpartition(".")
        stem = f"{cls.rsplit('.', 1)[-1]}.{meth.removeprefix('test_')}"
        if counts[t] > 1:
            seen[t] = seen.get(t, 0) + 1
            stem += f".{seen[t]}"
        out.append(stem)
    return out


def design_block_name(md_path, line):
    """`01-language.L42`: the part and the Markdown line of the block's first code line."""
    return f"{os.path.splitext(os.path.basename(md_path))[0]}.L{line}"


def key_changes(script, ticks):
    """A key script as data: [tick, held buttons] at each tick below `ticks`
    whose held set differs from the tick before (nothing is held before tick 0)."""
    out, prev = [], set()
    for t in range(ticks):
        keys = set(script(t))
        if keys != prev:
            out.append([t, [b for b in BUTTONS if b in keys]])
            prev = keys
    return out


def poke_list(pokes, ticks):
    """A script's pokes before tick `ticks`, as [tick, [[path, raw], …]] in tick order."""
    return [[t, [[p, v] for p, v in pokes[t]]] for t in sorted(pokes or {}) if t < ticks]


def diagnostic_summary(sidecars):
    """Counts over a diagnostic set's sidecars ({stem: sidecar}) for MANIFEST.json:
    how many assert a code, a full position, a line only, or no position."""
    stems = sorted(sidecars)
    line_only = [s for s in stems if sidecars[s]["line"] is not None and sidecars[s]["column"] is None]
    no_position = [s for s in stems if sidecars[s]["line"] is None]
    no_code = [s for s in stems if sidecars[s]["code"] is None]
    return {
        "cases": len(stems), "with_code": len(stems) - len(no_code), "without_code": len(no_code),
        "line_and_column": len(stems) - len(line_only) - len(no_position),
        "line_only": len(line_only), "no_position": len(no_position),
        "line_only_cases": line_only, "no_position_cases": no_position, "no_code_cases": no_code,
    }


def update_manifest(path, **sections):
    """Replace the given top-level sections of MANIFEST.json, keeping the others,
    so `syntax` and `traces` runs each leave the other's counts alone."""
    try:
        with open(path, encoding="utf-8") as f:
            manifest = json.load(f)
    except FileNotFoundError:
        manifest = {}
    manifest["generated_by"] = "scripts/freeze_fixtures.py"
    manifest.update(sections)
    order = ["generated_by", "parse", "diagnostics", "traces"]
    manifest = {k: manifest[k] for k in order if k in manifest} | \
        {k: v for k, v in manifest.items() if k not in order}
    write_json(path, manifest)


_S6_LINE = re.compile(r"^(\d+)\.ldh:(\d+):(\d+) in (.+?): error\[(D-[A-Z0-9-]+)\]: (.*)$")


def parse_s6_rendering(text):
    """spikes/s6/diagnostics.md ▸ The ten programs, rendered: the first fenced block
    after that heading (or the first fenced block at all), one finding per file."""
    start = text.find("## The ten programs, rendered")
    text = text[start:] if start >= 0 else text
    m = re.search(r"^```\n(.*?)^```", text, re.M | re.S)
    if not m:
        raise ValueError("no rendering block")
    out, cur = {}, None
    for ln in m.group(1).splitlines():
        f = _S6_LINE.match(ln)
        if f:
            cur = {"code": f.group(5), "line": int(f.group(2)), "column": int(f.group(3)),
                   "item": f.group(4), "message": f.group(6), "remedy": None, "fix": None}
            out[f.group(1)] = cur
        elif cur is not None and ln.startswith("  remedy: "):
            cur["remedy"] = ln[len("  remedy: "):]
        elif cur is not None and ln.startswith("  fix: "):
            cur["fix"] = ln[len("  fix: "):]
        elif ln.strip():
            raise ValueError(f"unrecognized rendering line: {ln!r}")
    return out


# ---- writing ------------------------------------------------------------------

def rel(path):
    return os.path.relpath(path, REPO)


def fresh(path):
    shutil.rmtree(path, ignore_errors=True)
    os.makedirs(path)


def write(path, text):
    os.makedirs(os.path.dirname(path), exist_ok=True)
    with open(path, "w", encoding="utf-8", newline="") as f:
        f.write(text)


def write_json(path, obj):
    write(path, json.dumps(obj, indent=2, ensure_ascii=False) + "\n")


def write_rows_json(path, obj):
    """A JSON object whose list values are written one element per line, for
    key changes and pokes that indent=2 would spread over many lines each."""
    parts = []
    for k, v in obj.items():
        if isinstance(v, list) and v:
            rows = ",\n".join("    " + json.dumps(x, ensure_ascii=False) for x in v)
            parts.append(f"  {json.dumps(k)}: [\n{rows}\n  ]")
        else:
            parts.append(f"  {json.dumps(k)}: {json.dumps(v, ensure_ascii=False)}")
    write(path, "{\n" + ",\n".join(parts) + "\n}\n")


# ---- syntax: parse and diagnostics --------------------------------------------

def record_checker_tests(gc):
    """Run every grammar test file's suite with check_code wrapped; return every call
    a test made directly, as Records in call order. Exits if a suite fails."""
    sys.path.insert(0, HERE)
    files = grammar_test_files(HERE)
    modules = {os.path.realpath(f): importlib.import_module(os.path.basename(f)[:-3]) for f in files}
    for path, mod in modules.items():
        if mod.gc is not gc:
            raise SystemExit(f"{mod.__name__} imported a second ldh_grammar_check")
    original, records, current = gc.check_code, [], [None]

    def check_code(parser, code):
        msg = original(parser, code)
        caller = os.path.realpath(sys._getframe(1).f_code.co_filename)
        if caller not in modules:
            return msg   # main() or another helper of the checker, not a test's own call
        rec = Record(current[0], code, msg, source=rel(caller))
        records.append(rec)
        return None if msg is None else RecordedStr(msg, rec)

    class Result(unittest.TextTestResult):
        def startTest(self, test):
            current[0] = test.id().partition(".")[2]
            super().startTest(test)

    gc.check_code = check_code
    try:
        suite = unittest.TestSuite(unittest.defaultTestLoader.loadTestsFromModule(m)
                                   for m in modules.values())
        out = io.StringIO()
        result = unittest.TextTestRunner(stream=out, resultclass=Result, verbosity=0).run(suite)
    finally:
        gc.check_code = original
    if not result.wasSuccessful():
        sys.stderr.write(out.getvalue())
        raise SystemExit("freeze: a scripts/test_ldh_grammar_*.py suite fails; nothing frozen")
    print(f"grammar suites: {len(files)} files, {result.testsRun} tests, {len(records)} check_code calls recorded")
    return records


def freeze_syntax():
    sys.path.insert(0, HERE)
    gc = importlib.import_module("ldh_grammar_check")
    parser = gc.build_parser()
    parse_dir, diag_dir = os.path.join(FIXTURES, "parse"), os.path.join(FIXTURES, "diagnostics")
    fresh(parse_dir)
    fresh(diag_dir)
    failures = []

    def freeze_clean(dest, code, origin):
        err = gc.check_code(parser, code)
        if err is not None:
            failures.append(f"{origin}: {err}")
            return 0
        write(dest, code)
        return 1

    s4 = sorted(f for f in os.listdir(os.path.join(REPO, "spikes", "s4")) if f.endswith(".ldh"))
    n_s4 = sum(freeze_clean(os.path.join(parse_dir, "s4", f),
                            open(os.path.join(REPO, "spikes", "s4", f), encoding="utf-8").read(),
                            f"spikes/s4/{f}") for f in s4)
    design = sorted(os.path.join(REPO, "project", "design", f)
                    for f in os.listdir(os.path.join(REPO, "project", "design")) if f.endswith(".md"))
    n_design = 0
    for md in design:
        for b in gc.extract_blocks(open(md, encoding="utf-8").read(), md):
            n_design += freeze_clean(os.path.join(parse_dir, "design", design_block_name(md, b.line) + ".ldh"),
                                     b.code, f"{rel(md)}:{b.line}")

    records = record_checker_tests(gc)
    n_ok, checker_sidecars = 0, {}
    for name, rec in zip(case_names([r.test for r in records]), records):
        if rec.message is None:
            write(os.path.join(parse_dir, "checker", name + ".ldh"), rec.code)
            n_ok += 1
        else:
            write(os.path.join(diag_dir, "checker", name + ".ldh"), rec.code)
            checker_sidecars[name] = {"source": rec.source, **expectation(rec)}
            write_json(os.path.join(diag_dir, "checker", name + ".json"), checker_sidecars[name])

    errors = os.path.join(REPO, "spikes", "s6", "errors")
    rendered = parse_s6_rendering(open(os.path.join(REPO, "spikes", "s6", "diagnostics.md"), encoding="utf-8").read())
    files = sorted(f[:-4] for f in os.listdir(errors) if f.endswith(".ldh"))
    if files != sorted(rendered):
        raise SystemExit(f"freeze: spikes/s6/errors has {files}, diagnostics.md renders {sorted(rendered)}")
    s6_sidecars = {}
    for stem in files:
        code = open(os.path.join(errors, stem + ".ldh"), encoding="utf-8").read()
        write(os.path.join(diag_dir, "s6", stem + ".ldh"), code)
        s6_sidecars[stem] = {"source": "spikes/s6/diagnostics.md", **rendered[stem],
                             "checker_message": gc.check_code(parser, code)}
        write_json(os.path.join(diag_dir, "s6", stem + ".json"), s6_sidecars[stem])
    s6_caught = [s for s in files if s6_sidecars[s]["code"] in (s6_sidecars[s]["checker_message"] or "")]
    update_manifest(
        os.path.join(FIXTURES, "MANIFEST.json"),
        parse={"s4": n_s4, "design": n_design, "checker": n_ok},
        diagnostics={
            "checker": diagnostic_summary(checker_sidecars),
            "s6": {"cases": len(files),
                   "parse": [s for s in files if s6_sidecars[s]["checker_message"] is None],
                   "checker_gives_the_code": s6_caught},
        },
    )
    print(f"parse: s4 {n_s4}, design {n_design}, checker {n_ok}; "
          f"diagnostics: checker {len(checker_sidecars)}, s6 {len(files)}")
    for f in failures:
        print(f"does not parse, not frozen: {f}", file=sys.stderr)
    return 1 if failures else 0


# ---- traces ---------------------------------------------------------------------

# (program, script, ticks frozen, ticks the spike runs, ROM, whether that ROM agrees).
# Pong and platformer traces are prefixes of the spike's 3,600-tick runs, chosen for
# size (fixtures/README.md ▸ traces has the coverage each prefix keeps).
TRACES = (
    ("pong", "pong-score", 600, 3600, "spikes/s1/rom/pong", True),
    ("pong", "pong-rally", 1200, 3600, "spikes/s1/rom/pong", True),
    ("pong", "pong-idle", 1200, 3600, "spikes/s1/rom/pong", True),
    ("pong", "pong-mash", 600, 3600, "spikes/s1/rom/pong", True),
    ("pong", "pong-track", 600, 3600, "spikes/s1/rom/pong", True),
    ("plat", "plat-run", 600, 3600, "spikes/s7/rom/plat", True),
    ("plat", "plat-exit", 600, 3600, "spikes/s7/rom/plat", True),
    ("plat", "plat-mash", 600, 3600, "spikes/s7/rom/plat", True),
    ("das", "das", 120, 120, "spikes/s2/rom/das", True),
    ("event", "event", 60, 60, "spikes/s2/rom/ev", True),
    ("r13-wait", "r13-wait", 60, 60, "spikes/s2/rom/r13_wait", True),
    ("r13-for", "r13-for", 12, 12, "spikes/s2/rom/r13_for", True),
    ("r13-walk", "r13-walk", 20, 20, "spikes/s2/rom/r13_walk", True),
    ("r19-susp", "r19-susp", 20, 20, "spikes/s2/rom/r19_susp", True),
    ("r19-kill", "r19-kill", 16, 16, "spikes/s2/rom/r19_kill", True),
    ("r19-press", "r19-press", 24, 24, "spikes/s2/rom/r19_press", True),
    ("r19-freeze", "r19-freeze", 20, 20, "spikes/s2/rom/r19_freeze", True),
    ("r19-owner", "r19-owner", 20, 20, "spikes/s2/rom/r19_owner", True),
    ("r19-self", "r19-self", 20, 20, "spikes/s2/rom/r19_self", True),
    ("r19-scenes", "r19-scenes", 22, 22, "spikes/s2/rom/r19_scenes", True),
    ("r19-scenes", "r19-sw", 22, 22, "spikes/s2/rom/r19_scenes", True),
    ("r19-vec", "r19-vec", 22, 22, "spikes/s2/rom/r19_vec", True),
    ("r19-m", "r19-m", 18, 18, "spikes/s2/rom/r19_m", True),
    ("r19-nest", "r19-nest", 18, 18, "spikes/s2/rom/r19_nest", True),
    ("r19-hit", "r19-hit", 20, 20, "spikes/s2/rom/r19_hit", True),
    ("r19-start", "r19-start", 18, 18, "spikes/s2/rom/r19_start", True),
    ("r19-start", "r19-start2", 18, 18, "spikes/s2/rom/r19_start", True),
)
FLAGS = ["--order", "decl", "--rng", "design"]   # interp.py's defaults, written out


def pong_layout():
    """spikes/s1/layout.json adapted by s1layout.py. Its output names S1's globals
    by symbol, so the .sym it reads (for a drift report only) is not needed:
    layout.json's own addresses stand in."""
    import s1layout
    with open(os.path.join(REPO, "spikes", "s1", "layout.json")) as f:
        s1 = json.load(f)
    syms = {sym: int(s1[path]["address"].lstrip("$"), 16) for path, sym in s1layout.SYMBOL.items() if path in s1}
    out, _ = s1layout.adapt(s1, syms)
    return out


def freeze_traces():
    sys.path.insert(0, S2)
    import programs
    import num
    out_dir = os.path.join(FIXTURES, "traces")
    fresh(out_dir)
    cases = {}
    for prog, script, ticks, full, rom, agrees in TRACES:
        case = os.path.join(out_dir, script)
        os.makedirs(case)
        trace = os.path.join(case, "trace.jsonl")
        p = subprocess.run([sys.executable, "-I", "-B", os.path.join(S2, "interp.py"), prog, script, str(ticks),
                            trace, *FLAGS], capture_output=True, text=True)
        if p.returncode:
            raise SystemExit(f"freeze: interp.py {prog} {script}: {p.stdout}{p.stderr}")
        with open(trace) as f:
            ticks_seen = [json.loads(ln)["tick"] for ln in f]
        if ticks_seen != list(range(1, ticks + 1)):
            raise SystemExit(f"freeze: {script}'s trace is not records 1..{ticks}")
        if prog == "pong":
            layout = pong_layout()
        else:
            with open(os.path.join(S2, "layout", f"{prog}.json")) as f:
                layout = json.load(f)
        write_json(os.path.join(case, "layout.json"), layout)
        write_rows_json(os.path.join(case, "input.json"), {
            "ticks": ticks,
            "keys": key_changes(programs.SCRIPTS[script], ticks),
            "pokes": poke_list(programs.POKES.get(script), ticks),
        })
        write_json(os.path.join(case, "case.json"), {
            "kind": "trace", "program": prog, "script": script, "ticks": ticks, "spike_ticks": full,
            "command": f"python3 -I -B spikes/s2/interp.py {prog} {script} {ticks} OUT.jsonl {' '.join(FLAGS)}",
            "rom": rom, "rom_agrees": agrees,
        })
        cases[script] = {"ticks": ticks, "spike_ticks": full, "bytes": os.path.getsize(trace),
                         "rom": rom, "rom_agrees": agrees}
        print(f"trace {script}: {ticks} ticks, {cases[script]['bytes']} bytes")
    vec_dir = os.path.join(out_dir, "numeric")
    os.makedirs(vec_dir)
    vecs = num.interp_vectors(num.cases()) + num.mixed_types_vectors()
    write(os.path.join(vec_dir, "vectors.jsonl"), "".join(json.dumps(v, sort_keys=True) + "\n" for v in vecs))
    write_json(os.path.join(vec_dir, "case.json"), {
        "kind": "vectors", "source": "spikes/s2/num.py (interp_vectors, mixed_types_vectors)",
        "rom": "spikes/s2/rom/num", "rom_agrees": True, "count": len(vecs),
    })
    by_kind = {}
    for v in vecs:
        by_kind[v["kind"]] = by_kind.get(v["kind"], 0) + 1
    update_manifest(os.path.join(FIXTURES, "MANIFEST.json"), traces={
        "cases": cases,
        "trace_bytes": sum(c["bytes"] for c in cases.values()),
        "numeric": {"vectors": len(vecs), "by_kind": by_kind},
    })
    print(f"numeric: {len(vecs)} vectors")
    return 0


def main(argv=None):
    which = (argv if argv is not None else sys.argv[1:]) or ["all"]
    if which not in (["syntax"], ["traces"], ["all"]):
        print(__doc__.split("\n\n")[1], file=sys.stderr)
        return 2
    rc = 0
    if which[0] in ("syntax", "all"):
        rc |= freeze_syntax()
    if which[0] in ("traces", "all"):
        rc |= freeze_traces()
    return rc


if __name__ == "__main__":
    sys.exit(main())
