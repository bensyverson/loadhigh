"""Template holes for ldh_grammar_check (rulings ▸ Forty-second round 5, open question 133).

02 ▸ Literals: a string's holes are "a second small grammar applied to the string's
text, not part of the token grammar", so ldh.lark's STRING stays one token and this
module reads its holes after the parse, as crates/ldh-syntax's template.rs does. Escapes
are read first, so `\\{` and `\\u{7B}` are text, and an escaped brace inside a hole opens
and closes nothing (rulings ▸ Forty-third round 7). A hole runs from `{` to the `}`
that matches it; its format starts at the first `:` outside any bracket and holds
letters, digits, `_` and `+`; its expression is parsed from ldh.lark's `expr` rule. A `}` closing no hole and a
`{` that no `}` closes are errors. Only a string standing as an expression is a
template: an asset's file, a test's name, a pattern and a table cell are not.
"""

import re

# Rules whose `literal` child is no expression.
NOT_TEMPLATES = frozenset(("pattern", "cell"))

_FORMAT_BYTE = re.compile(r"[A-Za-z0-9_+]")
_POSITION = re.compile(r"(\d+):(\d+):")


def template_pieces(body):
    """The holes and stray braces of a string's `body` (between its quotes), as tuples
    of offsets into it: ("hole", open, colon or None, close), ("unclosed", open) and
    ("stray", at). Text is what lies between."""
    out, i, n = [], 0, len(body)
    while i < n:
        c = body[i]
        if c == "\\":
            i = _escape_end(body, i, n)
        elif c == "{":
            close = _matching_close(body, i)
            if close is None:
                out.append(("unclosed", i))
                i = n
            else:
                out.append(("hole", i, _format_colon(body, i + 1, close), close))
                i = close + 1
        elif c == "}":
            out.append(("stray", i))
            i += 1
        else:
            i += 1
    return out


def _escape_end(body, i, end):
    """Past the escape at the backslash at `i`: `\\u{…}` and `\\g{…}` run to their brace,
    the others (`\\{` and `\\}` among them) are two characters."""
    if body[i + 1:i + 2] in ("u", "g") and body[i + 2:i + 3] == "{":
        close = body.find("}", i + 3, end)
        if close >= 0:
            return close + 1
    return min(i + 2, end)


def _matching_close(body, open_at):
    """The `}` that closes the `{` at `open_at`; an escape is skipped whole."""
    depth, k, n = 0, open_at, len(body)
    while k < n:
        c = body[k]
        if c == "\\":
            k = _escape_end(body, k, n)
            continue
        if c == "{":
            depth += 1
        elif c == "}":
            depth -= 1
            if depth == 0:
                return k
        k += 1
    return None


def _format_colon(body, start, end):
    """The first `:` in `start..end` outside any bracket; an escape is skipped whole."""
    depth, k = 0, start
    while k < end:
        c = body[k]
        if c == "\\":
            k = _escape_end(body, k, end)
            continue
        if c in "([{":
            depth += 1
        elif c in ")]}":
            depth = max(depth - 1, 0)
        elif c == ":" and depth == 0:
            return k
        k += 1
    return None


def template_strings(tree, in_scene=False):
    """The STRING tokens of the literals in `tree` that stand as expressions, in order,
    each with whether it lies in a scene's body (where bare `map` names something), as
    `in_scene` says `tree` itself does."""
    from lark import Tree

    out, stack = [], [(tree, None, in_scene)]
    while stack:
        node, parent, scene = stack.pop()
        scene = scene or node.data == "scene"
        if node.data == "literal" and parent not in NOT_TEMPLATES:
            out.extend((t, scene) for t in node.children if getattr(t, "type", None) == "STRING")
        stack.extend((c, node.data, scene) for c in reversed(node.children) if isinstance(c, Tree))
    return sorted(out, key=lambda ts: (ts[0].line, ts[0].column))


def check_holes(tree, parse_expr, in_scene=False):
    """The first malformed hole in `tree`, as `line:col: message`, or None. `parse_expr`
    takes a hole's text and whether the hole lies in a scene's body; it parses the text
    from `expr`, checks the hole's tree as the file's is checked after the parse, and
    returns None or `line:col: message`."""
    for tok, scene in template_strings(tree, in_scene):
        err = _check_string(tok, lambda text, scene=scene: parse_expr(text, scene))
        if err is not None:
            return err
    return None


def _check_string(tok, parse_expr):
    body = str(tok)[1:-1]

    def at(k):
        """The file position of the body's character k: the quote is at tok.column."""
        return f"{tok.line}:{tok.column + 1 + k}"

    for piece in template_pieces(body):
        kind, k = piece[0], piece[1]
        if kind == "stray":
            return f"{at(k)}: D-SYNTAX: unexpected `}}`; expected text, or `\\}}` for a literal brace"
        if kind == "unclosed":
            return (f"{at(k)}: D-SYNTAX: unexpected `{{`; expected a `}}` closing the hole, "
                    f"or `\\{{` for a literal brace")
        _, open_at, colon, close = piece
        end = close if colon is None else colon
        err = parse_expr(body[open_at + 1:end])
        if err is not None:
            m = _POSITION.match(err)
            if m is None:
                return f"{at(open_at)}: {err}"
            return f"{at(open_at + int(m[2]))}:{err[m.end():]}"
        if colon is not None:
            fmt = body[colon + 1:close]
            if not fmt:
                return f"{at(close)}: D-SYNTAX: unexpected `}}`; expected a format after `:`: `3`, `03`, `+` or `fx`"
            bad = next((j for j, c in enumerate(fmt) if not _FORMAT_BYTE.match(c)), None)
            if bad is not None:
                return (f"{at(colon + 1 + bad)}: D-SYNTAX: unexpected `{fmt[bad]}`; "
                        f"expected a format of letters, digits and `+`")
    return None
