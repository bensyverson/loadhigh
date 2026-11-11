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
round 2 and 4), and these checks after the parse: a scene setting (`map`,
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
Tests: scripts/test_ldh_grammar_check.py.
"""

import argparse
import glob
import logging
import os
import re
import sys
from dataclasses import dataclass

HERE = os.path.dirname(os.path.abspath(__file__))
GRAMMAR_PATH = os.path.join(HERE, "ldh.lark")
REPO = os.path.dirname(HERE)
DEFAULT_PATHS = [os.path.join(REPO, "project", "2026-11-07-loadhigh-design.md")] + sorted(
    glob.glob(os.path.join(REPO, "project", "design", "*.md"))
)

# Words that can never be identifiers (02-grammar.md ▸ Keywords). Every other
# keyword is contextual: a keyword only where the grammar expects it.
RESERVED = frozenset(
    """actor as asm await back break const continue cut else emit enum every false fn
    for game goto hud if in inout is kill let loop map match menu messages music none on palette
    par play pool proc protocol race raster record repeat return rng saved say scene sfx song
    spawn sprite start suspend table task test text tiles true union until use var wait when
    while with yield""".split()
)
# Reserved words that also open a scene declaration (`hud top 1`, `messages rows 4 at row 14`).
# Where a member may start, the contextual lexer reads them as that keyword, so a name such
# as `hud()` in a scene body fails on the token after the keyword; these words say what the
# keyword opens, so the refusal can name the word (rulings ▸ Fourteenth round 1; S6 gap 8).
SCENE_DECL_WORDS = {
    "hud": "it opens a scene's HUD declaration, hud top 1",
    "messages": "it opens a scene's message-box declaration, messages rows 4 at row 14",
}

# A newline after one of these continues the statement. The rule looks only at
# the token before the newline, never at the next one, with one exception below:
# Lark's contextual lexer lexes each token in the parser's current state, so a
# postlexer cannot peek at tokens. The grammar therefore accepts a TERM before a
# closing bracket, and `else`, `with` and `finally` must share a line with the `}`
# before them, as in Go.
#
# The exception (rulings ▸ Thirty-ninth round 2; open question 95): a line break
# before `part` after the `)` of a sprite's frame list or of a part continues the
# sprite. The look ahead reads the source text after the break, not a token, so the
# lexer never runs ahead of the parser.
# A comment is taken whole, to its line's end, so nothing inside it can be read a second
# way: a pattern that let `//` start a comment anywhere backtracked without bound over a
# banner of slashes.
PART_WORD = re.compile(r"(?:\s+|//[^\n]*(?:\n|\Z))*+part(?![A-Za-z0-9_])")
CONTINUES_AFTER = frozenset(
    """+ - * / % & | ^ << >> && || == != < <= > >= .. ..= +| -| , ( [ { = += -= *= /= %=
    &= |= ^= <<= >>= +|= -|= => -> else with finally""".split()
)
# Lark names the anonymous "ring" terminal of ldh.lark's `type` rule RING. The
# contextual lexer yields it only where a type may start, so `ring` stays an
# ordinary IDENT everywhere else (`ring < 4` is a comparison).
RING_TOKEN = "RING"
# The "start" terminal, which the contextual lexer yields only after `.`, in ldh.lark's
# `button_field` (rulings ▸ Twenty-third round 3).
START_TOKEN = "START"
# The postlexer's type for a reserved word lexed as IDENT, where the state did not take it
# as its keyword. No rule takes it, so the parse stops there, and check_code asks the parser
# whether a name could have stood: D-RESERVED-NAME if so, D-SYNTAX if not.
RESERVED_TOKEN = "RESERVED"
LITERAL_TYPES = frozenset(("STRING", "RAWSTRING", "CHAR"))


@dataclass
class Tok:
    type: str
    value: str
    line: int
    column: int
    end: int = None  # the offset just past the token in the source, where known


@dataclass
class Block:
    path: str
    line: int  # 1-based line of the first code line, in `path`
    code: str


class FenceError(Exception):
    pass


# Reserved words that continue the statement on the line before, as in Go (02 ▸ Lexical rules).
JOINS_PREVIOUS_LINE = frozenset(("else", "with"))


# Keywords that open a callable, which is legal only at the top level (02 ▸ Items).
CALLABLE_WORDS = frozenset(("fn", "proc", "task"))

# Contextual keywords that begin something where a name could also stand: a statement or a
# test statement (after a line break, `;` or `{`), what follows `await`, or a button wait
# after `wait`. There the keyword reading wins, so the word written as a name is
# D-KEYWORD-AS-NAME, not a parse error at the token after it (rulings ▸ Twenty-third round
# 2). Keyed by the token before the word (STATEMENT_START for a statement's start), then
# the word, giving what it begins.
STATEMENT_START = "statement start"
TEST_WORDS = ("press", "hold", "release", "tick", "expect", "screen", "set", "seed", "sav",
              "power_cycle")
KEYWORD_STARTS = {
    # `sprites` and `voices` begin a scene setting only where an owner's member starts, the
    # one state in which the lexer reads each as the keyword (rulings ▸ Thirty-first round,
    # Thirty-fifth round 1).
    STATEMENT_START: {"anim": "an anim statement", "allow": "an allow tear block",
                      "sprites": "a scene's sprite setting, sprites cycle",
                      "voices": "a scene's voices setting, voices all",
                      **{w: f"a test's {w} statement" for w in TEST_WORDS}},
    "await": {"fade": "a screen fade, await fade out 8", "dialog": "a dialog box, await dialog lines"},
    "wait": {"press": "a button wait, wait press a", "release": "a button wait, wait release a"},
}


class ReservedWordError(Exception):
    """A reserved word where a name was written: D-RESERVED-NAME, or D-CONST-SPELLING for
    `const`, which is reserved so that its own diagnostic can fix it, or D-ELSE-ON-NEW-LINE
    for a reserved `else` or `with` that starts the line after a `}` (08 ▸ catalog)."""

    def __init__(self, tok, after_brace_line=False, declares=None):
        if declares is not None:
            msg = (f"D-CALLABLE-NOT-TOP-LEVEL: {tok.value} {declares} is declared inside another "
                   f"declaration; fn, proc and task are top level only. Move it out, and pass "
                   f"the actor or values it needs as parameters")
        elif after_brace_line and tok.value in JOINS_PREVIOUS_LINE:
            msg = (f"D-ELSE-ON-NEW-LINE: {tok.value} must share a line with the }} before it; "
                   f"ldh fix joins them")
        elif tok.value == "const":
            msg = "D-CONST-SPELLING: const is not a declaration in LoadHigh; write let"
        else:
            why = SCENE_DECL_WORDS.get(tok.value)
            why = f" ({why})" if why else ""
            msg = f"D-RESERVED-NAME: `{tok.value}` is a reserved word{why}; rename it"
        super().__init__(f"{tok.line}:{tok.column}: {msg}")
        self.tok = tok


class SpellingError(Exception):
    """A spelling from another language that the checker names (rulings ▸ Twenty-eighth
    round 5 and 10): `...` is D-RANGE-SPELLING, and `struct` then a name at an item's start
    is D-RECORD-SPELLING. `struct` is not reserved, so a field or local may be named it."""

    def __init__(self, tok, message):
        super().__init__(f"{tok.line}:{tok.column}: {message}")


RANGE_SPELLING = "D-RANGE-SPELLING: ... is spelled ..= in LoadHigh"


def _record_spelling(tok, tokens):
    """D-RECORD-SPELLING for `struct` at an item's start when a name follows on its line;
    else None. Peeking is safe: an item never starts with a name, so either way the parse
    ends at `struct`, and the peeked token is never needed."""
    try:
        nxt = next(tokens, None)
    except Exception:  # the lexer may refuse the next token in the parser's stale state
        nxt = None
    if nxt is not None and nxt.line == tok.line and _IDENT_TEXT.match(nxt.value) \
            and nxt.value not in RESERVED:
        return SpellingError(tok, f"D-RECORD-SPELLING: struct is not a declaration in LoadHigh; "
                                  f"write record {nxt.value}")
    return None


def _leading_dots(value):
    return len(value) - len(value.lstrip("."))


def _adjacent(prev, tok):
    return (prev is not None and prev.line == tok.line
            and prev.column + len(prev.value) == tok.column)


def escape_text(text):
    """`text` with every character that does not print written as an escape: `\\n`, `\\r`
    and `\\t` by name, any other control, format or non-space blank as `\\u{…}`, as
    ldh-syntax writes them (rulings ▸ Twenty-eighth round 3)."""
    named = {"\n": "\\n", "\r": "\\r", "\t": "\\t"}
    return "".join(named.get(c) or (c if _prints(c) else f"\\u{{{ord(c):x}}}") for c in text)


def _prints(c):
    """Whether `c` shows as a visible mark or a plain space: not a control (Cc), a format
    character (Cf) or a separator (Zl, Zp), and no blank but the space."""
    import unicodedata

    category = unicodedata.category(c)
    return c == " " or (category not in ("Cc", "Cf", "Zl", "Zp", "Zs") and not c.isspace())


def _is_scene_decl_keyword(tok):
    """True for `hud` or `messages` lexed as the keyword, not as a name."""
    return (tok is not None and tok.type != "IDENT" and tok.type not in LITERAL_TYPES
            and tok.value in SCENE_DECL_WORDS)


def _raster_setting_word(e):
    """The keyword `raster` just shifted in an owner body, where the parse failed on what
    follows it, or None. A top-level band's `raster` is not this: there the failure is the
    band's D-SYNTAX, as in ldh-syntax. An owner body's `scene` or `actor` token is still on
    the value stack, unreduced, while its members parse."""
    ip = getattr(e, "interactive_parser", None)
    stack = getattr(getattr(ip, "parser_state", None), "value_stack", None) or []
    if not stack:
        return None
    last = stack[-1]
    if getattr(last, "value", None) != "raster" or getattr(last, "type", "IDENT") == "IDENT":
        return None
    owners = ("scene", "actor")
    if any(getattr(v, "type", "IDENT") != "IDENT" and getattr(v, "value", None) in owners
           for v in stack):
        return last
    return None


_FENCE_OPEN = re.compile(r"^(\s*)```ldh\s*$")
_FENCE_LIKE = re.compile(r"^\s*(```+|~~~+)\s*ldh", re.IGNORECASE)
_FENCE_CLOSE = re.compile(r"^\s*```\s*$")


def extract_blocks(text, path, warnings=None):
    """Return the fenced ```ldh blocks of a Markdown text, dedented to the fence.

    A fence whose tag starts with `ldh` but is not exactly ```ldh (`~~~ldh`,
    ````ldh, ```ldh title) is skipped; if `warnings` is a list, a line for each
    is appended, since a skipped block is never checked.
    """
    blocks, lines = [], text.split("\n")
    i = 0
    while i < len(lines):
        m = _FENCE_OPEN.match(lines[i])
        if not m:
            if warnings is not None and _FENCE_LIKE.match(lines[i]):
                warnings.append(f"{path}:{i + 1}: fence `{lines[i].strip()}` is not ```ldh, so it is not checked")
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
        blocks.append(Block(path, start + 1, "".join(l + "\n" for l in body)))
        i = j + 1
    return blocks


def _continues_after(tok):
    return tok.type not in LITERAL_TYPES and tok.value in CONTINUES_AFTER


class NewlineState:
    """What the newline rule knows at the last token it yielded. A parse that resumes
    (check_code's retry of a keyword as a name) goes on with it, so the rule carries on
    from mid-file rather than from the start of one."""

    def __init__(self):
        self.prev = None  # the last token yielded, TERM included
        self.after_brace = False  # prev is a TERM that ended a line closing with `}`
        self.opens_member = True  # prev starts a line or follows `{`: a scene declaration may begin
        self.angles = 0  # open `ring<` type brackets (S4 edit E2)
        self.prev_closes_type = False  # prev is the `>` that closed a `ring<…>`, not an operator
        self.before = (None, None)  # the two tokens yielded before prev, nearest last
        self.depth = 0  # open braces: 0 is the top level, where items start
        self.dots, self.dots_start = 0, None  # the run of touching dot tokens ending at prev
        self.test_armed = False  # a `test` item has begun and its block not yet opened
        self.test_depth = None  # the brace depth of an open test block's body
        self.in_sprite = False  # a sprite item has begun and no TERM or `{` has followed
        self.text = None  # the source, for the one look ahead (PART_WORD); None: no look ahead


def terminate(tokens, state=None):
    """Apply the newline rule, streaming: _NL and SEMI become TERM, runs of TERM
    collapse to one, and no TERM follows an opener or starts the file. `state`, a
    NewlineState, is updated before each token is yielded, so a resumed parse can hand
    it back in."""
    s = NewlineState() if state is None else state
    prev, after_brace, opens_member = s.prev, s.after_brace, s.opens_member
    angles, prev_closes_type, before = s.angles, s.prev_closes_type, s.before
    depth, dots, dots_start = s.depth, s.dots, s.dots_start
    test_armed, test_depth = s.test_armed, s.test_depth
    in_sprite = s.in_sprite
    tokens = iter(tokens)
    for tok in tokens:
        # `...` lexes as `..` then a `.`, `.5` or another dot: D-RANGE-SPELLING at the run.
        lead = _leading_dots(tok.value) if tok.type not in LITERAL_TYPES else 0
        touching = dots and _adjacent(prev, tok)
        if lead and touching and dots + lead >= 3:
            raise SpellingError(dots_start, RANGE_SPELLING)
        if lead and lead == len(tok.value):
            dots, dots_start = (dots + lead, dots_start) if touching else (lead, tok)
        else:
            dots = 0
        if tok.type == "IDENT" and tok.value == "struct" and depth == 0 \
                and (prev is None or prev.type == "TERM"):
            misspelled = _record_spelling(tok, tokens)
            if misspelled is not None:
                raise misspelled
        if tok.type not in LITERAL_TYPES:
            depth += {"{": 1, "}": -1}.get(tok.value, 0)
            if tok.value == "{" and test_armed:
                test_armed, test_depth = False, depth
            elif tok.value == "}" and test_depth is not None and depth < test_depth:
                test_depth = None
        if tok.type not in LITERAL_TYPES and tok.value == "test" and depth == 0:
            test_armed = True
        if tok.type == "IDENT" and tok.value in RESERVED:
            starts_member = prev is None or prev.type == "TERM" or prev.value == "{"
            if starts_member and tok.value in CALLABLE_WORDS:
                misplaced = _misplaced_callable(tok, tokens)
                if misplaced is not None:
                    raise misplaced
            if tok.value == "const" or (after_brace and tok.value in JOINS_PREVIOUS_LINE):
                raise ReservedWordError(tok, after_brace_line=after_brace)
            # Whether a name could stand here is the parser's to say: check_code reads its
            # state when this token, which no rule takes, stops the parse.
            tok = Tok(RESERVED_TOKEN, tok.value, tok.line, tok.column)
        if tok.type == START_TOKEN and prev is not None and prev.value == "." \
                and not _after_bare_button_set(*before):
            raise ReservedWordError(tok)
        if tok.type == "DOT" and not _touches_operand(prev, tok):
            tok = Tok("LDOT", tok.value, tok.line, tok.column)
        if tok.type in ("_NL", "SEMI"):
            if opens_member and _is_scene_decl_keyword(prev):
                raise ReservedWordError(prev)  # `hud` alone: a name, since no declaration ends there
            if prev is None or prev.type == "TERM":
                continue
            if tok.type == "_NL" and _continues_after(prev) and not prev_closes_type:
                continue
            if tok.type == "_NL" and in_sprite and prev.value == ")" \
                    and prev.type not in LITERAL_TYPES and _part_follows(s.text, tok.end):
                continue
            tok = Tok("TERM", "", tok.line, tok.column)
        closes = False
        if tok.value == "<" and prev is not None and prev.type == RING_TOKEN:
            angles += 1
        elif tok.value == ">" and angles > 0:
            angles -= 1
            closes = True
        if tok.type == "TERM" or (tok.value == "{" and tok.type not in LITERAL_TYPES):
            in_sprite = False
        elif tok.value == "sprite" and tok.type not in ("IDENT", RESERVED_TOKEN) and depth == 0 \
                and (prev is None or prev.type == "TERM"):
            in_sprite = True
        opens_member = prev is None or prev.type == "TERM" or prev.value == "{"
        after_brace = tok.type == "TERM" and prev is not None and prev.value == "}"
        before = (before[1], prev)
        prev, prev_closes_type = tok, closes
        # Saved before the yield: a failed parse never asks for the next token.
        s.prev, s.after_brace, s.opens_member = prev, after_brace, opens_member
        s.angles, s.prev_closes_type, s.before = angles, prev_closes_type, before
        s.depth, s.dots, s.dots_start = depth, dots, dots_start
        s.test_armed, s.test_depth = test_armed, test_depth
        s.in_sprite = in_sprite
        yield tok
    if opens_member and _is_scene_decl_keyword(prev):
        raise ReservedWordError(prev)


def _part_follows(text, at):
    """True if the next word in `text` after offset `at`, past blanks, line breaks and
    comments, is `part`: the newline rule's one look ahead."""
    return text is not None and at is not None and PART_WORD.match(text, at) is not None


def _touches_operand(prev, dot):
    """True if `dot` directly follows, with no space, a token that can end an operand: a
    word that is not reserved, a literal or a closing bracket. Such a `.` is a field access;
    any other starts an implicit member, `.down` (rulings ▸ Twenty-fifth round 1 and
    Twenty-eighth round 5), so `dialog.show()` is never `dialog` of `.show()`, `x .y` is not
    a field access, and `return.up` returns `.up`."""
    if prev is None or prev.type == "TERM" or prev.line != dot.line:
        return False
    if prev.type not in LITERAL_TYPES and prev.value in RESERVED:
        return False
    last = prev.value[-1:] if prev.value else ""
    return (prev.column + len(prev.value) == dot.column
            and (last.isalnum() or last in "_)]\"'"))


def _after_bare_button_set(two_back, one_back):
    """True if `one_back`, the token before a `.`, is a button set's bare name: `held`,
    `pressed` or `released`, not itself after a `.` (`self.held` is a field). `.start`
    after anything else is the reserved word written as a name, D-RESERVED-NAME (a field
    named `start` would read as the start scene's declaration inside an actor, where the
    owner prefix is optional). Checked as the tokens stream, so it is reported in source
    order with the parse's own errors."""
    return (one_back is not None and one_back.type == "IDENT" and one_back.value in BUTTON_SETS
            and (two_back is None or two_back.value != "."))


_IDENT_TEXT = re.compile(r"[A-Za-z_][A-Za-z0-9_]*\Z")


def _misplaced_callable(tok, tokens):
    """D-CALLABLE-NOT-TOP-LEVEL for `fn`, `proc` or `task` lexed as a name where a member
    starts, if a name follows; else None, and the word is a reserved word like any other.
    Peeking is safe only here: either outcome ends the parse, the second at the reserved
    word, which no rule takes, so the peeked token is never needed."""
    try:
        nxt = next(tokens, None)
    except Exception:  # the lexer may refuse the next token in the parser's stale state
        nxt = None
    # A contextual keyword (`anim`, `set`) lexes as its keyword where a member starts,
    # but it is still a valid name for the misplaced callable.
    if nxt is not None and _IDENT_TEXT.match(nxt.value) and nxt.value not in RESERVED:
        return ReservedWordError(tok, declares=nxt.value)
    return None


def _grammar(grammar_text):
    if grammar_text is not None:
        return grammar_text
    with open(GRAMMAR_PATH, encoding="utf-8") as f:
        return f.read()


def build_parser(grammar_text=None, debug=False, strict=False):
    """Build the Lark LALR parser (ldh.lark by default) with the newline-rule
    postlexer. `strict=True` makes Lark raise GrammarError on any conflict."""
    from lark import Lark, Token
    from lark.lark import PostLex

    class LdhPostLexer(PostLex):
        # IDENT in every state makes keywords whole words: a word is lexed whole and only
        # then read as a keyword the state accepts (Lark folds a keyword literal into IDENT
        # when both are in a state), so `variable` is never `var` `iable` (rulings ▸
        # Twenty-third round 1).
        # DOT in every state lets the postlexer retag a `.` as LDOT where an implicit
        # member, not a field access, may start.
        always_accept = ("_NL", "SEMI", "IDENT", "DOT")

        def process(self, stream):
            # Streaming on purpose: the contextual lexer must not run ahead of the parser.
            # The last few tokens handed to the parser are kept for check_code's diagnostics,
            # and all of them in `history`, for the one that must look back past a branch's
            # condition (_in_arms_if_branch).
            # A resumed parse (check_code's retry) calls this again mid-file: the newline
            # rule goes on, its state kept, from the token fed in place of the keyword.
            resume, self.resume = getattr(self, "resume", None), None
            if resume is None:
                self.recent, self.history, self.state = [], [], NewlineState()
                self.state.text = getattr(self, "text", None)
            else:
                self.state.prev = resume
            toks = (Tok(t.type, str(t), t.line, t.column, t.end_pos) for t in stream)
            for t in terminate(toks, self.state):
                self.recent = self.recent[-2:] + [t]
                self.history.append(t)
                yield Token(t.type, t.value, line=t.line, column=t.column)

    class LdhLark(Lark):
        # The postlexer's one look ahead reads the source text (PART_WORD), which Lark
        # does not hand a postlexer, so every parse gives it the text first.
        # A file parses from `start`; a template hole's text from `expr` (check_holes).
        def parse(self, text, start="start", on_error=None):
            self.options.postlex.text = text
            return super().parse(text, start=start, on_error=on_error)

    text = _grammar(grammar_text)
    # A toy grammar (the conflict tests') may have no `expr`.
    starts = ["start", "expr"] if re.search(r"^\??expr\s*:", text, re.M) else ["start"]
    return LdhLark(text, parser="lalr", lexer="contextual", start=starts,
                   postlex=LdhPostLexer(), debug=debug, strict=strict, propagate_positions=True)


def strict_error(grammar_text=None):
    """Build with strict=True; return None, or Lark's message naming the first problem.

    Strict mode checks two stages: the LALR tables (GrammarError on any
    conflict) and then the lexer (LexError on two terminals that can match the
    same text, a check that needs the `interegular` package, declared above).
    """
    from lark.exceptions import GrammarError, LexError

    try:
        build_parser(grammar_text, strict=True)
    except (GrammarError, LexError) as e:
        return str(e)
    return None


# A scene setting parses in any owner body, so that an actor that declares one gets a
# named diagnostic rather than a bare parse error (rulings ▸ Twelfth round 19: the
# toolchain never silently ignores input it parsed).
SCENE_SETTINGS = {"map_decl": "map", "hud_decl": "hud", "messages_decl": "messages",
                  "sprites_decl": "sprites", "voices_decl": "voices", "raster_decl": "raster"}


def check_tree(tree, in_scene=False):
    """Checks that sit after the parse; return None or `line:col: message`. `in_scene`
    says `tree` lies in a scene's body, as a template hole's may (check_holes)."""
    for actor in tree.find_data("actor"):
        for body in actor.find_data("owner_body"):
            for member in body.children:
                name = getattr(member, "data", None)
                if name in SCENE_SETTINGS:
                    word = SCENE_SETTINGS[name]
                    return (f"{member.meta.line}:{member.meta.column}: D-SCENE-SETTING-IN-ACTOR: "
                            f"`{word}` is a scene setting; move it to the scene that shows this actor")
    # Every list in one declaration steps on the same tick, so each needs the same count
    # (04 §7 ▸ Background tile animation; rulings ▸ Twelfth round 26).
    for decl in tree.find_data("animtiles"):
        lists = [c for c in decl.children if getattr(c, "data", None) == "animframes"]
        first = len(lists[0].children)
        for lst in lists[1:]:
            if len(lst.children) != first:
                return (f"{lst.meta.line}:{lst.meta.column}: D-ANIMTILES-UNEQUAL-LISTS: "
                        f"animtiles {decl.children[0]}: ({lists[0].children[0]}, …) has {first} frames "
                        f"and ({lst.children[0]}, …) has {len(lst.children)}; the lists step together, "
                        f"so each needs the same count")
    return (_target_twice(tree) or (None if in_scene else _map_outside_scene(tree))
            or _bare_payload_pattern(tree))


# The objects whose fields are the buttons (02 ▸ Lexical rules), after which `start` names
# the Start button (rulings ▸ Twenty-third round 3).
BUTTON_SETS = frozenset(("held", "pressed", "released"))


def _target_twice(tree):
    """One raw body per target in an `asm` item, one override per target on a `sprite`:
    a second would be parsed and never used (08 ▸ D-ASM-TARGET-TWICE, D-SPRITE-TARGET-TWICE)."""
    for item in tree.find_data("asm_item"):
        seen = {}
        for body in item.children:
            if getattr(body, "data", None) != "asm_body":
                continue
            target = str(body.children[0])
            if target in seen:
                return (f"{body.meta.line}:{body.meta.column}: D-ASM-TARGET-TWICE: asm {item.children[0]} "
                        f"has two {target} bodies (the first at line {seen[target]}); a build uses one, "
                        f"so delete the other or tag it for its own target")
            seen[target] = body.meta.line
    for sprite in tree.find_data("sprite"):
        kids, seen = sprite.children, set()
        for tok, nxt in zip(kids, kids[1:]):
            # An override is a target name followed by its file; frame names follow `(`.
            if getattr(tok, "type", None) == "IDENT" and getattr(nxt, "type", None) == "STRING" \
                    and tok is not kids[0]:
                if str(tok) in seen:
                    return (f"{tok.line}:{tok.column}: D-SPRITE-TARGET-TWICE: sprite {kids[0]} names "
                            f"an override for {tok} twice; a build uses one, so delete the other")
                seen.add(str(tok))
    return None


def _map_outside_scene(tree):
    """Bare `map` is the current scene's map, so it means something only in a scene's body
    (03 ▸ Asset handles; rulings ▸ Twelfth round 3); elsewhere it is D-MAP-OUTSIDE-SCENE."""
    inside = {id(n) for scene in tree.find_data("scene") for n in scene.find_data("scene_map")}
    for n in tree.find_data("scene_map"):
        if id(n) not in inside:
            return (f"{n.meta.line}:{n.meta.column}: D-MAP-OUTSIDE-SCENE: bare map names the current "
                    f"scene's map only inside a scene's body; name the scene (Level.map) or pass the map in")
    return None


def _bare_payload_pattern(tree):
    """A variant pattern with no parentheses does not match a variant with a payload (03
    ▸ Unions; rulings ▸ Thirteenth round 3). Without types the checker cannot tell which
    union a match is on, so in a match arm, `if let` or `let` pattern (nested ones
    included) it flags a sub-pattern with no parentheses that is either `.Name` where
    `Name` is a payload variant of some union in this file and no payload-free variant or
    enum member here, or a two-segment `Union.Name` whose union in this file declares
    `Name` with a payload. A bare name binds (Twenty-fifth round 1), so it is never
    flagged. When unions sharing the name give it different arities,
    the message gives no fix text, since the fix depends on which one is meant."""
    payload, bare, unions = {}, set(), {}
    for union in tree.find_data("union"):
        uname = str(union.children[0])
        for variant in union.children[1:]:
            if getattr(variant, "data", None) != "variant":
                continue
            name = str(variant.children[0])
            if len(variant.children) > 1:
                fields = [next(str(c) for c in p.children if getattr(c, "type", None) == "IDENT")
                          for p in variant.children[1].children
                          if getattr(p, "data", None) == "param"]
                payload.setdefault(name, []).append((uname, fields))
                unions[(uname, name)] = fields
            else:
                bare.add(name)
    for enum in tree.find_data("enum"):
        bare.update(str(t) for t in enum.children[1:] if getattr(t, "type", None) == "IDENT")
    if not payload:
        return None
    hits = []
    for rule in ("arm", "if_let", "let_stmt"):
        for site in tree.find_data(rule):
            root = next((c for c in site.children if getattr(c, "data", None) == "pattern"), None)
            if root is None:
                continue
            for pat in root.iter_subtrees():
                if pat.data != "pattern":
                    continue
                kids = pat.children
                if len(kids) == 2 and getattr(kids[0], "type", None) == "LDOT":
                    name = str(kids[1])
                    if name in payload and name not in bare:
                        hits.append((pat.meta.line, pat.meta.column, "." + name, payload[name]))
                    continue
                if len(kids) != 1 or getattr(kids[0], "data", None) != "path":
                    continue
                segs = [str(t) for t in kids[0].children]
                if len(segs) == 2 and tuple(segs) in unions:
                    hits.append((pat.meta.line, pat.meta.column, ".".join(segs),
                                 [(segs[0], unions[tuple(segs)])]))
    if not hits:
        return None
    line, col, written, owners = min(hits, key=lambda h: (h[0], h[1]))
    name = written.rsplit(".", 1)[-1]
    carriers = " and ".join(f"{u}.{name} ({', '.join(f)})" for u, f in owners)
    head = (f"{line}:{col}: D-PATTERN-MISSING-PAYLOAD: pattern {written} matches no value: "
            f"{carriers} {'carries' if len(owners) == 1 else 'carry'} a payload; ")
    if len({len(f) for _, f in owners}) > 1:
        return head + "write one _ per field of the variant meant to ignore it, or bind the fields"
    fix = f"{written}({', '.join('_' for _ in owners[0][1])})"
    return head + f"write {fix} to ignore it (ldh fix writes it), or bind the fields"


def _starts_a_name(ch):
    """Whether `ch` can start a name: an ASCII letter, digit or `_`, as ldh-syntax's lexer
    reads one (`str.isalnum` alone takes `é`, which starts no token there)."""
    return ch == "_" or (ch.isascii() and ch.isalnum())


def check_code(parser, code):
    """Parse one program and run the post-parse checks; return None on success or
    `line:col: message`."""
    # One leading byte-order mark is accepted silently (rulings ▸ Twenty-eighth round 3).
    code = code[1:] if code.startswith(BOM) else code
    tree, err = _parse(parser, code, "start")
    if err is not None:
        return err
    return check_holes(parser, tree) or check_tree(tree)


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
        return check_holes(parser, hole, scene) or check_tree(hole, scene)

    return first_bad_hole(tree, parse_hole, in_scene)


def _parse(parser, code, start):
    """Parse `code` from the rule `start`; return (tree, None), or (None, `line:col: message`)."""
    from lark.exceptions import UnexpectedInput

    parser.options.postlex.resume = None
    try:
        return parser.parse(code, start=start, on_error=lambda e: _keyword_read_as_name(parser, e)), None
    except (ReservedWordError, SpellingError) as e:
        return None, str(e)
    except UnexpectedInput as e:
        return None, _parse_error(parser, e, code)


def _parse_error(parser, e, code):
    """The message for the parse error `e` in `code`."""
    # The contextual lexer reports the token before a token it could not lex there;
    # after the keyword `hud` or `messages`, that means the word was used as a name.
    history = getattr(e, "token_history", None) or []
    # A word after the keyword is a malformed declaration (`hud left 1`), not a name.
    bad = str(getattr(e, "char", "") or getattr(e, "token", "") or "")[:1]
    if history and _is_scene_decl_keyword(history[-1]) and not _starts_a_name(bad):
        k = history[-1]
        return str(ReservedWordError(Tok(k.type, k.value, k.line, k.column)))
    k = _raster_setting_word(e)
    if k is not None and not _starts_a_name(bad):
        return str(ReservedWordError(Tok(k.type, k.value, k.line, k.column)))
    # A reserved word stopped the parse: D-RESERVED-NAME only where a name could stand,
    # as ldh-syntax gives it (`wait press if` is D-SYNTAX: no name follows `press`).
    got = getattr(e, "token", None)
    if got is not None and getattr(got, "type", None) == RESERVED_TOKEN:
        before = _before_failure(e, getattr(parser.options.postlex, "recent", []))
        if got.value in STATEMENT_ONLY and before and before[-1].value == "=>":
            return _statement_in_arm(got)
        history = _before_failure(e, getattr(parser.options.postlex, "history", []))
        if got.value in STATEMENT_ONLY and _in_arms_if_branch(history):
            return _statement_in_arms_if(got)
        if _takes_a_name(e):
            return str(ReservedWordError(Tok(got.type, got.value, got.line, got.column)))
        return _syntax_error(e, code)
    recent = getattr(parser.options.postlex, "recent", [])
    named = (_range_spelling_at(e, code) or _keyword_as_name(e, recent)
             or _bare_variant_after_is(e, recent)
             or _sav_spelling(e, recent, parser.options.postlex.state))
    if named is not None:
        return named
    return _syntax_error(e, code)


BOM = "\ufeff"


def _keyword_read_as_name(parser, e):
    """Lark's on_error hook: if the parse failed at a contextual keyword that no rule takes
    where it stands but a name could, feed it as a name and resume (02 ▸ Lexical rules: a
    contextual keyword is a name wherever it is not a keyword). The contextual lexer reads
    the keyword where the parser state, before its reductions, takes it for another rule:
    after a table cell's number, `at` is in the state's set because `text "x" at (1, 1)`
    shares it. ldh-syntax decides keywords in the parser, so it never meets this. True to
    resume; a keyword the state does take (`anim = 3`) fails at the next token instead,
    which this leaves alone."""
    from lark import Token
    from lark.exceptions import UnexpectedToken

    tok = getattr(e, "token", None)
    if not isinstance(e, UnexpectedToken) or tok is None or tok.type in (
            "IDENT", RESERVED_TOKEN, "$END") or not _IDENT_TEXT.match(str(tok)) \
            or str(tok) in RESERVED or "IDENT" not in e.interactive_parser.accepts():
        return False
    name = Token("IDENT", str(tok), line=tok.line, column=tok.column)
    e.interactive_parser.feed_token(name)
    parser.options.postlex.resume = Tok("IDENT", str(tok), tok.line, tok.column)
    return True


def _range_spelling_at(e, code):
    """D-RANGE-SPELLING, if the parse failed at a dot in a run of three or more: where no
    range may stand, the lexer splits `...` into single dots and the parse fails at the
    second, before the postlexer has seen the run whole (`g(...)`)."""
    line, column = getattr(e, "line", None), getattr(e, "column", None)
    if not isinstance(line, int) or not isinstance(column, int) or line < 1 or column < 1:
        return None
    lines = code.split("\n")
    text = lines[line - 1] if line <= len(lines) else ""
    at = column - 1
    if at >= len(text) or text[at] != ".":
        return None
    start = len(text[:at].rstrip("."))
    run =len(text[start:]) - len(text[start:].lstrip("."))
    if run < 3:
        return None
    return f"{line}:{start + 1}: {RANGE_SPELLING}"


def _before_failure(e, recent):
    """The tokens handed to the parser before the one `e` stopped it at."""
    bad = e.token
    handed = recent and (recent[-1].type, recent[-1].line, recent[-1].column) == (
        bad.type, bad.line, bad.column)
    return recent[:-1] if handed else recent


# The reserved words that start a statement and never an expression; one written where a
# match arm's body stands is D-STATEMENT-IN-ARM (ldh-syntax's keyword::STATEMENT_ONLY).
STATEMENT_ONLY = frozenset(
    """break continue cut emit for goto kill let loop music par play race repeat return
    suspend text var wait while yield""".split()
)


def _statement_in_arm(tok):
    """D-STATEMENT-IN-ARM at `tok`, a statement's first word after an arm's `=>`."""
    return (f"{tok.line}:{tok.column}: D-STATEMENT-IN-ARM: {tok.value} starts a statement; "
            f"a match arm's body is an expression or a block; write the statement in a block: "
            f"{{ {tok.value} … }}")


def _in_arms_if_branch(before):
    """True if `before`, the tokens handed to the parser before a failure, ends with the `{`
    of a branch of an if expression that is a match arm's whole body: walking back over the
    branch's condition (and, for an else branch or an else-if, the branches before it)
    reaches an `if` right after `=>`. ldh-syntax's conditional.rs ▸ if_expr is told the
    same by the arm."""
    if not before or before[-1].value != "{" or before[-1].type in LITERAL_TYPES:
        return False
    depth = 0
    for i in range(len(before) - 2, -1, -1):
        tok = before[i]
        if tok.type in LITERAL_TYPES:
            continue
        if tok.value in (")", "]", "}"):
            depth += 1
        elif tok.value in ("(", "[", "{"):
            if depth == 0:
                return False
            depth -= 1
        elif depth == 0 and (tok.type == "TERM" or tok.value == "=>"):
            return False
        elif depth == 0 and tok.value == "if":
            prev = before[i - 1] if i > 0 else None
            if prev is not None and prev.value == "=>":
                return True
            if prev is None or prev.value != "else":
                return False
    return False


def _statement_in_arms_if(tok):
    """D-STATEMENT-IN-ARM at `tok`, a statement's first word as a branch's value of an if
    expression that is a match arm's body (open question 114, the builder's choice)."""
    return (f"{tok.line}:{tok.column}: D-STATEMENT-IN-ARM: {tok.value} starts a statement; "
            f"an if standing as a match arm's body is an expression, and its branches are "
            f"values; make the arm a block: => {{ if … {{ {tok.value} … }} }}")


def _bare_variant_after_is(e, recent):
    """D-BARE-MEMBER, if the parse failed right after `is` and a name that no `.` follows:
    `x is Fire`, whose fix writes `.Fire` (rulings ▸ Twenty-eighth round 1). Before a
    spaced dot or a call (`is Action . Fire`, `is Fire(1)`) the dot would not parse either,
    so that is plain D-SYNTAX."""
    from lark.exceptions import UnexpectedToken

    if not isinstance(e, UnexpectedToken):
        return None
    before = _before_failure(e, recent)
    if len(before) < 2 or before[-1].type != "IDENT" or before[-2].value != "is" \
            or before[-2].type in ("IDENT", RESERVED_TOKEN) \
            or e.token.type in ("DOT", "LDOT", "LPAR"):
        return None
    name = before[-1]
    return (f"{name.line}:{name.column}: D-BARE-MEMBER: {name.value} after is names a variant, "
            f"written .{name.value}; a bare name is never a member or variant")


def _sav_spelling(e, recent, state):
    """D-SAV-SPELLING, if the parse failed at a string right after `sram` at the start of a
    statement in a test block's body: the save-loading statement's spelling before rulings ▸
    Twenty-ninth round 6. `sram` is not a test word, so the parse read it as a name."""
    from lark.exceptions import UnexpectedToken

    if not isinstance(e, UnexpectedToken) or e.token.type != "STRING":
        return None
    before = _before_failure(e, recent)
    if len(before) < 2 or before[-1].type != "IDENT" or before[-1].value != "sram" \
            or not (before[-2].type == "TERM" or before[-2].value == "{") \
            or state.test_depth is None or state.depth != state.test_depth:
        return None
    word = before[-1]
    return f"{word.line}:{word.column}: D-SAV-SPELLING: sram is spelled sav in a test"


def _keyword_as_name(e, recent):
    """D-KEYWORD-AS-NAME, if the parse failed at the token right after a contextual keyword
    that begins a statement, an await or a button wait, and that token is not a word or a
    number (which would mean the statement itself went wrong): `anim = 3`, `await fade(x)`."""
    from lark.exceptions import UnexpectedToken

    if not isinstance(e, UnexpectedToken):
        return None  # a token that does not lex is D-SYNTAX wherever it stands
    bad = e.token
    before = _before_failure(e, recent)
    if not before:
        return None
    word = before[-1]
    if word.type == "IDENT" or word.type in LITERAL_TYPES:
        return None
    prev = before[-2] if len(before) > 1 else None
    context = STATEMENT_START if prev is None or prev.type == "TERM" or prev.value == "{" else prev.value
    construct = KEYWORD_STARTS.get(context, {}).get(word.value)
    first = str(bad)[:1]
    if construct is None or first.isalnum() or first == "_":
        return None
    if word.value == "anim" and str(bad) == "=":
        remedy = ANIM_ASSIGNED
    elif first == "(":
        remedy = f"rename the {'task' if context == 'await' else 'proc'}"
    else:
        remedy = f"rename the {'field' if first == ':' else 'variable'}"
    return f"{word.line}:{word.column}: D-KEYWORD-AS-NAME: {word.value} starts {construct} here; {remedy}"


# `anim` is also every actor's own field (01 ▸ Actor body), which the anim statement sets.
ANIM_ASSIGNED = "to set the actor's animation write anim NAME, without =; a variable of your own needs another name"


def _expected(e):
    """The terminal names the parser would have taken where `e` stopped it."""
    ip = getattr(e, "interactive_parser", None)
    return ip.choices().keys() if ip is not None else (getattr(e, "expected", None) or [])


def _takes_a_name(e):
    """True if the parser, where `e` stopped it, could have shifted a name. The state's
    own table is not enough: LALR reduces on lookaheads that the state it reduces to then
    refuses (after `let x = 1`, IDENT is in the table but no name can follow), so this
    feeds a name to a copy of the parser, as Lark's InteractiveParser.accepts does."""
    ip = getattr(e, "interactive_parser", None)
    return ip is not None and "IDENT" in ip.accepts()


def _syntax_error(e, code):
    """D-SYNTAX for a plain parse error: `unexpected X; expected Y` (08 ▸ catalog). At the
    end of the input it is positioned just past the last character, as ldh-syntax does;
    Lark gives the end the position of the last token it read, or 1:1."""
    tok = getattr(e, "token", None)
    line, column = e.line, e.column
    if tok is None:
        got = f"`{escape_text(getattr(e, 'char', ''))}`"
    elif tok.type == "$END":
        got = "end of input"
        lines = code.split("\n")
        line, column = len(lines), len(lines[-1]) + 1
    elif tok.type == "TERM":
        got = "end of line"
    else:
        got = f"`{escape_text(str(tok))}`"
    exp = sorted(n for n in _expected(e) if n.isupper() or n.startswith("$"))
    exp = f"; expected {exp[0]}" if len(exp) == 1 else f"; expected one of {', '.join(exp[:8])}" if exp else ""
    return f"{line}:{column}: D-SYNTAX: unexpected {got}{exp}"


def collect_conflicts(grammar_text=None):
    """Capture Lark's shift/reduce resolutions while a debug parser is built.

    Lark must be imported *before* the logger's level is raised: `import lark`
    sets the 'lark' logger to CRITICAL, which once silenced this function on its
    first call in a fresh process (the CLI printed 0 while strict mode found 79).
    """
    import lark  # noqa: F401  (import-time side effect on the logger, see above)

    records = []

    class H(logging.Handler):
        def emit(self, record):
            msg = record.getMessage()
            if "conflict" in msg.lower():
                records.append(msg)

    logger = logging.getLogger("lark")
    h = H()
    logger.addHandler(h)
    old = logger.level
    logger.setLevel(logging.DEBUG)
    try:
        build_parser(grammar_text, debug=True)
    finally:
        logger.setLevel(old)
        logger.removeHandler(h)
    return records


def load_blocks(paths, warnings=None):
    blocks = []
    for path in paths:
        with open(path, encoding="utf-8") as f:
            text = f.read()
        if path.endswith(".ldh"):
            blocks.append(Block(path, 1, text))
        else:
            blocks.extend(extract_blocks(text, path, warnings))
    return blocks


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
