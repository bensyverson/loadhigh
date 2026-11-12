"""The word lists, token names and small data types of ldh_grammar_check: what the
newline rule, the parse-failure naming and the post-parse checks all read.
"""

import glob
import os
import re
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
    for game goto guard hud if in inout is kill let loop map match menu messages music none on palette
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
    """+ - * / % & | ^ << >> && || == != < <= > >= .. ..= +| -| +% -% *% ?? , ( [ { = += -= *=
    /= %= &= |= ^= <<= >>= +|= -|= +%= -%= *%= => -> else with finally""".split()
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
    start: int = None  # the offset of its first character, where known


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


RANGE_SPELLING = "D-RANGE-SPELLING: ... is spelled ..= in LoadHigh"


IDENT_TEXT = re.compile(r"[A-Za-z_][A-Za-z0-9_]*\Z")


# A scene setting parses in any owner body, so that an actor that declares one gets a
# named diagnostic rather than a bare parse error (rulings ▸ Twelfth round 19: the
# toolchain never silently ignores input it parsed).
SCENE_SETTINGS = {"map_decl": "map", "hud_decl": "hud", "messages_decl": "messages",
                  "sprites_decl": "sprites", "voices_decl": "voices", "raster_decl": "raster"}


# The objects whose fields are the buttons (02 ▸ Lexical rules), after which `start` names
# the Start button (rulings ▸ Twenty-third round 3).
BUTTON_SETS = frozenset(("held", "pressed", "released"))


BOM = "\ufeff"


# The reserved words that start a statement and never an expression; one written where a
# match arm's body stands is D-STATEMENT-IN-ARM (ldh-syntax's keyword::STATEMENT_ONLY).
STATEMENT_ONLY = frozenset(
    """break continue cut emit for goto guard kill let loop music par play race repeat return
    suspend text var wait while yield""".split()
)


# `anim` is also every actor's own field (01 ▸ Actor body), which the anim statement sets.
ANIM_ASSIGNED = "to set the actor's animation write anim NAME, without =; a variable of your own needs another name"
