#!/usr/bin/env python3
# /// script
# requires-python = ">=3.10"
# dependencies = ["lark==1.3.1", "interegular==0.3.3"]
# ///
"""Guard the Rust parser (crates/ldh-syntax) against drift from scripts/ldh.lark.

Usage:
  uv run --no-cache scripts/ldh_syntax_drift.py [--n N] [--seed S] [--keep DIR] [--report]

Takes every program under fixtures/parse/, adds N damaged copies of them
(a token deleted, duplicated, swapped with its neighbor, moved to a new line,
or replaced by a grammar word, or a string with a template hole damaged inside
its quotes; default N=2000, seed 1), and for each program with a template
hole, copies whose first hole holds a body only a post-parse check judges
(HOLE_BODIES: bare `map`, refused outside a scene's body), copies with the
brace escapes `\\{` and `\\}` around and inside the first hole and in the first
string with no brace (BRACE_ESCAPES, BRACE_TEXT), fixed programs for conditions
and for optional chaining and `??` (CONDITION_STMTS, CHAIN_STMTS) and `& ^ |`
mixes (BITMIX_STMTS), asks
ldh_grammar_check.check_code whether each is accepted, writes the sample as
JSON lines, and runs `cargo test -p ldh-syntax --test it -- --ignored drift::`
on it, which fails listing each program the two parsers judge differently.
D-PATTERN-MISSING-PAYLOAD counts as accepted: it is ldh-check's, not the
parser's. Exit status is cargo's. --keep DIR writes the sample to
DIR/drift-cases.jsonl and leaves it there; otherwise it goes in a temporary
directory that is deleted afterwards.

--report also compares each program's first diagnostic, code and position,
and prints how many programs differ, counted by kind (`python D-SYNTAX, rust
accepts`, `D-SYNTAX at another position`). It is a report, not a gate: the
exit status is still the accept/reject test's. Some D-SYNTAX positions can
never match, where Lark's lexer splits text differently from the Rust lexer,
and D-NESTING-TOO-DEEP is Rust's alone (02 ▸ Nesting limits).

Not every disagreement is Rust's. Until the twenty-third round (rulings ▸
Twenty-third round 1), Lark's contextual lexer matched a keyword literal with
no word boundary where no IDENT may stand, so `variable: u8 = 0` lexed as
`var iable: u8 = 0` and was accepted (seed 2, --n 8000: the one disagreement
in 8093 programs). The checker now lexes whole words, and the same run found
none in 8098 (2026-11-09, as did the default run and seed 3).
"""

import argparse
import glob
import json
import os
import random
import re
import subprocess
import sys
import tempfile

HERE = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(HERE)

# Python-checker codes the Rust parser leaves to ldh-check.
LEFT_TO_CHECK = ("D-PATTERN-MISSING-PAYLOAD",)

# Roughly the language's tokens: raw strings, strings, words and numbers,
# two- and three-character operators, then any other single character.
_TOKEN = re.compile(r'"""[\s\S]*?"""|"(?:\\.|[^"\\\n])*"|\w+|\.\.=|<<=|>>=|[-+]\|=|[-+*]%=|[-+]\||[-+*]%|[=!<>]=|=>|->|&&|\|\||<<|>>|\.\.|\?\?|\?\.|\S')

# Words and symbols a replacement may write.
_JUNK = ["}", "{", "(", ")", "else", "with", "=", ",", "and", "if", "let", "var", "spawn", "await",
         "map", "hud", "fn x()", "ring", "<", ">", "\n", ";", "max", "speed", "at", "_", "0x10", "8x8",
         "pool", "recycle", "sprites", "cycle", "keep", "sprites cycle", "?",
         "part", "part x (a)", "from \"f.png\"", "seamless", "fade", "seamless fade 4",
         "for", "in", "..", "..=", ":", "[for i in 0..2: i]", "for i in",
         "voices", "all", "voices all", "voices wave, noise",
         "raster", "raster road", "raster road scroll.x { lines 0..8: 0 }",
         "?.", "?.x", "??", "?? 0", "?? 0 + 1", "+ 1 ??"]

# What a damaged template hole (rulings ▸ Forty-second round 5) may gain: braces, a
# format's colon, operators, words, a stray escape, and whole holes, among them holes
# that only the post-parse checks refuse, and only outside a scene's body (bare `map`,
# review rv15 M3).
HOLE_JUNK = ["{", "}", ":", ":3", ":fx", ":", " ", "+", "(", ")", "[", ".", ",", ";", "'",
             "x", "if", "let", "\\u{7B}", "\\{", "\\}", "{a}", "{a:03}", "{}", "{a b}", "{f(1)}", "...",
             "{map}", "{map:3}", "{f(map)}", "map"]


def accepts(message):
    """True if a check_code message (None for success) means the parser should accept."""
    if message is None:
        return True
    return any(f": {code}:" in message or message.startswith(code) for code in LEFT_TO_CHECK)


_POSITIONED = re.compile(r"(\d+):(\d+): ([A-Z]-[A-Z0-9-]+):")


def python_key(message):
    """`L:C:CODE` of a check_code message, None where the parser should accept, or the
    message itself when it names no position (a Lark failure outside UnexpectedInput)."""
    if accepts(message):
        return None
    m = _POSITIONED.match(message)
    return f"{m[1]}:{m[2]}:{m[3]}" if m else message


def _code(key):
    return key.rsplit(":", 1)[-1] if key is not None else None


def disagreement(python_message, rust_key):
    """The kind of disagreement between a check_code message and Rust's first diagnostic
    as `L:C:CODE` (None for accepts), or None where they agree on code and position."""
    ours = python_key(python_message)
    if ours == rust_key:
        return None
    if ours is None:
        return f"python accepts, rust {_code(rust_key)}"
    if rust_key is None:
        return f"python {_code(ours)}, rust accepts"
    if _code(ours) != _code(rust_key):
        return f"python {_code(ours)}, rust {_code(rust_key)}"
    return f"{_code(ours)} at another position"


def report_lines(python_messages, rust_keys):
    """The --report summary: how many programs disagree, then a count per kind."""
    from collections import Counter

    kinds = Counter(k for k in map(disagreement, python_messages, rust_keys) if k is not None)
    lines = [f"{sum(kinds.values())} of {len(rust_keys)} programs disagree on code or position"]
    lines += [f"  {n}  {kind}" for kind, n in sorted(kinds.items(), key=lambda kv: (-kv[1], kv[0]))]
    return lines


def mutants(sources, n, seed):
    """n damaged copies of the (name, text) sources, each differing from its source."""
    rng = random.Random(seed)
    out = []
    while len(out) < n:
        name, text = sources[rng.randrange(len(sources))]
        spans = [m.span() for m in _TOKEN.finditer(text)]
        if not spans:
            continue
        i = rng.randrange(len(spans))
        a, b = spans[i]
        op = rng.randrange(6)
        holed = [s for s in spans if text[s[0]] == '"' and "{" in text[s[0]:s[1]]
                 and not text.startswith('"""', s[0])]
        if op == 5 and holed:
            new = damage_hole(text, holed[rng.randrange(len(holed))], rng)
        elif op == 0:
            new = text[:a] + text[b:]
        elif op == 1:
            new = text[:b] + " " + text[a:b] + text[b:]
        elif op == 2 and i + 1 < len(spans):
            c, d = spans[i + 1]
            new = text[:a] + text[c:d] + text[b:c] + text[a:b] + text[d:]
        elif op == 3:
            new = text[:a] + "\n" + text[a:]
        else:
            new = text[:a] + rng.choice(_JUNK) + text[b:]
        if new != text:
            out.append((f"{name}#{len(out)}", new))
    return out


def damage_hole(text, span, rng):
    """`text` with the string literal at `span`, which has a hole, damaged inside its
    quotes: a character deleted, or one of HOLE_JUNK written before one."""
    a, b = span
    k = rng.randrange(a + 1, b - 1) if b - a > 2 else a + 1
    if rng.randrange(2) == 0:
        return text[:k] + text[k + 1:]
    return text[:k] + rng.choice(HOLE_JUNK) + text[k:]


def sample(sources, n, seed):
    """The sources themselves, their hole bodies and brace escapes, the condition
    programs, then n mutants of the sources."""
    return (list(sources) + hole_bodies(sources) + brace_escapes(sources) + conditions()
            + chains() + bitmixes() + wraps() + mutants(sources, n, seed))


# Conditions (rulings ▸ Forty-seventh round 8, 9 and 13): `if let b`, chains, `guard`,
# whole and half-written, each the statement before `y = 2` in a proc, so a refusal
# shows whether the parse goes on. Words a pattern takes (`_`, `none`) after `let`.
CONDITION_STMTS = [
    "if let b { x = 1 }", "if let b { x = 1 } else { x = 2 }",
    "if let b, b.hp < 3, let t = near(b) { x = 1 } else { x = 2 }", "if a, b { x = 1 }",
    "if f(a, b), (c, d) == e, [g, h][0] { x = 1 }", "if let x = a, b { x = 1 }",
    "if a, let k = spawn K(hp: 1) in ks, k.hp > 0 { x = 1 }",
    "if a { x = 1 } else if let b, b > 1 { x = 2 } else if let c = d { x = 3 } else { x = 4 }",
    "if let s = b { x = 1 } else if c { x = 2 }", "if let b,\n     b < 3 { x = 1 }",
    "if let (a, b) = p, a > b { x = 1 }", "if let .Some(v) = o, let w = v { x = 1 }",
    "guard let b, b < 3 else { return }", "guard a else { return }",
    "guard let x = f(), let k = spawn K in ks else { return }",
    "guard let b, let c = d, e else { return }",
    "if let { x = 1 }", "if a, { x = 1 }", "if a, b, { x = 1 }", "if , a { x = 1 }",
    "if a,, b { x = 1 }", "if let b, else { x = 1 }", "if let b.c { x = 1 }",
    "if let _ { x = 1 }", "if let none { x = 1 }", "if let if { x = 1 }", "if let b = { x = 1 }",
    "if let b c { x = 1 }", "if let b { x = 1 }\n  else { x = 2 }", "if let b { } else if { }",
    "x = if a, b { 1 } else { 2 }", "guard let b { x = 1 }", "guard else { return }",
    "guard a, else { return }", "guard let b", "guard let b\n  else { return }",
    "guard a else return", "guard a else { return } else { x = 1 }", "var guard = 1",
    "guard = 1", "x = guard", "match a {\n    1 => guard a else { return }\n  }",
]


def conditions():
    """Each of CONDITION_STMTS as the first statement of a proc."""
    return [(f"condition#{i}", "proc p() {\n  " + s + "\n  y = 2\n}\n")
            for i, s in enumerate(CONDITION_STMTS)]


# Optional chaining and `??` (rulings ▸ Fifty-first round 12 and 16; the optional-chaining
# design ▸ P1), whole and half-written, each the statement before `y = 2` in a proc. `??`
# stands beside every operator it does and does not mix with: an arithmetic, shift or
# bitwise operand unparenthesized on either side is refused after the Python checker's
# parse (ldh_grammar_coalesce) and during the Rust parser's, so these are where the two
# could part.
_MIXED = ("+", "-", "+|", "-|", "+%", "-%", "*", "*%", "/", "%", "<<", ">>", "&", "^", "|")
CHAIN_STMTS = [
    "x = b?.vx", "x = bs[0]?.pos.y", "x = a?.target?.hp", "x = b?.hist.pop()",
    "b?.hist.push(3)", "walkers[0]?.squashed = true", "w?.hp -= 1", "b?.pos.x +|= 2",
    "if let y = paddles[0]?.pos.y { x = y }", "x = b ?.vx", "x = a ?? b ?? c",
    "x = p?.hp ?? 0 == 3", "x = a ?? 0..3", "x = p?.hp ?? (0 + 1)", "x = (p?.hp ?? 0) + 1",
    "x = x ?? 0 as u8", "x = x ?? -1", "x = x ?? ~1", "d = b?.facing ?? .down", "x = a ??\n    0",
    "x = !a ?? b", "x = a ?? b && c", "x = a ?? b is .Fire", "x = f(a ?? b, c)", "x = [a ?? b]",
    'text "{b?.hp ?? 0}" at (0, 0)', 'text "{b?.hp ?? 0 + 1}" at (0, 0)',
    "x = p?.hp ?? 0 + 1", "x = a + 1 ?? 0", "x = a ?? b * 2 + c", "x = a ?? b * 2 ?? c",
    "x = b?.(1)", "x = b?.[0]", "x = b?.", "x = b?[0]", "x = b?. vx", "x = b?.map", "x = ?? a",
    "x = a ??", "x = a ?? ?? b", "x = a\n  ?? b", "b?. = 1", "b?.x?.y = 1", "b?.x(1)?.y = 2",
    "&b?.x", "f(&b?.x)", "x = a ?.. b",
] + [f"x = a ?? b {op} c" for op in _MIXED] + [f"x = b {op} c ?? a" for op in _MIXED]


def chains():
    """Each of CHAIN_STMTS as the first statement of a proc."""
    return [(f"chain#{i}", "proc p() {\n  " + s + "\n  y = 2\n}\n")
            for i, s in enumerate(CHAIN_STMTS)]


# Mixes of `& ^ |`, refused unparenthesized (rulings ▸ Fifty-second round 6).
_BITS = ("&", "^", "|")
BITMIX_STMTS = [
    "x = (a & b) | c", "x = a & (b | c)", "x = a & b & c", "x = a & b & c | d ^ e",
    "x = a << 1 & b + 2 | c", "x = (a | b & c) + 1", "if a & b ^ c > 0 {\n  }",
    'text "{a | b & c}" at (0, 0)', "x = a &\n    b | c", "x = a ?? b & c | d",
] + [f"x = a {f} b {g} c" for f in _BITS for g in _BITS]


def bitmixes():
    """Each of BITMIX_STMTS as the first statement of a proc."""
    return [(f"bitmix#{i}", "proc p() {\n  " + s + "\n  y = 2\n}\n")
            for i, s in enumerate(BITMIX_STMTS)]


# The wrapping operators `+% -% *%` and their compound forms (rulings ▸ Fifty-second round
# 1), beside the remainder `%` they share a character with, spaced and not, at a line's end
# and start, and half-written.
_WRAPS = ("+%", "-%", "*%")
WRAP_STMTS = [
    "x = a % b", "x = a%b", "x %= y", "x%=y", "x = a+%b", "x = a +%b", "x = a+% b",
    "x = a +% -b", "x = a*%-1", "x = a -%-b", "x = a +% b * c", "x = a *% b + c",
    "x = a + b -% c", "x = a % b *% c", "x = a +% b << 1", "x = a -% b +| c",
    "x = a +%\n    b", "x = a\n  +% b", "x = a\n  % b", "x = a %\n    b", "x +%=\n    1",
    "x = a + % b", "x = a * % b", "x = a %+ b", "x = a %% b", "x = a +%% b", "x = a +%= b",
    "x = +% a", "x = a +%", "x +% = 1", "x + %= 1", "x %+= 1", "v.x *%= 2", "b?.hp +%= 1",
    'text "{a +% b}" at (0, 0)', "x = (a +% b) as! u8", "x = a +% b as u8",
] + [f"x = a {op} b" for op in _WRAPS] + [f"x {op}= 1" for op in _WRAPS]


def wraps():
    """Each of WRAP_STMTS as the first statement of a proc."""
    return [(f"wrap#{i}", "proc p() {\n  " + s + "\n  y = 2\n}\n")
            for i, s in enumerate(WRAP_STMTS)]


# Hole bodies that parse and that only a post-parse check judges: bare `map` is refused
# outside a scene's body and accepted inside one (review rv15 M3).
HOLE_BODIES = ["map", "f(map):3"]


def hole_bodies(sources):
    """For each source with a template hole, one copy per HOLE_BODIES entry with the
    body of its first hole replaced, so the hole lands in the source's own context."""
    sys.path.insert(0, HERE)
    from ldh_template import template_pieces

    out = []
    for name, text in sources:
        for m in _TOKEN.finditer(text):
            a, b = m.span()
            if text[a] != '"' or text.startswith('"""', a):
                continue
            holes = [p for p in template_pieces(text[a + 1:b - 1]) if p[0] == "hole"]
            if holes:
                _, open_at, _, close = holes[0]
                start, end = a + 1 + open_at + 1, a + 1 + close
                out += [(f"{name}#hole-{body}", text[:start] + body + text[end:])
                        for body in HOLE_BODIES]
                break
    return out


# `\{` and `\}` (rulings ▸ Forty-third round 7), written over a source's first hole:
# `<hole>` is the hole as written, `<body>` what lies between its braces. Beside the hole
# an escaped brace is text; inside it, it opens and closes nothing, so the last three are
# refused.
BRACE_ESCAPES = ["\\{<hole>\\}", "\\}<hole>", "<hole>\\{", "\\\\<hole>\\\\\\{",
                 "{\\{<body>}", "{<body>\\}}", "{<body>\\}"]

# Written after the opening quote of a source's first string with no brace, template or
# not: text either way.
BRACE_TEXT = "\\{x\\}"


def brace_escapes(sources):
    """For each source, one copy per BRACE_ESCAPES entry written over its first hole, then
    one with BRACE_TEXT in its first string that holds no brace."""
    sys.path.insert(0, HERE)
    from ldh_template import template_pieces

    out = []
    for name, text in sources:
        holed = plain = False
        for m in _TOKEN.finditer(text):
            a, b = m.span()
            if text[a] != '"' or text.startswith('"""', a):
                continue
            body = text[a + 1:b - 1]
            holes = [p for p in template_pieces(body) if p[0] == "hole"]
            if holes and not holed:
                holed = True
                _, open_at, _, close = holes[0]
                start, end = a + 1 + open_at, a + 1 + close + 1
                hole, inner = text[start:end], text[start + 1:end - 1]
                out += [(f"{name}#brace-{i}",
                         text[:start] + e.replace("<hole>", hole).replace("<body>", inner) + text[end:])
                        for i, e in enumerate(BRACE_ESCAPES)]
            elif "{" not in body and "}" not in body and not plain:
                plain = True
                out.append((f"{name}#brace-text", text[:a + 1] + BRACE_TEXT + text[a + 1:]))
            if holed and plain:
                break
    return out


def load_sources():
    paths = sorted(glob.glob(os.path.join(REPO, "fixtures", "parse", "*", "*.ldh")))
    out = []
    for p in paths:
        with open(p, encoding="utf-8") as f:
            out.append((os.path.relpath(p, REPO), f.read()))
    return out


def main(argv=None):
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("--n", type=int, default=2000)
    ap.add_argument("--seed", type=int, default=1)
    ap.add_argument("--keep", metavar="DIR")
    ap.add_argument("--report", action="store_true",
                    help="also print how many programs differ in first code or position, by kind")
    args = ap.parse_args(argv)

    sys.path.insert(0, HERE)
    import ldh_grammar_check as lgc

    parser = lgc.build_parser()
    cases = sample(load_sources(), args.n, args.seed)
    with tempfile.TemporaryDirectory() as tmp:
        out_dir = args.keep or tmp
        os.makedirs(out_dir, exist_ok=True)
        path = os.path.join(out_dir, "drift-cases.jsonl")
        accepted = 0
        with open(path, "w", encoding="utf-8") as f:
            for name, text in cases:
                try:
                    message = lgc.check_code(parser, text)
                except Exception as e:  # a Lark failure outside UnexpectedInput is still a rejection
                    message = f"{type(e).__name__}: {e}"
                ok = accepts(message)
                accepted += ok
                f.write(json.dumps({"name": name, "source": text, "accepts": ok, "python": message}) + "\n")
        print(f"{len(cases)} programs, {accepted} accepted by ldh_grammar_check; sample in {path}", flush=True)
        env = dict(os.environ, LDH_DRIFT_CASES=path)
        cmd = ["cargo", "test", "--quiet", "-p", "ldh-syntax", "--test", "it", "--"]
        if args.report:
            print("\n".join(compare_positions(path, env, cmd)))
        return subprocess.call(cmd + ["--ignored", "drift::the_parser_accepts"], cwd=REPO, env=env)


def compare_positions(path, env, cmd):
    """Runs the drift test that writes Rust's first diagnostic per case, then compares it
    with the Python message in the sample at `path`: the --report lines."""
    rust_path = os.path.join(os.path.dirname(path), "drift-rust.jsonl")
    status = subprocess.call(cmd + ["--ignored", "--exact", "drift::write_the_first_diagnostic_of_each_case"],
                             cwd=REPO, env=dict(env, LDH_DRIFT_RUST=rust_path))
    if status != 0:
        return [f"--report: cargo exited {status}; no comparison"]
    with open(path, encoding="utf-8") as f:
        pythons = [json.loads(line)["python"] for line in f if line.strip()]
    with open(rust_path, encoding="utf-8") as f:
        rusts = [json.loads(line)["rust"] for line in f if line.strip()]
    return report_lines(pythons, rusts)


if __name__ == "__main__":
    sys.exit(main())
