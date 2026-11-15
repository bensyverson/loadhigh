"""Regression tests from review rv92 of creature_art.py's unit store and shared slots
(commits 5a55fb5f and dc9e06a2).

    python3 -B -I -m unittest discover -s scripts -k Rv92
"""

import itertools
import os
import re
import unittest

import creature_art as art

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(HERE)
ART = os.path.join(ROOT, "examples", "music", "art")
MOD_RS = os.path.join(ROOT, "crates", "ldh-interp", "tests", "it", "music_app", "mod.rs")
SEMANTICS = os.path.join(ROOT, "project", "design", "04-semantics.md")


def dots(*marks):
    grid = [[0] * art.FRAME for _ in range(art.FRAME)]
    for y, x, shade in marks:
        grid[y][x] = shade
    return grid


def composed(rows, hats, tricks, pose, look, i):
    w, h, t = look
    return art.units(art.over(rows[w][pose], hats[w][h], tricks[w][t]))[i]


def looks(rows, hats, tricks):
    return list(itertools.product(range(len(rows)), range(len(hats[0])), range(len(tricks[0]))))


def slot_of(rows, pose, i):
    """The slot a cell takes, as _slot_classes keys it: its column of base units."""
    return tuple(art.units(row[pose])[i] for row in rows)


def changed_slots(rows, hats, tricks, old, new):
    """The slots whose composed unit differs between two looks."""
    out = set()
    for i in range(8):
        for p in range(len(rows[0])):
            if composed(rows, hats, tricks, p, old, i) != composed(rows, hats, tricks, p, new, i):
                out.add((i, slot_of(rows, p, i)))
    return out


def worst_change(rows, hats, tricks, part):
    """Two tiles for each slot the worst single assignment of `part` changes."""
    worst = 0
    for old in looks(rows, hats, tricks):
        for v in range([len(rows), len(hats[0]), len(tricks[0])][part]):
            new = list(old)
            new[part] = v
            if tuple(new) != old:
                worst = max(worst, 2 * len(changed_slots(rows, hats, tricks, old, tuple(new))))
    return worst


# Two creatures with the same body in unit 0 and nothing of their own in
# units 1 and 2 on any pose, and each creature's own drawing of its one hat
# there (09: "each creature of a family has its own drawing of every hat").
ROWS = [[dots((0, 0, 1)), dots((0, 0, 1))], [dots((0, 0, 1)), dots((0, 0, 1))]]
HATS = [[dots((0, 8, 1), (0, 16, 1))], [dots((0, 8, 2), (0, 16, 2))]]
TRICKS = [[dots()], [dots()]]

class WhoTakesEverySlot(unittest.TestCase):
    """rv92 M1: each creature has its own drawing of every later part, so a
    change of creature can change any slot, not only where its own unit is
    painted (09 Revision 27)."""

    def test_a_who_change_alters_a_slot_only_a_hat_paints(self):
        self.assertNotEqual(composed(ROWS, HATS, TRICKS, 0, (0, 0, 0), 1),
                            composed(ROWS, HATS, TRICKS, 0, (1, 0, 0), 1))

    def test_who_tiles_bound_every_slot_a_who_change_alters(self):
        bound = art.sprite_part_tiles(ROWS, HATS, TRICKS)["who"]
        self.assertGreaterEqual(bound, worst_change(ROWS, HATS, TRICKS, 0))

    def test_who_tiles_are_every_slot(self):
        self.assertEqual(art.sprite_part_tiles(ROWS, HATS, TRICKS)["who"],
                         2 * sum(art.slots(ROWS, HATS, TRICKS)))

    def test_09s_mask_gives_the_index_the_entries_the_script_counts(self):
        # 09: the first part is in every slot's mask; a later part where any
        # of its variants paints.
        hat, trick = art._draws(HATS), art._draws(TRICKS)
        by_09 = sum(n * len(ROWS) * (len(HATS[0]) if hat[i] else 1) * (len(TRICKS[0]) if trick[i] else 1)
                    for i, n in enumerate(art.slots(ROWS, HATS, TRICKS)))
        self.assertEqual(by_09, art.store(ROWS, HATS, TRICKS).entries)


def wide_sprite():
    """32 creatures in one pose, each painting units 0 to 6 with a pattern of
    its own and leaving unit 7 blank; one hat that paints nothing; one trick
    besides `plain` that paints unit 7 in a pattern of the creature's own. So
    224 + 32 = 256 distinct units, and unit 7 is blank under `plain`."""
    def pattern(v, ux, uy):
        marks = [(uy * 16 + b // 8, ux * 8 + b % 8, 1) for b in range(9) if (v + 1) >> b & 1]
        return marks
    rows, hats, tricks = [], [], []
    for k in range(32):
        marks = []
        for u in range(7):
            marks += pattern(k * 8 + u, u % 4, u // 4)
        rows.append([dots(*marks)])
        hats.append([dots()])
        tricks.append([dots(), dots(*pattern(k * 8 + 7, 3, 1))])
    return rows, hats, tricks


class EntryWidth(unittest.TestCase):
    def test_one_byte_entries_hold_every_unit_and_the_blank(self):
        rows, hats, tricks = wide_sprite()
        s = art.store(rows, hats, tricks)
        self.assertEqual(s.units, 256)
        blank = any(not any(composed(rows, hats, tricks, 0, (w, 0, 0), 7)) for w in range(32))
        self.assertTrue(blank, "an entry must say 'blank' (09: a blank unit takes none)")
        width = (s.index_bytes - 3 * s.slots) // s.entries
        self.assertGreaterEqual(256 ** width, s.units + 1, "256 units and a blank in one byte")



class Docs04(unittest.TestCase):
    def test_04s_cost_note_gives_the_slot_index_bytes(self):
        with open(SEMANTICS) as f:
            text = f.read()
        cost = [line for line in text.splitlines() if line.lstrip().startswith("- *Cost* (measured on placeholder art")]
        self.assertEqual(len(cost), 1)
        # 09 Revision 26: the index kept by slot is 3,696 bytes; 6,480 was by cell.
        self.assertNotIn("plus 6,480 bytes of index", cost[0])


if __name__ == "__main__":
    unittest.main()
