#!/usr/bin/env python3
# /// script
# requires-python = ">=3.10"
# dependencies = ["lark==1.3.1", "interegular==0.3.3"]
# ///
"""Guard the Rust parser (crates/ldh-syntax) against drift from scripts/ldh.lark.

Usage:
  uv run --no-cache scripts/ldh_syntax_drift.py [--n N] [--seed S] [--keep DIR]

Takes every program under fixtures/parse/, adds N damaged copies of them
(a token deleted, duplicated, swapped with its neighbor, moved to a new line,
or replaced by a grammar word; default N=2000, seed 1), asks
ldh_grammar_check.check_code whether each is accepted, writes the sample as
JSON lines, and runs `cargo test -p ldh-syntax --test drift -- --ignored`
on it, which fails listing each program the two parsers judge differently.
D-PATTERN-MISSING-PAYLOAD counts as accepted: it is ldh-check's, not the
parser's. Exit status is cargo's. --keep DIR writes the sample to
DIR/drift-cases.jsonl and leaves it there; otherwise it goes in a temporary
directory that is deleted afterwards.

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
_TOKEN = re.compile(r'"""[\s\S]*?"""|"(?:\\.|[^"\\\n])*"|\w+|\.\.=|<<=|>>=|[-+]\|=|[-+]\||[=!<>]=|=>|->|&&|\|\||<<|>>|\.\.|\S')

# Words and symbols a replacement may write.
_JUNK = ["}", "{", "(", ")", "else", "with", "=", ",", "and", "if", "let", "var", "spawn", "await",
         "map", "hud", "fn x()", "ring", "<", ">", "\n", ";", "max", "speed", "at", "_", "0x10", "8x8"]


def accepts(message):
    """True if a check_code message (None for success) means the parser should accept."""
    if message is None:
        return True
    return any(f": {code}:" in message or message.startswith(code) for code in LEFT_TO_CHECK)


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
        op = rng.randrange(5)
        if op == 0:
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


def sample(sources, n, seed):
    """The sources themselves, then n mutants of them."""
    return list(sources) + mutants(sources, n, seed)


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
        print(f"{len(cases)} programs, {accepted} accepted by ldh_grammar_check; sample in {path}")
        env = dict(os.environ, LDH_DRIFT_CASES=path)
        cmd = ["cargo", "test", "--quiet", "-p", "ldh-syntax", "--test", "drift", "--", "--ignored"]
        return subprocess.call(cmd, cwd=REPO, env=env)


if __name__ == "__main__":
    sys.exit(main())
