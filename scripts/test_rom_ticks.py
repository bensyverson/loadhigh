"""Tests for rom_ticks.py's pure parts. Run: python3 -I -m unittest discover -s scripts"""

import os
import sys
import unittest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import rom_ticks  # noqa: E402


def frame(n, active, idle, lcd_off=False):
    return {"frame": n, "active_t": active, "idle_t": idle, "lcd_off": lcd_off}


class TickSpans(unittest.TestCase):
    def test_a_tick_ends_in_the_first_frame_that_halts(self):
        frames = [frame(0, 400, 100), frame(1, 800, 0), frame(2, 200, 100), frame(3, 40, 100)]
        self.assertEqual(rom_ticks.tick_spans(frames, 1), [(250, 1, 2), (10, 3, 1)])

    def test_frames_before_the_first_counted_are_left_out(self):
        frames = [frame(0, 4000, 0), frame(1, 400, 10)]
        self.assertEqual(rom_ticks.tick_spans(frames, 1), [(100, 1, 1)])

    def test_an_lcd_off_frame_adds_nothing_and_does_not_start_a_tick(self):
        frames = [frame(0, 400, 0), frame(1, 70224, 0, lcd_off=True), frame(2, 400, 10)]
        self.assertEqual(rom_ticks.tick_spans(frames, 0), [(200, 0, 3)])

    def test_a_tick_still_running_at_the_end_is_not_counted(self):
        frames = [frame(0, 400, 10), frame(1, 70224, 0)]
        self.assertEqual(rom_ticks.tick_spans(frames, 0), [(100, 0, 1)])


if __name__ == "__main__":
    unittest.main()
