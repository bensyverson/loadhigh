"""Tests for tokcount.py. Run: python3 -I -m unittest discover -s scripts"""

import os
import sys
import tempfile
import unittest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import tokcount  # noqa: E402


class ApproxTokens(unittest.TestCase):
    def test_empty_text_is_zero(self):
        self.assertEqual(tokcount.approx_tokens(""), 0)

    def test_short_word_is_one_token(self):
        self.assertEqual(tokcount.approx_tokens("ball"), 1)

    def test_long_word_splits_every_four_letters(self):
        # "acceleration" is 12 letters -> 3 pieces
        self.assertEqual(tokcount.approx_tokens("acceleration"), 3)

    def test_each_punctuation_mark_counts(self):
        self.assertEqual(tokcount.approx_tokens('{"x":1}'), 7)

    def test_whitespace_is_free(self):
        self.assertEqual(tokcount.approx_tokens("a   b\n\n  c"), 3)

    def test_numbers_split_every_three_digits(self):
        self.assertEqual(tokcount.approx_tokens("1234567"), 3)


class Measure(unittest.TestCase):
    def test_measure_reports_bytes_lines_and_tokens(self):
        with tempfile.NamedTemporaryFile("w", suffix=".txt", delete=False) as f:
            f.write("ball x\nball y\n")
            path = f.name
        try:
            row = tokcount.measure(path, counter=tokcount.approx_tokens)
            self.assertEqual(row.bytes, 14)
            self.assertEqual(row.lines, 2)
            self.assertEqual(row.tokens, 4)
        finally:
            os.unlink(path)

    def test_method_label_names_the_approximation_without_a_key(self):
        _, label = tokcount.choose_counter(env={})
        self.assertIn("approx", label)


if __name__ == "__main__":
    unittest.main()
