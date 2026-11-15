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

    def test_shift_frame_moves_whole_pixels_and_counts_the_ones_lost(self):
        frame = [0] * 1024
        frame[0] = 1
        frame[5 * 32 + 5] = 2
        got = run_js("shiftFrame(%s, 32, 1, -1)" % json.dumps(frame))
        want = [0] * 1024
        want[4 * 32 + 6] = 2
        self.assertEqual(got["frame"], want)
        self.assertEqual(got["lost"], 1)
        self.assertEqual(run_js("shiftFrame(%s, 32, 0, 0).lost" % json.dumps(frame)), 0)

    def test_shifts_file_parses_like_creature_art_does(self):
        good = '{"hats": {"sing": [0, -1]}}'
        got = run_js("parseShifts(%s)" % json.dumps(good))
        self.assertIsNone(got["error"])
        self.assertEqual(got["shifts"]["hats"], {"rest": [0, 0], "sing": [0, -1], "change": [0, 0]})
        self.assertEqual(got["shifts"]["tricks"]["rest"], [0, 0])
        for bad in ('{"hat": {}}', '{"hats": {"smile": [0, 0]}}', '{"hats": {"sing": [0.5, 0]}}',
                    '{"hats": {"sing": [true, 0]}}', '{"hats": {"sing": [0]}}', "{", "[]"):
            self.assertIsNotNone(run_js("parseShifts(%s).error" % json.dumps(bad)), bad)
            with self.assertRaises(ValueError, msg=bad):
                ca.parse_shifts(bad, "x")

    def test_shifts_file_is_written_in_the_documented_shape(self):
        got = run_js('shiftsJson({hats: {rest: [0, 0], sing: [0, -1], change: [0, 0]}, tricks: {rest: [1, 0], sing: [0, 0], change: [0, 0]}, tricks_fixed: []})')
        self.assertEqual(got, '{"hats": {"rest": [0, 0], "sing": [0, -1], "change": [0, 0]}, "tricks": {"rest": [1, 0], "sing": [0, 0], "change": [0, 0]}}\n')
        self.assertEqual(ca.parse_shifts(got, "x")["hats"]["sing"], (0, -1))
        self.assertTrue(run_js("shiftsAreZero(zeroShifts())"))
        self.assertFalse(run_js("shiftsAreZero(parseShifts('{\"hats\": {\"sing\": [0, 1]}}').shifts)"))

    def test_tricks_fixed_parses_and_is_written_like_creature_art_does(self):
        text = '{"tricks": {"sing": [0, 1]}, "tricks_fixed": [2, 0, 2]}'
        got = run_js("parseShifts(%s, 5)" % json.dumps(text))
        self.assertIsNone(got["error"])
        self.assertEqual(got["shifts"]["tricks_fixed"], [0, 2])
        self.assertEqual(ca.parse_shifts(text, "x")["tricks_fixed"], (0, 2))
        self.assertEqual(run_js("parseShifts('{}', 5).shifts.tricks_fixed"), [])
        for bad in ('"x"', '{}', '[-1]', '[0.5]', '[true]', '[5]'):
            text = '{"tricks_fixed": %s}' % bad
            self.assertIsNotNone(run_js("parseShifts(%s, 5).error" % json.dumps(text)), bad)
            with self.assertRaises(ValueError, msg=bad):
                ca.parse_shifts(text, "x", flair_count=5)
        written = run_js("shiftsJson(parseShifts(%s, 5).shifts)" % json.dumps('{"tricks": {"sing": [0, 1]}, "tricks_fixed": [1]}'))
        self.assertTrue(written.endswith('"tricks_fixed": [1]}\n'))
        self.assertEqual(ca.parse_shifts(written, "x")["tricks_fixed"], (1,))
        self.assertNotIn("tricks_fixed", run_js("shiftsJson(zeroShifts())"))
        # A fixed list alone is saved, so a tick made before any offset survives a reload.
        self.assertFalse(run_js("shiftsAreZero(parseShifts('{\"tricks_fixed\": [1]}', 5).shifts)"))

    def test_a_fixed_trick_is_not_moved_by_the_look(self):
        pose = [0] * 1024
        trick = [0] * 1024
        trick[3 * 32 + 3] = 3
        shifts = {"hats": {"rest": [0, 0], "sing": [0, 0], "change": [0, 0]},
                  "tricks": {"rest": [0, 0], "sing": [2, 1], "change": [0, 0]}, "tricks_fixed": [1]}
        got = run_js("[0, 1].map(function (k) { return composeLook(%s, 1, null, %s, %s, k); })"
                     % (json.dumps(pose), json.dumps(trick), json.dumps(shifts)))
        self.assertEqual(got[0][4 * 32 + 5], 3)   # trick 0 follows: row 3, column 3 -> row 4, column 5
        self.assertEqual(got[1][3 * 32 + 3], 3)   # trick 1 stays put

    def test_a_look_composes_each_part_shifted_by_its_pose(self):
        pose = [0] * 1024
        pose[10 * 32 + 10] = 1
        hat = [0] * 1024
        hat[3 * 32 + 3] = 3
        shifts = {"hats": {"rest": [0, 0], "sing": [2, 1], "change": [0, 0]},
                  "tricks": {"rest": [0, 0], "sing": [0, 0], "change": [0, 0]}}
        got = run_js("[0, 1].map(function (p) { return composeLook(%s, p, %s, null, %s); })"
                     % (json.dumps(pose), json.dumps(hat), json.dumps(shifts)))
        self.assertEqual(got[0][3 * 32 + 3], 3)
        self.assertEqual(got[1][3 * 32 + 3], 0)
        self.assertEqual(got[1][4 * 32 + 5], 3)
        self.assertEqual(got[1][10 * 32 + 10], 1)

    def test_unit_cost_with_shifts_matches_creature_art_on_the_real_art(self):
        if not os.path.isdir(ART):
            self.skipTest("no art folder")
        shifts_text = '{"hats": {"sing": [1, 1], "change": [-1, 0]}, "tricks": {"rest": [0, 1], "sing": [2, 0]}}'
        for name in ("froggy", "jizo"):
            def frames(file):
                return ca.frames_of(*ca.read_png(os.path.join(ART, file)))
            poses = frames(f"{name}.png")[:3]
            hats, tricks = frames(f"{name}-hats.png"), frames(f"{name}-tricks.png")
            plain = [[0] * 32 for _ in range(32)]
            sh = ca.parse_shifts(shifts_text, "x")
            want = ca.store([poses], [hats], [[plain] + tricks], [sh]).units
            got = run_js("creatureUnits(%s, %s, %s, parseShifts(%s).shifts).length" % (
                json.dumps([flat(f) for f in poses]), json.dumps([flat(f) for f in hats]),
                json.dumps([flat(f) for f in tricks]), json.dumps(shifts_text)))
            self.assertEqual(got, want, name)
            unshifted = ca.store([poses], [hats], [[plain] + tricks]).units
            self.assertNotEqual(got, unshifted, name)

    def test_a_pasted_image_maps_each_pixel_to_the_nearest_shade_and_crops_to_the_frame(self):
        # 3 x 2, RGBA: transparent, opaque white, light, / dark, black, translucent black.
        rgba = [0, 0, 0, 0, 255, 255, 255, 255, 170, 170, 170, 255,
                80, 80, 80, 255, 0, 0, 0, 255, 0, 0, 0, 100]
        got = run_js("pasteShades(3, 2, %s, 16)" % json.dumps(rgba))
        self.assertEqual(got[:3], [0, 0, 1])
        self.assertEqual(got[16:19], [2, 3, 0])
        self.assertEqual(sum(1 for s in got if s), 3)
        self.assertEqual(len(got), 256)
        # An image larger than the frame is cropped at its top-left.
        big = [0, 0, 0, 255] * (20 * 20)
        got = run_js("pasteShades(20, 20, %s, 16)" % json.dumps(big))
        self.assertEqual(got, [3] * 256)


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
