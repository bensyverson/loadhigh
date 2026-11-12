"""The post-parse check of `& ^ |` mixes (rulings ▸ Fifty-second round 6; question
390 (a)): the three share one precedence level and associate left, so `a & b | c` is
`(a & b) | c`, which is not what C, Python or Rust read; an unparenthesized mix of two
different operators among them is D-SYNTAX showing both readings, as a `??` operand is
(ldh_grammar_coalesce). ldh-syntax refuses the same mixes while it parses
(crates/ldh-syntax/src/parser/bitmix.rs), at the same place: the first operator that
differs from the ones before it.
"""

from ldh_grammar_coalesce import _end, _lead, _message, _op, _readings


def _bit(n):
    return getattr(n, "data", None) == "bit_expr"


def bit_mix(tree, code):
    """The first unparenthesized mix of `&`, `^` and `|` in `tree`, as `line:col:
    message`, or None. `code` is the text `tree` was parsed from."""
    if code is None:
        return None
    hits = []
    for n in tree.find_data("bit_expr"):
        left, right = n.children[0], n.children[-1]
        if not _bit(left):
            continue
        at, op = _op(code, n)
        before, prev = _op(code, left)
        if op == prev:
            continue
        lt = code[_lead(code, left):_end(left)].strip()
        rt = code[_lead(code, right):_end(right)].strip()
        x = code[_lead(code, left):before].strip()
        y = code[before + len(prev):_end(left)].strip()
        hits.append((at, _message(code, at, op, _readings(
            prev, op, f"({lt}) {op} {rt}", f"{x} {prev} ({y} {op} {rt})"))))
    return min(hits)[1] if hits else None
