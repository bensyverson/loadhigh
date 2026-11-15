"""Tests for music_s12_compare.py's decoding and key scripts; the
comparison itself needs gbcli and runs by hand.

    python3 -B -I -m unittest discover -s scripts -p 'test_music_s12_compare.py'
"""

import unittest

import music_s12_compare as cmp


class Decoding(unittest.TestCase):
    def test_a_pulse_period_is_its_semitone_above_c1(self):
        # S12's E5 (gbcli: period 1849 = E5 -1.6c) and C5 (1798).
        self.assertEqual(cmp.semitone(1849, wave=False), 52)
        self.assertEqual(cmp.semitone(1798, wave=False), 48)

    def test_the_wave_sounds_an_octave_below_a_pulse_at_one_period(self):
        self.assertEqual(cmp.semitone(1547, wave=True), 24)   # C3

    def test_a_noise_setting_is_its_clock_in_hertz(self):
        self.assertEqual(cmp.noise_hz(0x72), 1024)
        self.assertEqual(cmp.noise_hz(0x10), 262144)
        self.assertEqual(cmp.noise_hz(0x00), 524288)   # divisor code 0 is 0.5

    def test_note_starts_come_from_triggers_with_the_period_written_before(self):
        writes = [
            (9, 0xFF12, 0xF3), (9, 0xFF13, 0x39), (9, 0xFF14, 0x87),   # pulse 1, E5
            (9, 0xFF21, 0xF1), (9, 0xFF22, 0x72), (9, 0xFF23, 0x80),   # noise, 1024 Hz
            (10, 0xFF14, 0x07),                                        # a tune: no trigger
            (12, 0xFF1C, 0x20), (12, 0xFF1D, 0x0B), (12, 0xFF1E, 0x86),   # wave, C3
        ]
        self.assertEqual(cmp.starts(writes), [
            (9, 0, 52), (9, 3, 1024), (12, 2, 24),
        ])

    def test_a_trigger_at_a_silent_level_is_a_stop_not_a_note(self):
        # std.sound's stop: a level-0 envelope that holds, triggered; the wave at 0%.
        writes = [
            (5, 0xFF12, 0x08), (5, 0xFF14, 0x80),
            (5, 0xFF21, 0x08), (5, 0xFF23, 0x80),
            (5, 0xFF1C, 0x00), (5, 0xFF1E, 0x80),
            (6, 0xFF17, 0x2A), (6, 0xFF19, 0x87),          # a swell from level 2, up: a note
        ]
        self.assertEqual([v for _, v, _ in cmp.starts(writes)], [1])

    def test_drums_are_ranked_low_to_high_as_the_three_lanes(self):
        self.assertEqual(cmp.lanes([1024, 262144, 4096, 1024]), {1024: 0, 4096: 1, 262144: 2})


class Steps(unittest.TestCase):
    def test_s12_begins_a_step_on_the_frame_after_its_count_passes(self):
        # The audio log's first notes: steps 0, 2, 3, 4, 6 at frames 9, 24, 32, 39, 54.
        self.assertEqual([cmp.step_frame(k) for k in (0, 2, 3, 4, 6)], [0, 15, 23, 30, 45])

    def test_a_step_lands_in_the_frame_of_its_whole_count_and_never_drifts(self):
        self.assertEqual(cmp.step_frame(256), 1911)


class Expected(unittest.TestCase):
    def test_s12s_song_less_the_steps_a_row_sits_out(self):
        want = cmp.expected(16, [(1, 0, 16), (0, 3, 6)])
        self.assertEqual(sorted(k for (k, r) in want if r == 0), [0, 2, 6, 8, 10, 11, 12])
        self.assertFalse(any(r == 1 for (_, r) in want))
        self.assertEqual(want[(6, 3)], 2, "the hat, written after the kick on step 6, is heard")

    def test_a_resume_is_placed_by_the_song_it_plays(self):
        # rv91 L3: the after-Start line read S12's bar step off a grid anchored
        # on its own first note, so it always printed the pause's step.
        song = cmp.expected(16 + 13, [])
        heard = {(k - 13, r): v for (k, r), v in song.items() if k >= 13 and r != 1}
        self.assertEqual(cmp.bar_steps(heard, 16), [13])
        self.assertEqual(cmp.bar_steps({(0, 0): 99}, 16), [])

    def test_a_semitone_offset_is_its_place_in_c_major(self):
        self.assertEqual([cmp.degree(o) for o in (0, 4, 16, 1)], [0, 2, 9, None])


class PlayIn(unittest.TestCase):
    def test_a_note_is_reached_tapped_held_over_its_steps_and_let_go(self):
        keys, cursor = cmp.play_note(cmp.Cursor(tick=10, step=0, place=7), step=2, place=9, length=2)
        self.assertEqual(keys, [
            "RIGHT@10", "-RIGHT@11", "RIGHT@12", "-RIGHT@13",
            "UP@14", "-UP@15", "UP@16", "-UP@17",
            "A@18", "RIGHT@20", "-RIGHT@21", "-A@24",
        ])
        self.assertEqual(cursor, cmp.Cursor(tick=26, step=3, place=9))

    def test_a_one_step_note_moves_left_and_down(self):
        keys, cursor = cmp.play_note(cmp.Cursor(tick=0, step=3, place=1), step=2, place=0, length=1)
        self.assertEqual(keys, ["LEFT@0", "-LEFT@1", "DOWN@2", "-DOWN@3", "A@4", "-A@6"])
        self.assertEqual(cursor, cmp.Cursor(tick=8, step=2, place=0))


if __name__ == "__main__":
    unittest.main()
