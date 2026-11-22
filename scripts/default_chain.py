"""Writes a game whose record defaults nest n deep, to time `ldh check`.

Review rv252 F4: record R<i> defaults a field to a call of the callee
and another to an R<i-1>(), and var g<i> starts at R<i>'s defaults, so
the vars' starts reach 1, 2, ..., n defaults' calls. With a task or proc
callee the start walks (crates/ldh-check/src/decl_calls.rs and
decl_calls/start_tasks.rs) were quadratic in n; with a fn the control.
Leaf McuF5a: with `late` each `a` reads `var later`, declared last, so
every var's start reads it early (D-VAR-NOT-STARTED once per var, n
reports); with `early` each reads `var early`, declared first (clean).

    python3 -I scripts/default_chain.py N OUT_DIR [task|fn|proc|one|late|early]

writes OUT_DIR/g.ldh; `one` calls the task in R0 alone and the fn
elsewhere. Time it with `date +%s` around `ldh check OUT_DIR/g.ldh`.
"""

import os
import sys

MODES = ("task", "fn", "proc", "one", "late", "early")


def source(n: int, mode: str) -> str:
    """The game's text for chain depth `n` and callee `mode`."""
    reads = {"late": "later", "early": "early"}
    callee = {"task": "t()", "fn": "f()", "proc": "p()", "one": "f()"}.get(mode)
    callee = callee or reads[mode]
    first = "t()" if mode == "one" else callee
    lines = ["game P { target: dmg, edition: 1 }"]
    if mode == "early":
        lines.append("var early: u8 = 3")
    lines += ["task t() -> u8 {", "  return 3", "}"]
    lines += ["fn f() -> u8 {", "  return 3", "}"]
    lines += ["proc p() -> u8 {", "  return 3", "}"]
    for i in range(n):
        if i == 0:
            lines += [f"record R{i} {{", f"  a: u8 = {first}", "}"]
        else:
            lines += [f"record R{i} {{", f"  a: u8 = {callee},", f"  p: R{i - 1} = R{i - 1}()", "}"]
    for i in range(n):
        lines.append(f"var g{i}: R{i}")
    if mode == "late":
        lines.append("var later: u8 = 3")
    lines += ["scene S {", "  wait 1", "}", "start S", ""]
    return "\n".join(lines)


def main(argv: list[str]) -> int:
    if len(argv) not in (3, 4) or (len(argv) == 4 and argv[3] not in MODES):
        print(__doc__, file=sys.stderr)
        return 2
    n, out = int(argv[1]), argv[2]
    mode = argv[3] if len(argv) == 4 else "task"
    os.makedirs(out, exist_ok=True)
    with open(os.path.join(out, "g.ldh"), "w") as f:
        f.write(source(n, mode))
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
