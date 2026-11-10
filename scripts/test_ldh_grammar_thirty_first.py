"""Tests for ldh_grammar_check.py: rulings ▸ Thirty-first round and Twenty-eighth round 6,
syntax side, as crates/ldh-syntax/tests/thirty_first_round.rs pins them for the Rust parser.

A type may be `pool P`, a pool parameter (Twenty-eighth round 6); a top-level pool may end
in `recycle`; and `sprites cycle`, optionally `keep K, K2`, is a scene setting beside `map`,
`hud` and `messages`. `recycle`, `sprites`, `cycle` and `keep` are contextual keywords: at an
owner member's start `sprites` is the keyword and wins (D-KEYWORD-AS-NAME, as `anim`), and
everywhere else each is an ordinary name. Where a pool type may stand is the checker's rule,
not the grammar's.

Run with the rest of the scripts suite (see test_ldh_grammar_check.py's docstring).
"""

import os
import sys
import unittest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import ldh_grammar_check as gc  # noqa: E402

SHOT = "actor Shot 8x8 {\n  vel: v2\n}\n"


def scene(member):
    return "scene Play {\n  " + member + "\n}\n"


def actor(member):
    return "actor Ship 16x16 {\n  " + member + "\n}\n"


class ThirtyFirstRound(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.parser = gc.build_parser()

    def ok(self, code):
        self.assertIsNone(gc.check_code(self.parser, code), code)

    def bad(self, code, want, at=None):
        err = gc.check_code(self.parser, code)
        self.assertIsNotNone(err, code)
        self.assertIn(want, err)
        if at is not None:
            self.assertTrue(err.startswith(at), err)
        return err

    # ---- `pool P`, a pool parameter (Twenty-eighth round 6) -----------------

    def test_a_task_may_take_a_pool_parameter(self):
        self.ok(SHOT + "task spiral(into: pool Shot, from: v2, n: u8) {\n"
                "  spawn Shot(pos: from) in into\n}\n")

    def test_a_proc_may_kill_through_a_pool_parameter(self):
        self.ok("proc cull(into: pool Actor) {\n  for b in into {\n    kill b\n  }\n}\n")

    def test_a_pool_type_takes_a_path(self):
        self.ok("proc cull(into: pool foes.Foe) {\n}\n")

    def test_a_pool_type_may_stand_wherever_a_type_may(self):
        """The grammar takes it anywhere; its placement is ldh-check's rule."""
        self.ok("proc p() {\n  let q: pool Shot = shots\n}\n")

    def test_an_optional_pool_type_is_refused(self):
        self.bad("proc cull(into: pool Actor?) {\n}\n", "D-SYNTAX", at="1:27:")

    def test_a_pool_type_needs_a_kind(self):
        self.bad("proc cull(into: pool) {\n}\n", "D-SYNTAX", at="1:21:")

    # ---- `recycle` on a pool ------------------------------------------------

    def test_a_pool_may_recycle(self):
        self.ok("pool shots: Shot[64] recycle\n")

    def test_a_pool_sized_by_a_let_may_recycle(self):
        self.ok("let N = 8\npool shots: Shot[N] recycle\n")

    def test_a_pool_without_recycle_still_parses(self):
        """Guard."""
        self.ok("pool shots: Shot[64]\npool foes: Foe[8]\n")

    def test_recycle_misspelled_is_refused(self):
        """Guard."""
        self.bad("pool shots: Shot[64] recyle\n", "D-SYNTAX", at="1:22:")

    def test_recycle_before_the_size_is_refused(self):
        """Guard."""
        self.bad("pool shots: Shot recycle[64]\n", "D-SYNTAX")

    def test_a_reserved_word_as_a_pool_size_is_a_reserved_name(self):
        """Guard: a name may stand there, so the word is named; ldh-syntax said D-SYNTAX
        until this round (found by the drift run's --report)."""
        self.bad("pool shots: Shot[pool] recycle\n", "D-RESERVED-NAME", at="1:18:")

    def test_recycle_is_an_ordinary_name_elsewhere(self):
        """Guard."""
        self.ok("let recycle = 3\nproc p(recycle: u8) {\n  let n = recycle + 1\n}\n")

    # ---- `sprites cycle` -----------------------------------------------------

    def test_a_scene_may_cycle_its_sprites(self):
        self.ok(scene("sprites cycle"))

    def test_a_scene_may_keep_one_kind_out_of_the_cycle(self):
        self.ok(scene("sprites cycle keep Ship"))

    def test_a_scene_may_keep_several_kinds(self):
        self.ok(scene("sprites cycle keep Ship, Boss"))

    def test_the_kept_list_may_wrap_after_a_comma(self):
        self.ok(scene("sprites cycle keep Ship,\n    Boss"))

    def test_sprites_cycle_sits_beside_the_other_settings(self):
        self.ok("scene Play {\n  map stage1\n  hud bottom 2\n  sprites cycle keep Ship\n"
                "  score: u16 = 0\n  every frame { score += 1 }\n}\n")

    def test_sprites_cycle_in_an_actor_is_a_scene_setting_in_actor(self):
        err = self.bad(actor("sprites cycle keep Ship"), "D-SCENE-SETTING-IN-ACTOR", at="2:3:")
        self.assertIn("`sprites` is a scene setting", err)

    def test_sprites_alone_is_refused(self):
        """At a member's start the keyword wins, so a line of `sprites` alone is the word
        written as a name, as `anim` alone is (the brief asked for D-SYNTAX here)."""
        self.bad(scene("sprites"), "D-KEYWORD-AS-NAME", at="2:3:")

    def test_keep_with_no_kind_is_refused(self):
        """Guard."""
        self.bad(scene("sprites cycle keep"), "D-SYNTAX")

    def test_keep_without_cycle_is_refused(self):
        """Guard."""
        self.bad(scene("sprites keep Ship"), "D-SYNTAX", at="2:11:")

    def test_a_trailing_comma_after_the_kept_kinds_is_refused(self):
        """Guard."""
        self.bad(scene("sprites cycle keep Ship,"), "D-SYNTAX")

    def test_sprites_as_a_field_at_a_member_start_is_keyword_as_name(self):
        err = self.bad(scene("sprites: u8 = 0"), "D-KEYWORD-AS-NAME", at="2:3:")
        self.assertIn("rename the field", err)
        self.bad(actor("sprites: u8 = 0"), "D-KEYWORD-AS-NAME", at="2:3:")

    def test_sprites_assigned_at_a_member_start_is_keyword_as_name(self):
        err = self.bad(scene("sprites = 3"), "D-KEYWORD-AS-NAME", at="2:3:")
        self.assertIn("rename the variable", err)

    def test_sprites_cycle_and_keep_are_names_elsewhere(self):
        """Guard."""
        self.ok("proc p() {\n  let sprites = 3\n  let cycle = 1\n  let keep = 2\n"
                "  x = cycle + keep\n  sprites = 4\n}\n")
        self.ok(scene("every frame {\n    sprites = 3\n  }"))
        self.ok("record R { sprites: u8, cycle: u8, keep: u8 }\n")

    def test_sprites_is_still_a_screen_mask_name(self):
        """Guard: `screen … masking sprites, hud` (07 ▸ ldh test)."""
        self.ok('scene Title {\n}\ntest t "x" in Title {\n  screen "a.png" masking sprites, hud\n}\n')


if __name__ == "__main__":
    unittest.main()
