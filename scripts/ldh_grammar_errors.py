"""The exceptions the newline rule raises, and the escaping of text in a message.
"""

from ldh_grammar_words import JOINS_PREVIOUS_LINE, SCENE_DECL_WORDS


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
