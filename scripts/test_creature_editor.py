"""Tests for examples/music/art/editor.html's pure functions.

The page's <script id="core"> block (CRC32, PNG encoding, the margin check, the
composed-unit cost) is extracted and run through macOS's JavaScriptCore with
`osascript -l JavaScript`; the tests skip where osascript is absent. The page
itself (the fatbits grid, the file picker) has no test: it needs a browser.
"""

import json
import os
import re
import shutil
import subprocess
import sys
import tempfile
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(HERE)
EDITOR = os.path.join(ROOT, "examples", "music", "art", "editor.html")
ART = os.path.join(ROOT, "examples", "music", "art")
sys.path.insert(0, HERE)
import creature_art as ca  # noqa: E402

OSASCRIPT = shutil.which("osascript")


def core_source():
    with open(EDITOR, encoding="utf-8") as f:
        html = f.read()
    m = re.search(r'<script id="core">(.*?)</script>', html, re.S)
    if not m:
        raise AssertionError("editor.html has no <script id=\"core\"> block")
    return m.group(1)


def run_js(body):
    """Runs the core block followed by `body` (an expression whose JSON is printed)."""
    program = core_source() + "\n;JSON.stringify(" + body + ");\n"
    with tempfile.TemporaryDirectory() as tmp:
        path = os.path.join(tmp, "run.js")
        with open(path, "w", encoding="utf-8") as f:
            f.write(program)
        out = subprocess.run(
            [OSASCRIPT, "-l", "JavaScript", path], capture_output=True, text=True, timeout=120
        )
    if out.returncode != 0:
        raise AssertionError(out.stderr)
    return json.loads(out.stdout.strip())


def flat(frame):
    return [s for row in frame for s in row]


def py_units(poses, hats, tricks):
    """Distinct non-blank composed 8 x 16 units, written independently of the page."""
    def compose(pose, *parts):
        out = [row[:] for row in pose]
        for part in parts:
            for y in range(32):
                for x in range(32):
                    if part[y][x]:
                        out[y][x] = part[y][x]
        return out

    seen = set()
    for pose in poses:
        for hat in hats:
            for trick in [None] + tricks:
                grid = compose(pose, hat, *([trick] if trick else []))
                for cx in range(0, 32, 8):
                    for cy in range(0, 32, 16):
                        unit = tuple(grid[y][x] for y in range(cy, cy + 16) for x in range(cx, cx + 8))
                        if any(unit):
                            seen.add(unit)
    return seen


@unittest.skipUnless(OSASCRIPT, "osascript is absent")
class CoreFunctions(unittest.TestCase):
    def test_the_core_block_passes_its_own_self_tests(self):
        self.assertEqual(run_js("coreSelfTests()"), [])

    def test_crc32_of_the_check_string(self):
        self.assertEqual(run_js('crc32(Array.from("123456789").map(function (c) { return c.charCodeAt(0); }))'), 0xCBF43926)

    def test_encoded_png_is_read_back_by_creature_art(self):
        shades = [0, 1, 2, 3, 3, 2, 1, 0, 1, 0, 3, 2]  # 4 x 3
        hexed = run_js("hex(encodePngStored(4, 3, %s))" % json.dumps(shades))
        with tempfile.TemporaryDirectory() as tmp:
            path = os.path.join(tmp, "t.png")
            with open(path, "wb") as f:
                f.write(bytes.fromhex(hexed))
            w, h, pixels = ca.read_png(path)
        self.assertEqual((w, h), (4, 3))
        self.assertEqual(pixels, [ca.SHADES[s] for s in shades])
        self.assertEqual([ca.shade_of(p) for p in pixels], shades)

    def test_a_large_png_spans_several_stored_blocks(self):
        shades = [(x * 7 + y) % 4 for y in range(64) for x in range(1100)]
        hexed = run_js("hex(encodePngStored(1100, 64, %s))" % json.dumps(shades))
        with tempfile.TemporaryDirectory() as tmp:
            path = os.path.join(tmp, "t.png")
            with open(path, "wb") as f:
                f.write(bytes.fromhex(hexed))
            w, h, pixels = ca.read_png(path)
        self.assertEqual([ca.shade_of(p) for p in pixels], shades)

    def test_margin_check(self):
        clear = [[0] * 32 for _ in range(32)]
        ok = [row[:] for row in clear]
        ok[2][2] = 3  # exactly two clear rows above and columns left
        ok[29][29] = 3
        bad = [row[:] for row in clear]
        bad[1][10] = 1  # one clear row above
        got = run_js("[marginCheck(%s, 32), marginCheck(%s, 32)]" % (json.dumps(flat(ok)), json.dumps(flat(bad))))
        self.assertEqual(got[0]["ok"], True)
        self.assertEqual(got[0]["top"], 2)
        self.assertEqual(got[1]["ok"], False)
        self.assertEqual(got[1]["top"], 1)

    def test_unit_cost_matches_an_independent_count_on_the_real_art(self):
        if not os.path.isdir(ART):
            self.skipTest("no art folder")
        total_js = total_py = 0
        for name in ca.ROSTER:
            def frames(file):
                path = os.path.join(ART, file)
                return [flat(f) for f in ca.frames_of(*ca.read_png(path))]
            if not os.path.exists(os.path.join(ART, f"{name}-hats.png")):
                continue
            poses, hats, tricks = frames(f"{name}.png"), frames(f"{name}-hats.png"), frames(f"{name}-tricks.png")
            got = run_js("creatureUnits(%s, %s, %s).length" % (json.dumps(poses), json.dumps(hats), json.dumps(tricks)))
            grid = lambda fs: [[f[y * 32 : (y + 1) * 32] for y in range(32)] for f in fs]
            want = len(py_units(grid(poses), grid(hats), grid(tricks)))
            self.assertEqual(got, want, name)
            total_js += got
            total_py += want
        self.assertEqual(total_js, total_py)


class PageScript(unittest.TestCase):
    def test_no_builtin_taking_a_second_argument_is_handed_to_an_array_method(self):
        # arr.map(Array.from) passes each index as Array.from's mapping
        # function: "number 0 is not a function" when Ben opened his folder.
        with open(EDITOR, encoding="utf-8") as f:
            page = f.read()
        bad = re.findall(r"\.(?:map|forEach|filter|some|every|flatMap)\((?:Array\.from|parseInt)\)", page)
        self.assertEqual(bad, [])


if __name__ == "__main__":
    unittest.main()
