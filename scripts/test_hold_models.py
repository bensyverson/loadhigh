"""Tests for hold_pairs_model.py, hold_de_model.py, shift_model.py and reg_census.py.

Run: python3 -I -m unittest discover -s scripts
"""

import os
import sys
import unittest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import hold_de_model  # noqa: E402
import hold_pairs_model  # noqa: E402
import reg_census  # noqa: E402
import shift_model  # noqa: E402

SEC = '<std>:0:r'


def row(text, m, tag, act=1, pc=0):
    """A trace step as tick_shapes.py --json writes it."""
    return [text, SEC, m, [SEC], pc, act, tag]


class PairsTest(unittest.TestCase):
    def test_a_reload_with_b_free_is_held_and_saves_two(self):
        rows = [row('ld a, [$C100]', 4, 'frame load/store'),
                row('add 1', 2, 'alu'),
                row('ld a, [$C100]', 4, 'frame load/store'),
                row('ld b, 3', 2, 'constant')]
        res, total = hold_pairs_model.model(rows, 'bc')
        self.assertEqual(res[('frame', 'held')], 1)
        self.assertEqual(total, 2)  # 3 saved, less the 1 M copy

    def test_a_reload_with_b_and_c_written_between_is_not_held(self):
        rows = [row('ld a, [$C100]', 4, 'frame load/store'),
                row('ld b, a', 1, 'reg move'),
                row('ld c, a', 1, 'reg move'),
                row('ld a, [$C100]', 4, 'frame load/store')]
        res, total = hold_pairs_model.model(rows, 'bc')
        self.assertEqual(res[('frame', 'held')], 0)
        self.assertEqual(total, 0)

    def test_strict_refuses_a_register_not_written_before_the_exit(self):
        rows = [row('ld a, [$C100]', 4, 'frame load/store'),
                row('ld a, [$C100]', 4, 'frame load/store'),
                row('ret', 4, 'call/return')]
        self.assertEqual(hold_pairs_model.model(rows, 'bc')[1], 2)
        self.assertEqual(hold_pairs_model.model(rows, 'bc', strict=True)[1], 0)

    def test_a_temporary_held_loses_its_store(self):
        rows = [row('ldh [$80], a', 3, 'temps'),
                row('ldh a, [$80]', 3, 'temps'),
                row('ld b, 0', 2, 'constant')]
        res, total = hold_pairs_model.model(rows, 'bc')
        self.assertEqual(res[('temp store', 'goes, M')], 3)
        self.assertEqual(total, 4)  # 2 on the load, 3 for the store, less the copy


class DeTest(unittest.TestCase):
    def prologue(self, cell, k):
        return [row(f'ld hl, ${cell}', 3, 'prologue'), row('ld a, [hl+]', 2, 'prologue'),
                row('ld h, [hl]', 2, 'prologue'), row(f'add {k}', 2, 'prologue'),
                row('ld l, a', 1, 'prologue')]

    def test_two_pointers_alternating_pay_once_the_held_one_repeats(self):
        rows = []
        for k in range(4):
            rows += self.prologue('C200', k) + [row('ld a, [hl]', 2, 'field load/store')]
            rows += self.prologue('C300', k) + [row('ld [hl], a', 2, 'field load/store')]
        rows.append(row('ret', 4, 'call/return'))
        by_routine, total, _ = hold_de_model.model(rows)
        self.assertGreater(total, 0)
        self.assertEqual(by_routine[SEC][1], 1)

    def test_one_prologue_holds_nothing(self):
        rows = self.prologue('C200', 1) + [row('ret', 4, 'call/return')]
        self.assertEqual(hold_de_model.model(rows)[1], 0)


class ShiftTest(unittest.TestCase):
    def test_a_two_byte_run_counts_its_steps_but_not_a_trailing_one(self):
        rows = [row('sra [hl]', 4, 'alu'), row('dec l', 1, 'hl step'), row('rr [hl]', 4, 'alu'),
                row('inc l', 1, 'hl step'), row('ld a, [hl]', 2, 'field load/store')]
        runs, mem, reg = shift_model.runs(rows)
        self.assertEqual(runs[(SEC, 2, 1)], 1)
        self.assertEqual((mem, reg), (9, 4))


class CensusTest(unittest.TestCase):
    def test_counts_compiled_code_only_and_finds_routines_touching_de(self):
        asm = '\n'.join([
            'SECTION "g.ldh:1:Hero.main", ROMX, BANK[1]',
            '\tld c, a', '\tld h, d', '\tjp c, S1_B2',
            'SECTION "<std>:0:m.walk", ROMX, BANK[1]',
            '\tpush de', '\tld c, a',
            'SECTION "<std>:0:m.plain", ROMX, BANK[1]',
            '\tld b, a',
            'SECTION "runtime.asm:1:x", ROM0',
            '\tld c, a',
        ])
        shapes, lines, routines, scripts = reg_census.census(asm)
        self.assertEqual(shapes['ld c, a'], 2)
        self.assertEqual(lines, 6)
        self.assertEqual(scripts, {'g.ldh:1:Hero.main'})
        self.assertEqual({s for s, c in routines.items() if c}, {'<std>:0:m.walk'})


if __name__ == '__main__':
    unittest.main()
