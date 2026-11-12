"""The post-parse check of `??`'s operands (rulings ▸ Fifty-first round 16; the
optional-chaining design ▸ P1 (b)): an operand that is an unparenthesized arithmetic,
shift or bitwise expression reads two ways, `p?.hp ?? 0 + 1` as `p?.hp ?? (0 + 1)` or
`(p?.hp ?? 0) + 1`, and is D-SYNTAX showing both. ldh-syntax refuses the same operands
while it parses (crates/ldh-syntax/src/parser/coalesce.rs), at the same place: the
first operator of a right operand, or the `??` after a left one.
"""

import re

from ldh_grammar_errors import escape_text

# The rules ldh.lark builds for `& ^ |`, `<< >>`, `+ - +| -| +% -%` and `* / % *%`.
ARITHMETIC = frozenset(("bit_expr", "shift_expr", "add_expr", "mul_expr"))
_OP = re.compile(r"[ \t]*(\+\||-\||[-+*]%|<<|>>|[-+*/%&^|])")


def _data(n):
    return getattr(n, "data", None)


def _start(n):
    return n.meta.start_pos if hasattr(n, "meta") else n.start_pos


def _lead(code, n):
    """Where operand `n` starts in `code`, its leading `-` or `~` included: ldh.lark's
    `unary` drops the operator's token, so the node's own start is past it (review rv31
    F10). Before an operand of `??` such a sign can only be the operand's own."""
    at = i = _start(n)
    while i > 0 and code[i - 1] in " \t-~":
        i -= 1
        if code[i] in "-~":
            at = i
    return at


def _end(n):
    return n.meta.end_pos if hasattr(n, "meta") else n.end_pos


def _op(code, node):
    """The operator of the binary `node`: (start offset, text)."""
    a, b = _end(node.children[0]), _start(node.children[-1])
    m = _OP.match(code, a, b)
    return m.start(1), m.group(1)


def _message(code, at, found, expected):
    line = code.count("\n", 0, at) + 1
    col = at - (code.rfind("\n", 0, at) + 1) + 1
    return f"{line}:{col}: D-SYNTAX: unexpected `{found}`; expected {expected}"


def _readings(first, second, one, two):
    return (f"parentheses, since {first} and {second} read two ways: "
            f"{escape_text(one)} or {escape_text(two)}")


def coalesce_mix(tree, code):
    """The first `??` operand in `tree` that mixes with arithmetic, as `line:col:
    message`, or None. `code` is the text `tree` was parsed from."""
    if code is None:
        return None
    hits = []
    for n in tree.find_data("coal_expr"):
        left, right = n.children[0], n.children[-1]
        lt = code[_lead(code, left):_end(left)].strip()
        rt = code[_lead(code, right):_end(right)].strip()
        if _data(left) in ARITHMETIC:
            last = left
            while _data(last.children[-1]) in ARITHMETIC:
                last = last.children[-1]
            at, op = _op(code, last)
            x = code[_lead(code, left):at].strip()
            y = code[at + len(op):_end(left)].strip()
            q = code.index("??", _end(left))
            hits.append((q, _message(code, q, "??", _readings(
                op, "??", f"({lt}) ?? {rt}", f"{x} {op} ({y} ?? {rt})"))))
        if _data(right) in ARITHMETIC:
            first = right
            while _data(first.children[0]) in ARITHMETIC:
                first = first.children[0]
            at, op = _op(code, first)
            head = code[_lead(code, right):at].strip()
            rest = code[at + len(op):_end(right)].strip()
            hits.append((at, _message(code, at, op, _readings(
                "??", op, f"{lt} ?? ({rt})", f"({lt} ?? {head}) {op} {rest}"))))
    return min(hits)[1] if hits else None
