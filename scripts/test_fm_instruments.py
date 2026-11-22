"""Tests for fm_instruments.py. Run: python3 -I -m unittest discover -s scripts"""

import math
import os
import sys
import tempfile
import unittest
import wave

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import fm_instruments as fm  # noqa: E402


class SineTable(unittest.TestCase):
    def test_is_256_signed_bytes(self):
        self.assertEqual(len(fm.SINE), 256)
        self.assertTrue(all(-127 <= v <= 127 for v in fm.SINE))

    def test_quarter_points(self):
        self.assertEqual(fm.SINE[0], 0)
        self.assertEqual(fm.SINE[64], 127)
        self.assertEqual(fm.SINE[192], -127)

    def test_is_odd_symmetric(self):
        for i in range(1, 128):
            self.assertEqual(fm.SINE[i], -fm.SINE[256 - i])


class PhaseIncrement(unittest.TestCase):
    def test_a440_at_8k(self):
        self.assertEqual(fm.phase_inc(440.0, 8000), 3604)

    def test_doubles_with_the_octave(self):
        self.assertAlmostEqual(fm.phase_inc(880.0, 8000), 2 * fm.phase_inc(440.0, 8000), delta=1)


class Envelope(unittest.TestCase):
    def setUp(self):
        self.env = fm.Env(attack=100, decay=100, sustain=128, release=200)

    def test_starts_at_zero_and_peaks_at_attack_end(self):
        self.assertEqual(fm.env_level(self.env, 0, hold=1000), 0)
        self.assertEqual(fm.env_level(self.env, 100, hold=1000), 255)

    def test_attack_rises_monotonically(self):
        levels = [fm.env_level(self.env, n, hold=1000) for n in range(101)]
        self.assertEqual(levels, sorted(levels))

    def test_decays_to_the_sustain_level_and_holds(self):
        self.assertEqual(fm.env_level(self.env, 200, hold=1000), 128)
        self.assertEqual(fm.env_level(self.env, 999, hold=1000), 128)

    def test_release_starts_from_where_the_note_ended(self):
        # note-off at 150, mid-decay: the release falls from that level, not from the sustain
        start = fm.env_level(self.env, 150, hold=150)
        self.assertGreater(start, 128)
        self.assertEqual(fm.env_level(self.env, 150 + 200, hold=150), 0)

    def test_release_is_silent_afterwards(self):
        self.assertEqual(fm.env_level(self.env, 5000, hold=1000), 0)


class Rendering(unittest.TestCase):
    def test_length_is_hold_plus_release(self):
        inst = fm.PRESETS["lead"]
        out = fm.render(inst, 440.0, hold=800, rate=8000)
        self.assertEqual(len(out), 800 + inst.release)

    def test_is_deterministic(self):
        inst = fm.PRESETS["pad"]
        self.assertEqual(fm.render(inst, 220.0, 2000), fm.render(inst, 220.0, 2000))

    def test_zero_index_is_a_plain_sine(self):
        env = fm.Env(attack=1, decay=1, sustain=255, release=1)
        inst = fm.Instrument("plain", (fm.Voice(ratio=(1, 1), index=0, amp=env, idx=env),), release=1)
        out = fm.render(inst, 440.0, hold=64)
        inc = fm.phase_inc(440.0, 8000)
        for n in range(8, 40):
            expect = fm.SINE[((n * inc) & 0xFFFF) >> 8]
            self.assertAlmostEqual(out[n], expect, delta=3)

    def test_modulation_adds_energy_away_from_the_carrier(self):
        env = fm.Env(attack=1, decay=1, sustain=255, release=1)
        flat = fm.Instrument("a", (fm.Voice((1, 1), 0, env, env),), release=1)
        bent = fm.Instrument("b", (fm.Voice((1, 1), 200, env, env),), release=1)
        self.assertNotEqual(fm.render(flat, 440.0, 200), fm.render(bent, 440.0, 200))

    def test_every_preset_sounds_and_ends_silent(self):
        self.assertEqual(set(fm.PRESETS), {"pad", "lead", "bell", "pluck", "bass"})
        for name, inst in fm.PRESETS.items():
            out = fm.render(inst, 261.63, hold=9000)  # past the pad's slow attack
            self.assertGreater(max(abs(v) for v in out), 40, name)
            self.assertEqual(out[-1], 0, name)

    def test_samples_stay_in_signed_byte_range(self):
        for name, inst in fm.PRESETS.items():
            out = fm.render(inst, 130.81, hold=1500)
            self.assertTrue(all(-128 <= v <= 127 for v in out), name)


class Quantizing(unittest.TestCase):
    def test_silence_sits_at_the_middle_level(self):
        for mode in ("round", "shaped"):
            self.assertEqual(set(fm.quantize([0] * 64, mode)), {8}, mode)

    def test_dither_turns_silence_into_a_noise_floor_one_level_wide(self):
        levels = set(fm.quantize([0] * 400, "dither"))
        self.assertGreater(len(levels), 1)
        self.assertTrue(levels <= {7, 8, 9})

    def test_levels_are_four_bit(self):
        sig = [int(127 * ((-1) ** (i // 7))) for i in range(500)]
        for mode in fm.QUANTIZERS:
            q = fm.quantize(sig, mode)
            self.assertTrue(all(0 <= v <= 15 for v in q), mode)

    def test_full_scale_reaches_both_ends(self):
        q = fm.quantize([127, -128, 127, -128], "round")
        self.assertEqual((max(q), min(q)), (15, 0))

    def test_dither_is_deterministic_and_differs_from_round(self):
        sig = [3] * 400  # a tail one level above silence: rounding drops it entirely
        self.assertEqual(fm.quantize(sig, "dither"), fm.quantize(sig, "dither"))
        self.assertNotEqual(fm.quantize(sig, "dither"), fm.quantize(sig, "round"))

    def test_error_feedback_keeps_a_quiet_tail_alive_on_average(self):
        sig = [5] * 800  # 5/16 of a level; plain rounding makes it a flat 8
        shaped = fm.quantize(sig, "shaped")
        mean = sum(v * 16 - 128 for v in shaped) / len(shaped)
        self.assertAlmostEqual(mean, 5, delta=1.0)
        self.assertGreater(len(set(shaped)), 1)


class QuieterQuantizers(unittest.TestCase):
    def test_modes_are_listed(self):
        self.assertEqual(fm.QUANTIZERS, ("round", "dither", "shaped", "dither_low", "hybrid"))

    def test_low_dither_leaves_silence_alone(self):
        self.assertEqual(set(fm.quantize([0] * 400, "dither_low")), {8})

    def test_low_dither_is_quieter_than_full_dither(self):
        # a wave that sits on level borders: both wiggle it, the low one less
        sig = [fm.SINE[(i * 3) & 255] // 6 for i in range(1500)]
        base = fm.quantize(sig, "round")
        moved = lambda mode: sum(a != b for a, b in zip(fm.quantize(sig, mode), base))
        self.assertGreater(moved("dither_low"), 0)
        self.assertLess(moved("dither_low"), moved("dither"))

    def test_hybrid_is_plain_rounding_while_the_sound_is_loud(self):
        loud = [100 if (i // 5) % 2 else -100 for i in range(300)]
        self.assertEqual(fm.quantize(loud, "hybrid"), fm.quantize(loud, "round"))

    def test_hybrid_carries_error_once_the_sound_is_quiet(self):
        quiet = [5] * 800
        levels = fm.quantize(quiet, "hybrid")
        self.assertGreater(len(set(levels)), 1)
        mean = sum(v * 16 - 128 for v in levels) / len(levels)
        self.assertAlmostEqual(mean, 5, delta=1.0)

    def test_hybrid_has_no_error_left_over_from_the_loud_part(self):
        # the first quiet sample after loud ones rounds as plain rounding would
        sig = [100, -100, 100, 3]
        self.assertEqual(fm.quantize(sig, "hybrid")[-1], fm.quantize(sig, "round")[-1])


class Chords(unittest.TestCase):
    def test_default_mix_divides_by_the_count(self):
        out = fm.mix_signals([[60, 0], [60, 0], [60, 0]])
        self.assertEqual(out, [60, 0])

    def test_normalizing_a_mix_fills_the_range(self):
        out = fm.mix_signals([[30, -20, 0], [30, 0, 0]], normalize=True)
        self.assertEqual(max(abs(v) for v in out), 127)

    def test_normalizing_silence_is_silence(self):
        self.assertEqual(fm.mix_signals([[0, 0], [0, 0]], normalize=True), [0, 0])


class PitchShifting(unittest.TestCase):
    def test_an_octave_doubles_or_halves_the_rate(self):
        self.assertEqual(fm.shifted_rate(8000, 12), 16000)
        self.assertEqual(fm.shifted_rate(8000, -12), 4000)

    def test_zero_is_unchanged_and_a_semitone_is_about_six_percent(self):
        self.assertEqual(fm.shifted_rate(8000, 0), 8000)
        self.assertEqual(fm.shifted_rate(8000, 1), 8476)


class LoopedSustain(unittest.TestCase):
    """The sustain slice repeats exactly, so a held pad needs no longer a bake than one slice."""

    def test_every_phase_increment_is_a_multiple_of_the_alignment(self):
        for rate in (8000, 4000):
            inst = fm.scaled(fm.PRESETS["pad"], rate)
            for note in ("C3", "C4"):
                for car, mod in fm.voice_incs(inst, fm.NOTES[note], rate, align=8):
                    self.assertEqual((car % 8, mod % 8), (0, 0), (rate, note))

    def test_a_fractional_ratio_still_lands_on_the_grid(self):
        for car, mod in fm.voice_incs(fm.PRESETS["bell"], 261.63, 8000, align=8):
            self.assertEqual((car % 8, mod % 8), (0, 0))

    def test_detuned_voices_stay_apart_after_snapping(self):
        incs = [car for car, _ in fm.voice_incs(fm.PRESETS["pad"], fm.NOTES["C3"], 8000, align=8)]
        self.assertNotEqual(incs[0], incs[1])

    def test_snapped_pitch_is_within_a_grid_step_of_the_request(self):
        for note in ("C3", "C4"):
            got = fm.looped_note(fm.PRESETS["pad"], fm.NOTES[note], 8000).root_freq
            self.assertLessEqual(abs(got - fm.NOTES[note]), 8 * 8000 / 65536 / 2 + 0.01)

    def test_slice_is_sample_identical_one_period_apart(self):
        for note in ("C3", "C4"):
            for rate in (8000, 4000):
                inst = fm.scaled(fm.PRESETS["pad"], rate)
                loop = fm.looped_note(inst, fm.NOTES[note], rate)
                long = fm.render(inst, loop.freq, loop.start + 3 * loop.length, rate, align=8)
                for i in range(loop.length):
                    self.assertEqual(long[loop.start + i], long[loop.start + loop.length + i], (note, rate, i))
                    self.assertEqual(long[loop.start + i], long[loop.start + 2 * loop.length + i])

    def test_unrolling_matches_a_full_render_of_that_many_repeats(self):
        inst = fm.PRESETS["pad"]
        loop = fm.looped_note(inst, fm.NOTES["C3"], 8000)
        for k in (1, 2, 3):
            full = fm.render(inst, loop.freq, loop.start + k * loop.length, 8000, align=8)
            self.assertEqual(fm.unroll(loop, k), full, k)

    def test_stored_size_is_prefix_slice_and_tail(self):
        inst = fm.PRESETS["pad"]
        loop = fm.looped_note(inst, fm.NOTES["C4"], 8000, slice_len=4096)
        self.assertEqual(loop.length, 4096)
        self.assertEqual(len(loop.samples), loop.start + 4096 + inst.release)
        self.assertEqual(loop.start, fm.settle_samples(inst))

    def test_settle_covers_every_envelope(self):
        self.assertEqual(fm.settle_samples(fm.PRESETS["pad"]), 12000)  # the index envelope is slowest

    def test_slice_length_must_suit_the_alignment(self):
        with self.assertRaises(ValueError):
            fm.looped_note(fm.PRESETS["pad"], 130.81, 8000, slice_len=1000)

    def test_scaling_to_4k_halves_every_envelope_length(self):
        half = fm.scaled(fm.PRESETS["pad"], 4000)
        self.assertEqual(half.release, 6000)
        self.assertEqual(half.voices[0].amp.attack, 2400)
        self.assertEqual(half.voices[0].amp.sustain, 200)  # a level, not a length

    def test_bake_cost_scales_with_samples(self):
        inst = fm.PRESETS["pad"]
        self.assertEqual(fm.bake_cycles(inst, 2000), 2 * fm.bake_cycles(inst, 1000))


class LoopedChord(unittest.TestCase):
    TRIAD = (261.63, 329.63, 392.00)  # C4 E4 G4

    def test_slice_repeats_exactly(self):
        pad = fm.PRESETS["pad"]
        loop = fm.looped_chord(pad, self.TRIAD)
        full = fm.unroll(loop, 3)
        for i in range(loop.length):
            self.assertEqual(full[loop.start + i], full[loop.start + loop.length + i])
            self.assertEqual(full[loop.start + i], full[loop.start + 2 * loop.length + i])

    def test_unrolling_matches_a_full_render_of_the_normalized_chord(self):
        pad = fm.PRESETS["pad"]
        loop = fm.looped_chord(pad, self.TRIAD)
        for k in (1, 2):
            hold = loop.start + k * loop.length
            notes = [fm.render(pad, f, hold, 8000, align=8) for f in self.TRIAD]
            self.assertEqual(fm.unroll(loop, k), fm.mix_signals(notes, normalize=True), k)

    def test_is_normalized_and_in_byte_range(self):
        loop = fm.looped_chord(fm.PRESETS["pad"], self.TRIAD)
        self.assertEqual(max(abs(v) for v in loop.samples), 127)
        self.assertTrue(all(-128 <= v <= 127 for v in loop.samples))

    def test_stored_size_is_prefix_slice_and_tail(self):
        pad = fm.PRESETS["pad"]
        loop = fm.looped_chord(pad, self.TRIAD)
        self.assertEqual(len(loop.samples), fm.settle_samples(pad) + 8192 + pad.release)
        self.assertEqual(loop.freq, self.TRIAD[0])

    def test_interval_error_stays_inside_the_grids_worst_case(self):
        # each note snaps by at most half a grid step (8 steps of 8000/65536 Hz), so an interval is
        # off by at most that much at both ends; the worst case halves with every octave up
        pad = fm.PRESETS["pad"]
        half = 8 * 8000 / 65536 / 2
        for chord in (self.TRIAD, tuple(f / 2 for f in self.TRIAD)):
            errs = fm.interval_errors(pad, chord, 8000)
            self.assertEqual(len(errs), 2)
            for f, c in zip(chord[1:], errs):
                bound = 1200 * (math.log2(1 + half / chord[0]) + math.log2(1 + half / f))
                self.assertLessEqual(abs(c), bound + 0.01)

    def test_stretching_scales_every_length(self):
        short = fm.stretched(fm.PRESETS["pad"], 0.5)
        self.assertEqual(short.release, 6000)
        self.assertEqual(short.voices[1].idx.attack, 3000)
        self.assertEqual(short.voices[0].amp.sustain, 200)
        self.assertEqual(fm.settle_samples(short), 6000)


class HardwareShift(unittest.TestCase):
    def test_register_quantizes_the_rate_to_the_wave_voices_grid(self):
        reg, actual = fm.wave_rate(8000)
        self.assertEqual(actual, 2097152 / (2048 - reg))
        self.assertAlmostEqual(actual, 8000, delta=40)
        self.assertAlmostEqual(fm.wave_rate(4000)[1], 4000, delta=10)

    def test_register_step_is_a_few_cents(self):
        a = fm.wave_rate(8000)[1]
        b = fm.wave_rate(a * 1.0005)[1]
        cents = 1200 * math.log2(max(a, b) / min(a, b))
        self.assertLess(cents, 8)

    def test_hold_never_invents_a_level(self):
        src = [0, 15, 3, 9, 12, 1] * 30
        for semis in (-12, -3, 5, 12):
            self.assertTrue(set(fm.hold_resample(src, 8000, semis, 44100)) <= set(src))

    def test_an_octave_up_skips_every_other_sample(self):
        src = list(range(16)) * 4
        out = fm.hold_resample(src, 8000, 12, 8000)
        self.assertEqual(out, src[::2])

    def test_an_octave_down_repeats_each_sample(self):
        src = list(range(16))
        out = fm.hold_resample(src, 8000, -12, 8000)
        self.assertEqual(out, [v for v in src for _ in (0, 1)])

    def test_zero_shift_at_the_same_rate_is_the_identity(self):
        src = [1, 5, 9, 2, 14]
        self.assertEqual(fm.hold_resample(src, 8000, 0, 8000), src)


class Measuring(unittest.TestCase):
    def test_snr_of_a_louder_signal_is_better(self):
        loud = [int(100 * fm.SINE[(i * 5) & 255] / 127) for i in range(800)]
        quiet = [v // 8 for v in loud]
        snr_loud = fm.snr_db(loud, fm.quantize(loud, "round"))
        snr_quiet = fm.snr_db(quiet, fm.quantize(quiet, "round"))
        self.assertGreater(snr_loud, snr_quiet + 10)

    def test_cost_counts_voices(self):
        self.assertGreater(
            fm.cycles_per_sample(fm.PRESETS["pad"]), fm.cycles_per_sample(fm.PRESETS["lead"])
        )

    def test_the_cost_is_the_figure_s18_measured(self):
        # `gbcli measure` over spikes/s18's BlockTop..BlockTop (spikes/s18/run.py):
        # the pad's two voices at ctrl 8 took 4,550.5 T a sample and the lead's
        # one voice 2,578 T, which is 1,138 and 644 M-cycles.
        self.assertLessEqual(abs(fm.cycles_per_sample(fm.PRESETS["pad"], ctrl=8) - 1138), 2)
        self.assertLessEqual(abs(fm.cycles_per_sample(fm.PRESETS["lead"], ctrl=8) - 644), 2)

    def test_slower_control_rate_is_cheaper(self):
        inst = fm.PRESETS["pad"]
        self.assertLess(fm.cycles_per_sample(inst, ctrl=16), fm.cycles_per_sample(inst, ctrl=1))


class WavFiles(unittest.TestCase):
    def test_four_bit_wav_is_8k_8bit_and_round_trips(self):
        levels = [0, 3, 8, 15, 7]
        with tempfile.TemporaryDirectory() as d:
            path = os.path.join(d, "x.wav")
            fm.write_wav4(path, levels, 8000)
            with wave.open(path, "rb") as w:
                self.assertEqual((w.getframerate(), w.getsampwidth(), w.getnchannels()), (8000, 1, 1))
                data = list(w.readframes(w.getnframes()))
        self.assertEqual(data, [v * 17 for v in levels])


class Packing(unittest.TestCase):
    """The packed sample the S17 ROM streams: two 4-bit levels a byte, header first."""

    def test_two_levels_a_byte_high_nibble_first(self):
        self.assertEqual(fm.pack_bytes([0, 15, 8, 7]), bytes([0x0F, 0x87]))

    def test_a_pack_starts_with_the_magic_and_the_layout(self):
        loop = fm.Looped(list(range(64)), start=16, length=32, freq=261.63, root_freq=262.0)
        data = fm.pack_file(loop, 8192)
        self.assertEqual(data[:4], b"LDP1")
        start, slice_, total, rate, root_mhz = fm.unpack_header(data)
        self.assertEqual((start, slice_, total, rate), (16, 32, 64, 8192))
        self.assertEqual(root_mhz, 262_000)
        self.assertEqual(len(data), 16 + 64 // 2)

    def test_the_payload_is_the_quantized_levels(self):
        loop = fm.Looped([127, -128, 127, -128], start=0, length=4, freq=262.0, root_freq=262.0)
        data = fm.pack_file(loop, 8192)
        self.assertEqual(data[16:], bytes([0xF0, 0xF0]))

    def test_an_odd_sample_count_is_refused(self):
        with self.assertRaises(ValueError):
            fm.pack_bytes([1, 2, 3])

    def test_the_pack_command_writes_a_chord_with_its_layout(self):
        with tempfile.TemporaryDirectory() as d:
            path = os.path.join(d, "chord.bin")
            fm.main(["--pack", path, "--rate", "8192", "--stretch", "0.4", "--slice", "4096"])
            with open(path, "rb") as f:
                data = f.read()
        start, slice_, total, rate, _ = fm.unpack_header(data)
        pad = fm.stretched(fm.PRESETS["pad"], 0.4)
        freqs = tuple(fm.NOTES["C4"] * 2 ** (n / 12) for n in fm.CHORDS["major"])
        loop = fm.looped_chord(pad, freqs, 8192, 4096)
        self.assertEqual((start, slice_, total, rate), (loop.start, loop.length, len(loop.samples), 8192))
        self.assertEqual(len(data), 16 + total // 2)


if __name__ == "__main__":
    unittest.main()
