"""The newline rule (02-grammar.md ▸ Lexical rules) and the other token-stream rules of
ldh_grammar_check, applied as a Lark postlexer: `terminate` turns _NL and SEMI into TERM,
retags a dot that touches no operand, and raises the diagnostics that need no parse state.
"""

from ldh_grammar_errors import ReservedWordError, SpellingError
from ldh_grammar_words import (
    BUTTON_SETS, CALLABLE_WORDS, CONTINUES_AFTER, IDENT_TEXT, JOINS_PREVIOUS_LINE, LITERAL_TYPES,
    PART_WORD, RANGE_SPELLING, RESERVED, RESERVED_TOKEN, RING_TOKEN, SCENE_DECL_WORDS, START_TOKEN, Tok,
)


def _record_spelling(tok, tokens):
    """D-RECORD-SPELLING for `struct` at an item's start when a name follows on its line;
    else None. Peeking is safe: an item never starts with a name, so either way the parse
    ends at `struct`, and the peeked token is never needed."""
    try:
        nxt = next(tokens, None)
    except Exception:  # the lexer may refuse the next token in the parser's stale state
        nxt = None
    if nxt is not None and nxt.line == tok.line and IDENT_TEXT.match(nxt.value) \
            and nxt.value not in RESERVED:
        return SpellingError(tok, f"D-RECORD-SPELLING: struct is not a declaration in LoadHigh; "
                                  f"write record {nxt.value}")
    return None


def _leading_dots(value):
    return len(value) - len(value.lstrip("."))


def _adjacent(prev, tok):
    return (prev is not None and prev.line == tok.line
            and prev.column + len(prev.value) == tok.column)


def is_scene_decl_keyword(tok):
    """True for `hud` or `messages` lexed as the keyword, not as a name."""
    return (tok is not None and tok.type != "IDENT" and tok.type not in LITERAL_TYPES
            and tok.value in SCENE_DECL_WORDS)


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
            tok = Tok("LDOT", tok.value, tok.line, tok.column, tok.end, tok.start)
        if tok.type in ("_NL", "SEMI"):
            if opens_member and is_scene_decl_keyword(prev):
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
    if opens_member and is_scene_decl_keyword(prev):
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
    if nxt is not None and IDENT_TEXT.match(nxt.value) and nxt.value not in RESERVED:
        return ReservedWordError(tok, declares=nxt.value)
    return None
