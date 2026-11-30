"""Tests for build_examples.py: the script is copied into a throwaway checkout
and run with a fake cargo first on PATH, whose "built" ldh is a fake too."""

import os
import shutil
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

SCRIPT = Path(__file__).resolve().parent / "build_examples.py"

# Stands for cargo: logs its arguments and reports the fake ldh as the binary built.
FAKE_CARGO = """#!{python}
import json, os, sys
with open(os.environ["FAKE_LOG"], "a") as log:
    log.write("cargo " + " ".join(sys.argv[1:]) + " in " + os.getcwd() + "\\n")
if os.environ.get("FAKE_CARGO_FAILS"):
    sys.exit(101)
print(json.dumps({{"reason": "compiler-artifact", "target": {{"name": "serde"}}, "executable": None}}))
print(json.dumps({{"reason": "compiler-artifact", "target": {{"name": "ldh"}}, "executable": None}}))
print(json.dumps({{"reason": "compiler-artifact", "target": {{"name": "ldh"}}, "executable": os.environ["FAKE_LDH"]}}))
print(json.dumps({{"reason": "build-finished", "success": True}}))
"""

# Stands for the built ldh: a game folder holding `broken` fails, one holding
# `silent` exits 0 and writes nothing, any other gets a ROM and the files beside it.
FAKE_LDH = """#!{python}
import os, sys
from pathlib import Path
verb, game, flag, rom = sys.argv[1:]
assert (verb, flag) == ("build", "--out"), sys.argv
game, rom = Path(game), Path(rom)
if (game / "broken").exists():
    print("main.ldh:3:1: error[D-NOPE]: " + game.name + " is broken", file=sys.stderr)
    sys.exit(4)
if (game / "silent").exists():
    sys.exit(0)
rom.write_text("ROM of " + game.name)
for beside in (".sym", ".map", ".layout.json"):
    rom.with_suffix(beside).write_text("beside")
"""


class BuildExamples(unittest.TestCase):
    def setUp(self):
        self.tmp = Path(tempfile.mkdtemp()).resolve()
        self.addCleanup(shutil.rmtree, self.tmp)
        self.repo = self.tmp / "repo"
        (self.repo / "scripts").mkdir(parents=True)
        (self.repo / "examples").mkdir()
        shutil.copy(SCRIPT, self.repo / "scripts" / SCRIPT.name)
        self.bin = self.tmp / "bin"
        self.bin.mkdir()
        self.ldh = self.program("built-ldh", FAKE_LDH)
        self.program("cargo", FAKE_CARGO)
        # A stray ldh on PATH, which the script must never run.
        self.program("ldh", "#!{python}\nraise SystemExit('the ldh on PATH ran')\n")
        self.log = self.tmp / "log"
        self.log.write_text("")

    def program(self, name, source):
        path = self.bin / name
        path.write_text(source.format(python=sys.executable))
        path.chmod(0o755)
        return path

    def game(self, name, *markers, source="main.ldh"):
        folder = self.repo / "examples" / name
        folder.mkdir()
        if source:
            (folder / source).write_text("game")
        for marker in markers:
            (folder / marker).write_text("")
        return folder

    def run_script(self, *args, env=None):
        return subprocess.run(
            [sys.executable, "-I", "-B", str(self.repo / "scripts" / SCRIPT.name), *args],
            cwd=self.tmp,
            env={
                **os.environ,
                "PATH": f"{self.bin}{os.pathsep}{os.environ['PATH']}",
                "FAKE_LDH": str(self.ldh),
                "FAKE_LOG": str(self.log),
                **(env or {}),
            },
            capture_output=True,
            text=True,
        )

    def files(self, folder):
        return sorted(p.name for p in folder.iterdir())

    def test_builds_each_game_into_one_folder_holding_only_roms(self):
        self.game("pong")
        self.game("rogue", source="rogue.ldh")
        result = self.run_script()
        self.assertEqual(result.returncode, 0, result.stderr)
        out = self.repo / "target" / "roms"
        self.assertEqual(self.files(out), ["pong.gb", "rogue.gb"])
        self.assertEqual((out / "rogue.gb").read_text(), "ROM of rogue")
        self.assertIn("2 built, 0 failed", result.stdout)

    def test_builds_ldh_from_this_checkout(self):
        self.game("pong")
        result = self.run_script()
        self.assertEqual(result.returncode, 0, result.stderr)
        log = self.log.read_text()
        self.assertIn("cargo build --release --locked -p ldh --bin ldh", log)
        self.assertIn(f"in {self.repo}\n", log)

    def test_skips_a_folder_with_no_ldh_source(self):
        self.game("pong")
        self.game("music", source=None)
        result = self.run_script()
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(self.files(self.repo / "target" / "roms"), ["pong.gb"])
        self.assertNotIn("music", result.stdout + result.stderr)

    def test_a_failing_game_is_named_with_its_error_and_the_rest_still_build(self):
        self.game("alpha")
        self.game("beta", "broken")
        self.game("gamma")
        result = self.run_script()
        self.assertEqual(result.returncode, 1)
        out = self.repo / "target" / "roms"
        self.assertEqual(self.files(out), ["alpha.gb", "gamma.gb"])
        self.assertIn("error[D-NOPE]: beta is broken", result.stderr)
        self.assertIn("2 built, 1 failed: beta", result.stdout)

    def test_a_build_that_writes_no_rom_is_a_failure(self):
        self.game("pong", "silent")
        result = self.run_script()
        self.assertEqual(result.returncode, 1)
        self.assertIn("1 failed: pong", result.stdout)
        self.assertIn("wrote no ROM", result.stderr)

    def test_a_rom_from_an_earlier_run_does_not_survive_a_failure(self):
        folder = self.game("pong")
        self.assertEqual(self.run_script().returncode, 0)
        (folder / "broken").write_text("")
        self.assertEqual(self.run_script().returncode, 1)
        self.assertEqual(self.files(self.repo / "target" / "roms"), [])

    def test_out_names_another_folder_relative_to_the_caller(self):
        self.game("pong")
        result = self.run_script("--out", "elsewhere")
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(self.files(self.tmp / "elsewhere"), ["pong.gb"])

    def test_no_games_is_a_failure(self):
        result = self.run_script()
        self.assertEqual(result.returncode, 1)
        self.assertIn("no games", result.stderr)

    def test_a_failed_cargo_build_builds_no_game(self):
        self.game("pong")
        result = self.run_script(env={"FAKE_CARGO_FAILS": "1"})
        self.assertEqual(result.returncode, 1)
        self.assertIn("cargo could not build ldh", result.stderr)
        self.assertFalse((self.repo / "target" / "roms" / "pong.gb").exists())


if __name__ == "__main__":
    unittest.main()
