"""Tests for wav_probe.py. Run: python3 -I -m unittest discover -s scripts"""

import math
import os
import struct
import sys
import tempfile
import unittest
import wave

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import wav_probe as probe  # noqa: E402


def sine(freq: float, rate: int, n: int, amp: float = 1.0) -> list[float]:
    return [amp * math.sin(2 * math.pi * freq * i / rate) for i in range(n)]


def gap_every(x: list[float], block: int, width: int = 1) -> list[float]:
    out = list(x)
    for i in range(block - width, len(out), block):
        for j in range(i, i + width):
            out[j] = 0.0
    return out


class Goertzel(unittest.TestCase):
    def test_an_integer_bin_sine_has_its_amplitude(self):
        # 1024 Hz at 8192 Hz over 8192 samples: 1024 whole periods, an exact bin
        x = sine(1024, 8192, 8192, 0.5)
        self.assertAlmostEqual(probe.tone_amplitude(x, 8192, 1024), 0.5, places=9)

    def test_another_exact_bin(self):
        x = sine(256, 8192, 8192, 1.0)
        self.assertAlmostEqual(probe.tone_amplitude(x, 8192, 256), 1.0, places=9)

    def test_a_frequency_not_present_measures_almost_nothing(self):
        x = sine(1024, 8192, 8192, 1.0)
        self.assertLess(probe.tone_amplitude(x, 8192, 256), 1e-9)

    def test_two_sines_are_measured_separately(self):
        x = [a + b for a, b in zip(sine(1024, 8192, 8192, 1.0), sine(256, 8192, 8192, 0.25))]
        self.assertAlmostEqual(probe.tone_amplitude(x, 8192, 1024), 1.0, places=9)
        self.assertAlmostEqual(probe.tone_amplitude(x, 8192, 256), 0.25, places=9)


class Buzz(unittest.TestCase):
    """The buzz is amplitude modulation at the frame rate, so a steady tone is not buzz."""

    def test_a_steady_tone_has_no_buzz(self):
        # a rectified tone ripples at twice its pitch, so keep 2f off the first three harmonics
        for freq in (512, 1024, 250):
            self.assertLess(probe.buzz_db(sine(freq, 8192, 8192, 1.0), 8192, 256), -60, freq)

    def test_silence_has_no_buzz(self):
        self.assertEqual(probe.buzz_db([0.0] * 4096, 8192, 256), -math.inf)

    def test_a_ten_percent_amplitude_modulation_is_minus_23_db(self):
        # x = (1 + 0.1 sin 2pi*256t) sin 2pi*1024t: the envelope's modulation is 0.1
        x = [
            (1 + 0.1 * math.sin(2 * math.pi * 256 * i / 8192)) * math.sin(2 * math.pi * 1024 * i / 8192)
            for i in range(8192)
        ]
        self.assertAlmostEqual(probe.buzz_db(x, 8192, 256), 10 * math.log10(0.005), places=6)

    def test_a_gap_each_block_is_audible_buzz(self):
        clean = sine(1024, 32768, 32768, 1.0)
        gapped = gap_every(clean, 128, width=4)
        self.assertGreater(probe.buzz_db(gapped, 32768, 256), -40)
        self.assertGreater(probe.buzz_db(gapped, 32768, 256), probe.buzz_db(clean, 32768, 256) + 100)

    def test_the_second_harmonic_counts(self):
        # a 0.1 modulation at 512 Hz, on a 1024 tone: within the first two harmonics
        x = [
            (1 + 0.1 * math.sin(2 * math.pi * 512 * i / 8192)) * math.sin(2 * math.pi * 1024 * i / 8192)
            for i in range(8192)
        ]
        expect = 10 * math.log10(0.005)
        self.assertAlmostEqual(probe.buzz_db(x, 8192, 256, harmonics=2), expect, places=6)
        self.assertLess(probe.buzz_db(x, 8192, 256, harmonics=1), -120)


class RawShare(unittest.TestCase):
    """The raw spectral share is a supporting figure: a 32-sample loop sits on the grid."""

    def test_a_loop_tone_is_on_the_grid(self):
        self.assertAlmostEqual(probe.raw_share_db(sine(1024, 8192, 8192), 8192, 256), 0.0, places=9)

    def test_a_tone_off_the_grid_is_not(self):
        self.assertLess(probe.raw_share_db(sine(1024, 8192, 8192), 8192, 250), -100)


class BoundarySteps(unittest.TestCase):
    def test_a_clean_sine_has_no_step_out_of_line(self):
        x = sine(900, 32768, 32768, 1.0)
        near, interior = probe.boundary_steps(x, 32768, 256)
        self.assertLess(near, interior * 1.05)

    def test_a_gap_on_every_block_is_a_step(self):
        x = gap_every(sine(900, 32768, 32768, 1.0), 128, width=4)
        near, interior = probe.boundary_steps(x, 32768, 256)
        self.assertGreater(near, interior * 1.5)


class PeakFrequency(unittest.TestCase):
    def test_a_known_tone(self):
        x = sine(1024, 32768, 32768)
        self.assertAlmostEqual(probe.peak_frequency(x, 32768, 800, 1200), 1024, delta=1)

    def test_a_shifted_tone(self):
        x = sine(1365.3, 32768, 32768)
        self.assertAlmostEqual(probe.peak_frequency(x, 32768, 1000, 1600), 1365.3, delta=2)

    def test_silence_has_no_peak(self):
        self.assertAlmostEqual(probe.peak_frequency([0.0] * 4096, 32768, 100, 2000), 100, delta=5)


class Reading(unittest.TestCase):
    def _wav(self, path: str, frames: list[tuple[int, int]], rate: int = 32000) -> None:
        with wave.open(path, "wb") as w:
            w.setnchannels(2)
            w.setsampwidth(2)
            w.setframerate(rate)
            w.writeframes(b"".join(struct.pack("<hh", l, r) for l, r in frames))

    def test_stereo_is_mixed_to_mono_and_scaled(self):
        with tempfile.TemporaryDirectory() as d:
            path = os.path.join(d, "x.wav")
            self._wav(path, [(100, 300), (-32768, 32767)])
            mono, rate = probe.read_wav(path)
        self.assertEqual(rate, 32000)
        self.assertAlmostEqual(mono[0], 200 / 32768, places=9)
        self.assertAlmostEqual(mono[1], (-32768 + 32767) / 2 / 32768, places=9)

    def test_a_window_cuts_the_selected_seconds(self):
        with tempfile.TemporaryDirectory() as d:
            path = os.path.join(d, "x.wav")
            self._wav(path, [(0, 0)] * 32000)
            mono, rate = probe.read_wav(path)
        self.assertEqual(len(probe.select(mono, rate, start=0.1, seconds=0.2)), 6400)
        self.assertEqual(len(probe.select(mono, rate, start=None, seconds=None)), 32000)

    def test_select_refuses_a_window_past_the_end(self):
        with self.assertRaises(ValueError):
            probe.select([0.0] * 100, 1000, start=0.5, seconds=0.2)


if __name__ == "__main__":
    unittest.main()
