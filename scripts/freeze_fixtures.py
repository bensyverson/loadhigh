#!/usr/bin/env python3
"""Freeze the spikes' outputs as fixtures/, the data the Rust crates must reproduce.

Usage (from the repo root):
  python3 -B -I scripts/freeze_fixtures.py [syntax|traces|all]

`syntax` rewrites fixtures/parse/s4 and fixtures/parse/design, then runs the Rust
parser's fixture test over them (cargo); `traces` rewrites fixtures/traces;
`all`, the default, does both. Each set's directory is deleted and written
afresh, so a moved design block leaves no stale file, and its counts in
fixtures/MANIFEST.json are rewritten. fixtures/README.md documents the format
and provenance; it holds no counts and is not written here.

parse/s4: spikes/s4/*.ldh, byte for byte. parse/design: every ```ldh block in
project/design/*.md, named by its part and Markdown line. Neither is parsed
here: `cargo test -p ldh-syntax --test it fixtures::every_parse_program` checks
that every program under parse/ parses and reprints, and the run exits 1 if it
does not.

parse/checker and diagnostics/ are not written: they were frozen from the Lark
grammar checker's suites, retired on 2026-11-12 (rulings ▸ Fifty-seventh round 1),
and are now static data.

traces: spikes/s2/interp.py's JSONL traces for the cases in TRACES, each with
its key script and pokes as data and its ROM-side layout; and num.py's
interpreter-side numeric vectors.
"""

import json
import os
import re
import shutil
import subprocess
import sys
from dataclasses import dataclass

sys.dont_write_bytecode = True

HERE = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(HERE)
FIXTURES = os.path.join(REPO, "fixtures")
S2 = os.path.join(REPO, "spikes", "s2")
BUTTONS = ["a", "b", "select", "start", "right", "left", "up", "down"]  # interp.BUTTONS' order
PARSE_TEST = "fixtures::every_parse_program_parses_and_reprints_byte_for_byte"
# num.py's record of the vectors whose bytes rom/num matched on its last run with gbcli.
NUM_ROM_CHECKED = os.path.join(S2, "num_rom_checked.jsonl")


# ---- helpers (tested in test_freeze_fixtures.py) ---------------------------------

def vector_key(v):
    """A numeric vector's line in vectors.jsonl, which names it exactly."""
    return json.dumps(v, sort_keys=True)


def numeric_rom_check(vecs, checked):
    """(whether rom/num matched every vector that has ROM bytes, the rows it did
    not check). `checked` holds the vector_key of each vector it matched; a vector
    with no `want` (a D-MIXED-TYPES pair) has no ROM side."""
    unchecked = [v["row"] for v in vecs if "want" in v and vector_key(v) not in checked]
    return not unchecked, unchecked


def read_rom_checked(path):
    if not os.path.exists(path):
        return set()
    with open(path, encoding="utf-8") as f:
        return {vector_key(json.loads(ln)) for ln in f if ln.strip()}


@dataclass
class Block:
    line: int  # 1-based Markdown line of the block's first code line
    code: str


class FenceError(Exception):
    pass


_FENCE_OPEN = re.compile(r"^(\s*)```ldh\s*$")
_FENCE_LIKE = re.compile(r"^\s*(```+|~~~+)\s*ldh", re.IGNORECASE)
_FENCE_CLOSE = re.compile(r"^\s*```\s*$")


def extract_blocks(text, path, warnings=None):
    """The fenced ```ldh blocks of a Markdown text, dedented to the fence.

    A fence whose tag starts with `ldh` but is not exactly ```ldh (`~~~ldh`,
    ````ldh, ```ldh title) is skipped; if `warnings` is a list, a line for each
    is appended, since a skipped block is never frozen.
    """
    blocks, lines = [], text.split("\n")
    i = 0
    while i < len(lines):
        m = _FENCE_OPEN.match(lines[i])
        if not m:
            if warnings is not None and _FENCE_LIKE.match(lines[i]):
                warnings.append(f"{path}:{i + 1}: fence `{lines[i].strip()}` is not ```ldh, so it is not frozen")
            i += 1
            continue
        indent, start = m.group(1), i + 1
        body = []
        j = start
        while j < len(lines) and not _FENCE_CLOSE.match(lines[j]):
            line = lines[j]
            body.append(line[len(indent):] if line.startswith(indent) else line.lstrip())
            j += 1
        if j >= len(lines):
            raise FenceError(f"{path}:{i + 1}: unterminated ```ldh fence")
        blocks.append(Block(start + 1, "".join(l + "\n" for l in body)))
        i = j + 1
    return blocks


def design_block_name(md_path, line):
    """`01-language.L42`: the part and the Markdown line of the block's first code line."""
    return f"{os.path.splitext(os.path.basename(md_path))[0]}.L{line}"


def design_blocks(repo, warnings=None):
    """{name: code} for every ```ldh block in `repo`/project/design/*.md."""
    directory = os.path.join(repo, "project", "design")
    out = {}
    for f in sorted(os.listdir(directory)):
        if f.endswith(".md"):
            md = os.path.join(directory, f)
            with open(md, encoding="utf-8") as fh:
                for b in extract_blocks(fh.read(), os.path.relpath(md, repo), warnings):
                    out[design_block_name(md, b.line)] = b.code
    return out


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


# ---- writing ------------------------------------------------------------------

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


# ---- syntax: parse/s4 and parse/design ------------------------------------------

def write_syntax(repo, fixtures):
    """Rewrite `fixtures`/parse/s4 and parse/design from `repo`'s sources, and their
    counts in MANIFEST.json; return ({set: count}, warnings for skipped fences)."""
    parse_dir = os.path.join(fixtures, "parse")
    s4_src = os.path.join(repo, "spikes", "s4")
    fresh(os.path.join(parse_dir, "s4"))
    s4 = sorted(f for f in os.listdir(s4_src) if f.endswith(".ldh"))
    for f in s4:
        with open(os.path.join(s4_src, f), encoding="utf-8", newline="") as fh:
            write(os.path.join(parse_dir, "s4", f), fh.read())
    fresh(os.path.join(parse_dir, "design"))
    warnings = []
    design = design_blocks(repo, warnings)
    for name, code in design.items():
        write(os.path.join(parse_dir, "design", name + ".ldh"), code)
    checker = [f for f in os.listdir(os.path.join(parse_dir, "checker")) if f.endswith(".ldh")]
    counts = {"s4": len(s4), "design": len(design), "checker": len(checker)}
    update_manifest(os.path.join(fixtures, "MANIFEST.json"), parse=counts)
    return counts, warnings


def freeze_syntax():
    counts, warnings = write_syntax(REPO, FIXTURES)
    print(f"parse: s4 {counts['s4']}, design {counts['design']} (checker {counts['checker']}, static)")
    for w in warnings:
        print(f"warning: {w}", file=sys.stderr)
    p = subprocess.run(["cargo", "test", "--quiet", "-p", "ldh-syntax", "--test", "it", PARSE_TEST],
                       cwd=REPO, capture_output=True, text=True)
    if p.returncode:
        sys.stderr.write(p.stdout + p.stderr)
        print("freeze: a program under fixtures/parse does not parse or reprint (above); "
              "fix its source and re-run", file=sys.stderr)
        return 1
    return 0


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
    ("plat", "plat-run", 600, 3600, "spikes/s7/rom/plat", False),
    ("plat", "plat-exit", 600, 3600, "spikes/s7/rom/plat", False),
    ("plat", "plat-mash", 600, 3600, "spikes/s7/rom/plat", False),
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

# Why a ROM listed false in TRACES does not agree, written to case.json as
# `rom_disagrees`. The platformer's: rulings ▸ Eighty-second round 7 (question 436).
PLAT_ROM = ("interp.py's animation counter follows 04 §7 ▸ Animation as ruled (a different "
            "animation restarts the cycle, a frozen actor's counter stops, it wraps at the "
            "cycle's length); S7's DrawActor16 does not yet, so an animating actor's frame "
            "differs until spikes/s7/rom/plat is rebuilt with the same counter "
            "(rulings ▸ Eighty-second round 7, question 436)")
ROM_DISAGREES = {"plat-run": PLAT_ROM, "plat-exit": PLAT_ROM, "plat-mash": PLAT_ROM}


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
            **({"rom_disagrees": ROM_DISAGREES[script]} if not agrees else {}),
        })
        cases[script] = {"ticks": ticks, "spike_ticks": full, "bytes": os.path.getsize(trace),
                         "rom": rom, "rom_agrees": agrees}
        print(f"trace {script}: {ticks} ticks, {cases[script]['bytes']} bytes")
    vec_dir = os.path.join(out_dir, "numeric")
    os.makedirs(vec_dir)
    vecs = num.interp_vectors(num.cases()) + num.mixed_types_vectors()
    write(os.path.join(vec_dir, "vectors.jsonl"), "".join(vector_key(v) + "\n" for v in vecs))
    agrees, unchecked = numeric_rom_check(vecs, read_rom_checked(NUM_ROM_CHECKED))
    case = {
        "kind": "vectors", "source": "spikes/s2/num.py (interp_vectors, mixed_types_vectors)",
        "rom": "spikes/s2/rom/num", "rom_agrees": agrees, "count": len(vecs),
    }
    if unchecked:
        case["rom_unchecked"] = unchecked
        print(f"numeric: {len(unchecked)} vectors not matched on rom/num; run spikes/s2/num.py with gbcli",
              file=sys.stderr)
    write_json(os.path.join(vec_dir, "case.json"), case)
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
