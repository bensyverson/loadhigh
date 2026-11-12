"""Tests for mixed_arith_survey.py's parsing and 04 §6 classification.

    python3 -I -m unittest discover -s scripts -k MixedArith
"""

import unittest

import mixed_arith_survey as m


def site(kind, op, operands, context="-", result="?"):
    row = "\t".join(["site", "a.ldh", "3", kind, op, ",".join(operands), result, context, "x"])
    sites, _, _ = m.parse_rows(row)
    return m.classify(sites[0])


class MixedArithParsing(unittest.TestCase):
    def test_rows_are_split_into_sites_files_and_skips(self):
        text = "\n".join([
            "file\ta.ldh\t2",
            "skip\tb.ldh\tsyntax: expected }",
            "site\ta.ldh\t7\tbin\t-\tu8,lit(1)\ti16\tcast:u8\tn - 1",
            "noise",
        ])
        sites, files, skipped = m.parse_rows(text)
        self.assertEqual(files, {"a.ldh": 2})
        self.assertEqual(skipped, {"b.ldh": "syntax: expected }"})
        self.assertEqual(len(sites), 1)
        s = sites[0]
        self.assertEqual((s.line, s.kind, s.op, s.result, s.context), (7, "bin", "-", "i16", "cast:u8"))
        self.assertEqual([o.ty for o in s.operands], ["u8", "lit"])
        self.assertEqual(s.operands[1].value, 1)

    def test_operands_mark_literals_and_constants(self):
        self.assertEqual(m.parse_operand("lit(fx)").ty, "litfx")
        self.assertEqual(m.parse_operand("lit(-4)").value, -4)
        self.assertIsNone(m.parse_operand("lit(2*3)").value)
        c = m.parse_operand("const(u8)")
        self.assertEqual((c.ty, c.const, c.literal), ("u8", True, False))
        self.assertTrue(m.parse_operand("const(lit)").literal)


class MixedArithRows(unittest.TestCase):
    def test_same_type_add_is_the_same_row(self):
        s = site("bin", "+", ["u8", "u8"])
        self.assertEqual((s.row, s.widen, s.lit), ("same", "", False))
        self.assertFalse(m.affected(s))

    def test_unsigned_difference_widens_even_with_a_literal(self):
        typed = site("bin", "-", ["u8", "u8"], "arg:max>cast:u8")
        self.assertEqual((typed.row, typed.widen), ("same", "sub"))
        self.assertEqual(typed.stored, "max>cast:u8")
        lit = site("bin", "-", ["u8", "lit(1)"], "IndexExpr")
        self.assertEqual((lit.row, lit.widen, lit.lit, lit.stored), ("same", "sub", True, "index"))
        self.assertTrue(m.affected(lit))

    def test_signed_difference_does_not_widen(self):
        self.assertEqual(site("bin", "-", ["i8", "i8"]).widen, "")

    def test_products_widen_below_32_bits_only(self):
        self.assertEqual(site("bin", "*", ["u8", "lit(3)"]).widen, "mul")
        self.assertEqual(site("bin", "*", ["i16", "i16"]).widen, "mul")
        self.assertEqual(site("bin", "*", ["u32", "lit(3)"]).widen, "")

    def test_two_literals_and_fixed_point_never_widen(self):
        self.assertEqual(site("bin", "-", ["lit(3)", "lit(1)"]).row, "literals")
        self.assertEqual(site("bin", "-", ["lit(3)", "lit(1)"]).widen, "")
        self.assertEqual(site("bin", "*", ["px", "u8"]).widen, "")

    def test_integer_pairs_by_signedness_and_width(self):
        self.assertEqual(site("bin", "+", ["u16", "u8"]).row, "width")
        self.assertEqual(site("bin", "+", ["i16", "u8"]).row, "signedness")
        self.assertEqual(site("cmp", "<", ["u8", "i8"]).row, "signedness")

    def test_comparisons_never_widen(self):
        self.assertEqual(site("cmp", "<", ["u8", "u8"]).widen, "")

    def test_fixed_point_rows(self):
        self.assertEqual(site("compound", "+=", ["px", "i8"]).row, "int-fixed")
        self.assertEqual(site("compound", "+=", ["px", "fx"]).row, "fx-px")
        self.assertEqual(site("bin", "+", ["px", "lit(4)"]).row, "literal-fixed")
        s = site("bin", "*", ["i8", "lit(fx)"])
        self.assertEqual((s.row, s.lit), ("int-fixed-literal", True))

    def test_vectors_are_classified_by_component(self):
        s = site("compound", "+=", ["v2", "vel2"])
        self.assertEqual((s.row, s.vector), ("fx-px", True))
        self.assertEqual(site("bin", "+", ["v2", "v2"]).row, "same")
        # A `Dir` is a unit `v2` (question 402 (a)), so it meets a `v2` as one.
        self.assertEqual(site("bin", "+", ["v2", "Dir"]).row, "same")
        self.assertEqual(site("bin", "*", ["vel2", "fx"]).row, "same")

    def test_unknown_and_non_numeric(self):
        self.assertEqual(site("cmp", "==", ["?", "lit(0)"]).row, "unknown")
        self.assertEqual(site("cmp", "==", ["Side", "Side"]).row, "non-numeric")

    def test_clamp_takes_its_furthest_apart_pair(self):
        s = site("call", "clamp", ["i8", "u8", "lit(5)"])
        self.assertEqual((s.row, s.lit), ("signedness", False))
        self.assertTrue(m.affected(s))
        s = site("call", "clamp", ["px", "lit(8)", "lit(120)"])
        self.assertEqual((s.row, s.lit), ("literal-fixed", True))

    def test_where_a_result_goes(self):
        self.assertEqual(site("bin", "-", ["u8", "u8"], "cast:u8").stored, "cast:u8")
        self.assertEqual(site("bin", "-", ["u8", "u8"], "let:-").stored, "untyped let")
        self.assertEqual(site("bin", "-", ["u8", "u8"], "assign:i16").stored, "store:i16")
        self.assertEqual(site("bin", "-", ["u8", "u8"], "operand:<").stored, "compared")
        self.assertEqual(site("bin", "-", ["u8", "u8"], "operand:%").stored, "operand")
        self.assertEqual(site("bin", "-", ["u8", "u8"], "return").stored, "return")
        self.assertEqual(site("compound", "+=", ["px", "fx"]).stored, "the place")


class MixedArithVectors(unittest.TestCase):
    def test_s2_vectors_are_counted_by_what_the_hard_line_does(self):
        lines = [
            '{"kind": "arith", "op": "+", "ta": "u8", "tb": "u8", "tc": "u8"}',
            '{"kind": "arith", "op": "-", "ta": "u8", "tb": "u8", "tc": "i16"}',
            '{"kind": "arith", "op": "+", "ta": "u8", "tb": "i8", "tc": "i16"}',
            '{"kind": "arith", "op": "+", "ta": "px", "tb": "fx", "tc": "px"}',
            '{"kind": "sin"}',
            '{"kind": "mixed-width", "ta": "u16", "tb": "fx"}',
        ]
        c = m.vector_counts(lines)
        self.assertEqual(c["arith"], 4)
        self.assertEqual(c["same"], 1)
        self.assertEqual(c["widened"], 1)
        self.assertEqual(c["mixed"], 2)
        self.assertEqual(c["mixed fx-px"], 1)
        self.assertEqual(c["mixed-width"], 1)


class MixedArithBlocks(unittest.TestCase):
    def test_plain_and_fixed_blocks_are_kept_and_failing_ones_left_out(self):
        text = "\n".join([
            "# t", "```ldh", "let a: u8 = 1", "```",
            "```ldh failing 1:1", "bad", "```",
            "  ```ldh fixed", "  let b: u8 = 2", "  ```",
        ])
        self.assertEqual(m.md_blocks(text), [(3, "let a: u8 = 1\n"), (9, "let b: u8 = 2\n")])


if __name__ == "__main__":
    unittest.main()
