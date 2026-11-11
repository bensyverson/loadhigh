"""Review of 92fa7e3 (rev92): targeted Rust/Python agreement probes.

Run (from the repo root):
  uv run --no-cache --with lark==1.3.1 --with interegular==0.3.3 python -B -I \
      scripts/test_rev92_probes.py [OUT.jsonl]

With OUT.jsonl it writes each case with Python's verdict, for
`LDH_DRIFT_CASES=OUT.jsonl cargo test -p ldh-syntax --test it -- --ignored drift::`.
"""

import json
import os
import sys
import unittest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import ldh_grammar_check as gc  # noqa: E402

UNION = "union Action { Fight(target: u8), Fire, Heal(target: u8), Run }\nenum Mood { calm, angry }\n"


def fn_body(stmt):
    return UNION + "fn f(a: Action, x: u8, y: u8) -> bool {\n  " + stmt + "\n  return true\n}\n"


def proc_body(stmt):
    return UNION + "proc p(a: Action, x: u8, y: u8) {\n  " + stmt + "\n}\n"


CASES = {
    "is_bare": fn_body("return a is Fire"),
    "is_bare_dotted_name": fn_body("return a is Fire.x"),
    "is_reserved": fn_body("return a is if"),
    "is_bare_and": fn_body("let b = a is Fire && x == y"),
    "is_spaced_qualified": fn_body("return a is Action . Fire"),
    "is_touching_dot": fn_body("return a is.Fire"),
    "is_bare_paren": fn_body("return (a is Fire)"),
    "is_bare_then_dot_spaced": fn_body("return a is Fire .x"),
    "is_bare_newline": fn_body("return a is\nFire"),
    "is_contextual_kw": fn_body("return a is anim"),
    "is_bare_cmp": fn_body("return a is Fire == true"),
    "is_bare_call": fn_body("return a is Fire(1)"),
    "is_in_if": proc_body("if a is Fire { }"),
    "is_bare_else": proc_body("if a is Fire { } else { }"),
    "range3_for": proc_body("for i in 0...5 { }"),
    "range3_names": proc_body("for i in x...y { }"),
    "range4": proc_body("for i in 0....5 { }"),
    "range3_field": proc_body("for i in a.b...y { }"),
    "range3_tuple": proc_body("for i in x.0...1 { }"),
    "range3_call_arg": proc_body("g(...)"),
    "range3_list": proc_body("let l = [1...3]"),
    "range3_trailing": proc_body("let l = 0..."),
    "range3_string": proc_body('let s = "a...b"'),
    "range3_comment": proc_body("let s = 1 // and so on..."),
    "range_space_member": proc_body("for i in 0.. .x { }"),
    "range_incl_fixed": proc_body("let r = 0..=.5"),
    "range5": proc_body("for i in 0.....5 { }"),
    "range3_spaced": proc_body("for i in 0 ... 5 { }"),
    "struct_item": "struct Stats { hp: u8 }\n",
    "struct_item_semicolon": "let a: u8 = 1; struct Stats { hp: u8 }\n",
    "struct_newline": "struct\nStats { hp: u8 }\n",
    "struct_var": "var struct: u8 = 0\n",
    "struct_field": "record R { struct: u8 }\n",
    "struct_local": proc_body("let struct = 1"),
    "struct_assign": "var struct: u8 = 0\nproc p() {\n  struct = 2\n}\n",
    "struct_reserved_name": "struct record { hp: u8 }\n",
    "struct_contextual_name": "struct anim { hp: u8 }\n",
    "struct_in_proc": proc_body("struct Foo { hp: u8 }"),
    "struct_paren": "struct Foo(hp: u8)\n",
    "struct_after_brace": "record A { x: u8 } struct B { y: u8 }\n",
    "struct_generic_line": "struct Foo\n",
    "bom_ok": "﻿" + UNION,
    "bom_twice": "﻿﻿" + UNION,
    "bom_middle": UNION + "﻿",
    "bom_in_line": "enum ﻿Mood2 { a }\n",
    "return_dot": UNION + "fn f() -> Dir {\n  return.up\n}\n",
    "let_dot": proc_body("let.x = 1"),
    "true_dot": proc_body("let b = true.x"),
    "none_dot": proc_body("let b = none.x"),
    "self_dot": proc_body("let b = self.x"),
    "dialog_show": "script s {\n  await dialog.show()\n}\n",
    "if_dot": proc_body("if.up == x { }"),
    "match_dot": proc_body("match.up { _ => { } }"),
    "in_dot": proc_body("for i in.x { }"),
    "else_dot": proc_body("let v = if x == y { .up } else.down"),
    "as_dot": proc_body("let v = x as.u8"),
    "char_dot": proc_body("let v = 'a'.x"),
    "hex_dot": proc_body("let v = 0x10.x"),
    "size_dot": proc_body("let v = 8x8.x"),
    "pattern_field_dot": UNION + "fn f(a: Action) -> u8 {\n  match a {\n    x.y => { return 1 }\n  }\n  return 0\n}\n",
    "pattern_member": UNION + "fn f(a: Action) -> u8 {\n  match a {\n    .Fire => { return 1 }\n    _ => { return 0 }\n  }\n  return 0\n}\n",
    "pattern_after_arrow": UNION + "fn f(a: Action) -> u8 {\n  match a {\n    _ =>.Fire\n  }\n  return 0\n}\n",
    "struct_in_list": "var struct: u8 = 0\nlet A: u8[2] = [\n  struct,\n  struct\n]\n",
    "struct_list_newline": "var struct: u8 = 0\nlet A: u8[2] = [1\n  struct]\n",
    "struct_eof": "struct",
    "struct_after_resume": "record S { hp: u8, atk: u8 }\ntable foes: S (hp, atk) {\n  SLIME: 12 at 2\n}\nstruct Foo { x: u8 }\n",
    "range_after_resume": "record S { hp: u8, atk: u8 }\ntable foes: S (hp, atk) {\n  SLIME: 12 at 2\n}\nproc p() {\n  for i in 0...3 { }\n}\n",
    "is_after_resume": "record S { hp: u8, atk: u8 }\ntable foes: S (hp, atk) {\n  SLIME: 12 at 2\n}\n" + UNION + "fn f(a: Action) -> bool {\n  return a is Fire\n}\n",
    "ring_after_resume": "record S { hp: u8, atk: u8 }\ntable foes: S (hp, atk) {\n  SLIME: 12 at 2\n}\nvar r: ring<u8, 4>= ring()\n",
    "bom_struct": "﻿struct Foo { x: u8 }\n",
    "bom_range": "﻿let R = 0...3\n",
    "nbsp":proc_body("let v = 1"),
    "zwsp": proc_body("let v​= 1"),
}


class Rev92(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.parser = gc.build_parser()

    def test_struct_after_a_resumed_keyword_is_still_record_spelling(self):
        """F7: check_code's on_error resume (a keyword read as a name, here `at` in a table
        row) restarts terminate() with fresh state, so its brace depth goes to -1 at the
        table's `}` and `struct` at the next item start is no longer at depth 0: Python
        says D-SYNTAX where ldh-syntax says D-RECORD-SPELLING."""
        code = CASES["struct_after_resume"]
        err = gc.check_code(self.parser, code)
        self.assertIsNotNone(err)
        self.assertIn("D-RECORD-SPELLING", err)

    def test_struct_without_a_resume_is_record_spelling(self):
        """Guard: the same item with the table row spelled without `at`."""
        code = CASES["struct_after_resume"].replace("12 at 2", "12 2")
        self.assertIn("D-RECORD-SPELLING", gc.check_code(self.parser, code))


def write(path):
    parser = gc.build_parser()
    with open(path, "w") as f:
        for name, code in CASES.items():
            msg = gc.check_code(parser, code)
            ok = msg is None or "D-PATTERN-MISSING-PAYLOAD" in msg
            f.write(json.dumps({"name": name, "source": code, "accepts": ok, "python": msg}) + "\n")
            print(f"{name}: {msg}")


if __name__ == "__main__":
    if len(sys.argv) > 1:
        write(sys.argv[1])
    else:
        unittest.main()
