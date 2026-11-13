import os
import sys
import unittest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import narrowing_survey as s  # noqa: E402


class Candidates(unittest.TestCase):
    def found(self, text):
        return [(subject, op) for _, subject, op, _ in s.candidates(text)]

    def test_a_test_whose_block_reads_through_it(self):
        text = "proc f(b: Ball?) {\n  if b != none {\n    b.vx = 1\n  }\n}\n"
        self.assertEqual(self.found(text), [("b", "!=")])

    def test_an_early_exit_then_a_read(self):
        text = "proc f(b: Ball?) {\n  if b == none { return }\n  b.vx = 1\n}\n"
        self.assertEqual(self.found(text), [("b", "==")])

    def test_none_on_the_left_and_a_chain_on_one_line(self):
        self.assertEqual(self.found("if none != b && b.hp > 0 { }"), [("b", "!=")])

    def test_a_kill(self):
        self.assertEqual(self.found("if c != none { kill c }"), [("c", "!=")])

    def test_alive_on_a_local_counts_and_on_a_single_kind_does_not(self):
        self.assertEqual(self.found("if b.alive { b.vx = 1 }"), [("b", "alive")])
        self.assertEqual(self.found("if Ball.alive { Ball.vx = 1 }"), [])

    def test_a_field_path_and_a_subscript(self):
        self.assertEqual(
            self.found("if self.target != none { self.target.hp -= 1 }"),
            [("self.target", "!=")],
        )
        self.assertEqual(self.found("if bs[0] != none { bs[0].x = 1 }"), [("bs[0]", "!=")])

    def test_a_bool_test_with_no_use_is_not_listed(self):
        self.assertEqual(self.found("let pushing = shoved != none\nplay x\n"), [])

    def test_a_chain_or_alive_read_is_no_use(self):
        self.assertEqual(self.found("if b != none { b?.vx = 1 }"), [])
        self.assertEqual(self.found("if b != none { flag = b.alive }"), [])

    def test_a_use_after_the_block_closes_is_not_listed(self):
        text = "proc f() {\n  if g() {\n    if b != none { play s }\n  }\n  b.vx = 1\n}\n"
        self.assertEqual(self.found(text), [])

    def test_a_one_line_program_in_a_rust_string(self):
        text = '    let src = "proc f(b: Ball?) {\\n  if b != none {\\n    b.vx = 1 }\\n}";\n'
        self.assertEqual(self.found(text), [("b", "!=")])


class LdhBlocks(unittest.TestCase):
    def test_only_ldh_blocks_survive_and_lines_keep_their_numbers(self):
        text = "prose b != none then b.vx\n```ldh\nif b != none { b.vx = 1 }\n```\n```text\nb.x\n```\n"
        kept = s.ldh_blocks(text).splitlines()
        self.assertEqual(kept[0], "")
        self.assertEqual(kept[2], "if b != none { b.vx = 1 }")
        self.assertEqual(kept[5], "")


if __name__ == "__main__":
    unittest.main()
