#!/usr/bin/env python3
"""Freeze the syntax fixtures, the programs the Rust parser must read and reprint.

Usage (from the repo root):
  python3 -B -I scripts/freeze_fixtures.py [syntax]

`syntax`, the default and only step, rewrites fixtures/parse/design afresh (so a
moved design block leaves no stale file) and copies the four example games
over their twins in fixtures/parse/s4, rewrites the parse counts in
fixtures/MANIFEST.json, then runs the Rust parser's fixture test over them
(cargo). fixtures/README.md documents the format and provenance; it holds no
counts and is not written here.

parse/s4: the S4 corpus. Four of its twelve are the example games
(examples/<game>/<game>.ldh, in EXAMPLES), copied byte for byte; the other
eight are static, since spike S4's folder was retired on 2026-11-20.
parse/design: every ```ldh block in project/design/*.md, named by its part and
Markdown line. Neither is parsed here: `cargo test -p ldh-syntax --test it
fixtures::every_parse_program` checks that every program under parse/ parses
and reprints, and the run exits 1 if it does not.

Static, not written: parse/checker and diagnostics/, frozen from the Lark
grammar checker's suites, retired on 2026-11-12 (rulings ▸ Fifty-seventh round
1); and traces/, frozen from spike S2's interpreter, retired with the spike on
2026-11-20 (rulings ▸ Hundred-twenty-second round 7).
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
PARSE_TEST = "fixtures::every_parse_program_parses_and_reprints_byte_for_byte"
# The example games whose twins are in parse/s4.
EXAMPLES = ("platformer", "pong", "scroller", "sokoban")


# ---- helpers (tested in test_freeze_fixtures.py) ---------------------------------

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


# ---- syntax: parse/s4 and parse/design ------------------------------------------

def write_syntax(repo, fixtures):
    """Rewrite `fixtures`/parse/design and the example games' twins in parse/s4
    from `repo`'s sources, and their counts in MANIFEST.json; return ({set: count},
    warnings for skipped fences)."""
    parse_dir = os.path.join(fixtures, "parse")
    for game in EXAMPLES:
        src = os.path.join(repo, "examples", game, game + ".ldh")
        with open(src, encoding="utf-8", newline="") as fh:
            write(os.path.join(parse_dir, "s4", game + ".ldh"), fh.read())
    s4 = sorted(f for f in os.listdir(os.path.join(parse_dir, "s4")) if f.endswith(".ldh"))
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


def main(argv=None):
    which = (argv if argv is not None else sys.argv[1:]) or ["syntax"]
    if which != ["syntax"]:
        print(__doc__.split("\n\n")[1], file=sys.stderr)
        return 2
    return freeze_syntax()


if __name__ == "__main__":
    sys.exit(main())
