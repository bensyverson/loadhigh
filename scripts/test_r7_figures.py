"""Tests for r7_figures.py's arguments.

    python3 -I -m unittest discover -s scripts -k R7
"""

import os
import subprocess
import sys
import tempfile
import unittest

SCRIPT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "r7_figures.py")


class R7Arguments(unittest.TestCase):
    def test_a_game_name_alone_is_not_taken_for_the_work_folder(self):
        # Two agents ran `r7_figures.py sokoban` and got a ./sokoban folder
        # holding a platformer run (2026-11-20).
        for game in ("sokoban", "scroller"):
            with tempfile.TemporaryDirectory() as cwd:
                run = subprocess.run(
                    [sys.executable, "-I", "-B", SCRIPT, game],
                    cwd=cwd, capture_output=True, text=True,
                )
                self.assertNotEqual(run.returncode, 0, game)
                self.assertIn("WORKDIR", run.stderr, game)
                self.assertEqual(os.listdir(cwd), [], game)


if __name__ == "__main__":
    unittest.main()
