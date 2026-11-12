#!/usr/bin/env python3
# /// script
# requires-python = ">=3.10"
# dependencies = ["lark==1.3.1", "interegular==0.3.3"]
# ///
"""Parse every fenced ```ldh block in the design against scripts/ldh.lark.

Usage:
  uv run --no-cache scripts/ldh_grammar_check.py [--conflicts] [PATH...]

PATH is a Markdown file (its ```ldh fences are extracted) or a .ldh file (parsed
whole). With no PATH, it reads project/2026-11-07-loadhigh-design.md and
project/design/*.md. Each failure prints as file:line:col: message, where line
is the line in the Markdown file. The summary line counts blocks found, parsed
and failed; exit 0 when every block parsed, 1 otherwise. A fence whose tag starts with `ldh`
but is not exactly ```ldh (`~~~ldh`, ````ldh, ```ldh title) is not checked; it
gets a `warning:` on stderr and does not change the exit code.

Every run first builds the grammar with Lark's strict=True, which raises on any
shift/reduce or reduce/reduce conflict; a conflict is a failure (exit 1) even if
every block parses. --conflicts additionally lists the resolutions Lark logs
while building the parser, for spike S4. An LALR(1) grammar with no conflicts is
unambiguous by construction, so there is no separate ambiguity check; an Earley
re-parse was tried and dropped, because Earley needs Lark's basic lexer, which
cannot keep the contextual keywords contextual (`dmg` in `game X { target: dmg }`
lexes as a keyword).

This file also holds the pieces of the language that are not in the .lark
grammar: a `.` that touches no operand before it is retagged LDOT, the dot of an
implicit member `.down` (rulings ▸ Twenty-fifth round 1; open question 36); whole-word
keywords (the postlexer has the lexer accept IDENT in every
state, so `variable` is never `var iable`), the newline-termination rule
(02-grammar.md ▸ Lexical rules), applied as a Lark postlexer over _NL and SEMI
tokens, the reserved-word list (a
reserved word where a name could stand is D-RESERVED-NAME, named even where the lexer read
`hud` or `messages` as a scene declaration's keyword, and where no name could stand it is
D-SYNTAX, `wait press if`; `.start` after anything but a button set's bare name (`held`,
`pressed`, `released`) is D-RESERVED-NAME (Twenty-third round 3); `const` is
D-CONST-SPELLING; `else` or `with` starting the line after a `}` is
D-ELSE-ON-NEW-LINE; `fn`, `proc` or `task` then a name where a member starts,
inside any declaration (a raster too), is D-CALLABLE-NOT-TOP-LEVEL), the names for a failed parse (a
contextual keyword that begins a statement, an await or a button wait, written as a name
there, is D-KEYWORD-AS-NAME, `anim = 3`; any other is D-SYNTAX, `unexpected X; expected
Y`, positioned past the last character at the end of the input; rulings ▸ Twenty-third
round 2 and 4), and these checks after the parse: an operand of `??` that is an
unparenthesized arithmetic, shift or bitwise expression is D-SYNTAX naming both readings
(ldh_grammar_coalesce; rulings ▸ Fifty-first round 16); an unparenthesized mix of two
different operators among `& ^ |` is D-SYNTAX naming both readings (ldh_grammar_bitmix;
rulings ▸ Fifty-second round 6); a scene setting (`map`,
`hud`, `messages`, `sprites`, `voices`) inside an actor is D-SCENE-SETTING-IN-ACTOR (rulings ▸
Twelfth round 19); `animtiles` frame lists of unequal length are
D-ANIMTILES-UNEQUAL-LISTS (Twelfth round 26); two `asm` bodies or two `sprite`
overrides for one target are D-ASM-TARGET-TWICE and D-SPRITE-TARGET-TWICE;
bare `map` outside a scene's body is D-MAP-OUTSIDE-SCENE (Twelfth round 3);
and D-PATTERN-MISSING-PAYLOAD (Thirteenth round 3): a match-arm, `if let` or
`let` sub-pattern with no parentheses that is either `.Name` where some union
in the same file declares `Name` with a payload, when no payload-free variant
or enum member in the file has that name, or a two-segment `Union.Name` whose
union in the file declares `Name` with a payload. The fix text is given unless
unions sharing the name give it different arities.
Tests: scripts/test_ldh_grammar_*.py.

The pieces live beside this file, one concern each: ldh_grammar_words (word lists, token
names), ldh_grammar_errors, ldh_grammar_newline (the postlexer's rules), ldh_grammar_parser
(building the parser), ldh_grammar_failure (naming a failed parse), ldh_grammar_tree (the
post-parse checks, with ldh_grammar_coalesce for `??`'s operands and ldh_grammar_bitmix for
`& ^ |` mixes) and ldh_grammar_blocks
(Markdown fences). This file is the command line
and the one name every script and test imports: check_code, build_parser and the rest are
re-exported here.
"""

import argparse
import sys

from ldh_grammar_blocks import Block, FenceError, extract_blocks, load_blocks  # noqa: F401
from ldh_grammar_errors import ReservedWordError, SpellingError, escape_text  # noqa: F401
from ldh_grammar_failure import keyword_read_as_name, parse_error
from ldh_grammar_newline import NewlineState, terminate  # noqa: F401
from ldh_grammar_parser import build_parser, collect_conflicts, strict_error  # noqa: F401
from ldh_grammar_tree import check_tree
from ldh_grammar_words import (  # noqa: F401
    BOM, DEFAULT_PATHS, GRAMMAR_PATH, HERE, REPO, RESERVED, RESERVED_TOKEN, Tok,
)


def check_code(parser, code):
    """Parse one program and run the post-parse checks; return None on success or
    `line:col: message`."""
    # One leading byte-order mark is accepted silently (rulings ▸ Twenty-eighth round 3).
    code = code[1:] if code.startswith(BOM) else code
    tree, err = _parse(parser, code, "start")
    if err is not None:
        return err
    return check_holes(parser, tree) or check_tree(tree, code=code)


def check_holes(parser, tree, in_scene=False):
    """The first malformed template hole in `tree` (ldh_template), or None. A hole is an
    expression in the tree as ldh-syntax parses it, so its own tree gets the post-parse
    checks, in its place: bare `map` in a hole is D-MAP-OUTSIDE-SCENE outside a scene's
    body, and the holes of a string inside a hole are checked too."""
    from lark import Tree
    from ldh_template import check_holes as first_bad_hole

    def parse_hole(text, scene):
        hole, err = _parse(parser, text, "expr")
        if err is not None or not isinstance(hole, Tree):  # a lone name or number is a token
            return err
        return check_holes(parser, hole, scene) or check_tree(hole, scene, text)

    return first_bad_hole(tree, parse_hole, in_scene)


def _parse(parser, code, start):
    """Parse `code` from the rule `start`; return (tree, None), or (None, `line:col: message`)."""
    from lark.exceptions import UnexpectedInput

    parser.options.postlex.resume = None
    try:
        return parser.parse(code, start=start, on_error=lambda e: keyword_read_as_name(parser, e)), None
    except (ReservedWordError, SpellingError) as e:
        return None, str(e)
    except UnexpectedInput as e:
        return None, parse_error(parser, e, code)


def main(argv=None):
    ap = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    ap.add_argument("paths", nargs="*", default=DEFAULT_PATHS)
    ap.add_argument("--conflicts", action="store_true", help="print LALR conflicts Lark resolved")
    args = ap.parse_args(argv)

    # The grammar must be conflict-free: a strict build is part of every run.
    strict = strict_error()
    if strict is not None:
        print(f"error: ldh.lark has an LALR conflict: {strict.strip()}")
    if args.conflicts:
        conflicts = collect_conflicts()
        print(f"lalr conflicts resolved by lark: {len(conflicts)}")
        for c in conflicts:
            print(f"  {c}")

    parser = build_parser()
    warnings = []
    try:
        blocks = load_blocks(args.paths, warnings)
    except FenceError as e:
        print(f"error: {e}")
        return 1
    for w in warnings:
        print(f"warning: {w}", file=sys.stderr)

    failed = 0
    for b in blocks:
        err = check_code(parser, b.code)
        if err is not None:
            failed += 1
            line, _, rest = err.partition(":")
            print(f"{b.path}:{b.line + int(line) - 1}:{rest}")
    print(f"grammar: {'conflict-free (strict build)' if strict is None else 'CONFLICTS'}  "
          f"files: {len(args.paths)}  blocks: {len(blocks)}  parsed: {len(blocks) - failed}  failed: {failed}")
    return 1 if failed or strict is not None else 0


if __name__ == "__main__":
    sys.exit(main())
