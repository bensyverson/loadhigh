"""Naming a failed parse for ldh_grammar_check: a reserved word or contextual keyword
written as a name, a spelling from another language, a statement in a match arm, or plain
D-SYNTAX, from what the parser knew where it stopped (rulings ▸ Twenty-third round 2 and 4).
"""

from ldh_grammar_errors import ReservedWordError, escape_text
from ldh_grammar_newline import is_scene_decl_keyword
from ldh_grammar_words import (
    ANIM_ASSIGNED, IDENT_TEXT, KEYWORD_STARTS, LITERAL_TYPES, RANGE_SPELLING, RESERVED, RESERVED_TOKEN,
    STATEMENT_ONLY, STATEMENT_START, Tok,
)


def raster_setting_word(e):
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


def starts_a_name(ch):
    """Whether `ch` can start a name: an ASCII letter, digit or `_`, as ldh-syntax's lexer
    reads one (`str.isalnum` alone takes `é`, which starts no token there)."""
    return ch == "_" or (ch.isascii() and ch.isalnum())


def parse_error(parser, e, code):
    """The message for the parse error `e` in `code`."""
    # The contextual lexer reports the token before a token it could not lex there;
    # after the keyword `hud` or `messages`, that means the word was used as a name.
    history = getattr(e, "token_history", None) or []
    # A word after the keyword is a malformed declaration (`hud left 1`), not a name.
    bad = str(getattr(e, "char", "") or getattr(e, "token", "") or "")[:1]
    if history and is_scene_decl_keyword(history[-1]) and not starts_a_name(bad):
        k = history[-1]
        return str(ReservedWordError(Tok(k.type, k.value, k.line, k.column)))
    k = raster_setting_word(e)
    if k is not None and not starts_a_name(bad):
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


def keyword_read_as_name(parser, e):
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
            "IDENT", RESERVED_TOKEN, "$END") or not IDENT_TEXT.match(str(tok)) \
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
