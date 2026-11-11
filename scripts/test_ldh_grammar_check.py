"""Tests for ldh_grammar_check.py.

Run the whole scripts suite with:
  uv run --no-cache --with lark==1.3.1 --with interegular==0.3.3 python -I -m unittest discover -s scripts
The parse tests need lark; the extractor and newline-rule tests do not.
"""

import glob
import os
import sys
import unittest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import ldh_grammar_check as gc  # noqa: E402
import ldh_template  # noqa: E402


def toks(*pairs):
    """Build tokens from (type, value) pairs; newlines are ("_NL", "\\n")."""
    out = []
    line = 1
    for ty, val in pairs:
        out.append(gc.Tok(ty, val, line, 1))
        if ty == "_NL":
            line += 1
    return out


def shape(tokens):
    return [t.type if t.type == "TERM" else t.value for t in tokens]


class ExtractBlocks(unittest.TestCase):
    def test_finds_an_ldh_block_with_its_first_code_line(self):
        text = "# Title\n\n```ldh\nvar x: u8 = 1\n```\n"
        blocks = gc.extract_blocks(text, "d.md")
        self.assertEqual(len(blocks), 1)
        self.assertEqual(blocks[0].path, "d.md")
        self.assertEqual(blocks[0].line, 4)
        self.assertEqual(blocks[0].code, "var x: u8 = 1\n")

    def test_ignores_other_languages(self):
        text = "```python\nx = 1\n```\n```ldh\nvar y: u8 = 2\n```\n```\nplain\n```\n"
        blocks = gc.extract_blocks(text, "d.md")
        self.assertEqual([b.code for b in blocks], ["var y: u8 = 2\n"])

    def test_two_blocks_keep_their_own_lines(self):
        text = "```ldh\na = 1\n```\ntext\n```ldh\nb = 2\nc = 3\n```\n"
        blocks = gc.extract_blocks(text, "d.md")
        self.assertEqual([b.line for b in blocks], [2, 6])
        self.assertEqual(blocks[1].code, "b = 2\nc = 3\n")

    def test_indented_fence_is_dedented(self):
        text = "- item\n\n  ```ldh\n  var x: u8 = 1\n    y = 2\n  ```\n"
        blocks = gc.extract_blocks(text, "d.md")
        self.assertEqual(blocks[0].code, "var x: u8 = 1\n  y = 2\n")
        self.assertEqual(blocks[0].line, 4)

    def test_unterminated_fence_is_an_error(self):
        with self.assertRaises(gc.FenceError) as cm:
            gc.extract_blocks("```ldh\nvar x: u8 = 1\n", "d.md")
        self.assertIn("d.md:1", str(cm.exception))


class NewlineRule(unittest.TestCase):
    def term(self, *pairs):
        return shape(gc.terminate(toks(*pairs)))

    def test_newline_terminates_a_statement(self):
        got = self.term(("IDENT", "a"), ("_NL", "\n"), ("IDENT", "b"))
        self.assertEqual(got, ["a", "TERM", "b"])

    def test_line_ending_in_binary_operator_continues(self):
        got = self.term(("IDENT", "a"), ("PLUS", "+"), ("_NL", "\n"), ("IDENT", "b"))
        self.assertEqual(got, ["a", "+", "b"])

    def test_line_ending_in_comma_or_open_bracket_continues(self):
        for v in (",", "(", "[", "{", "=", "+=", "=>", "->"):
            got = self.term(("X", "f"), ("X", v), ("_NL", "\n"), ("IDENT", "b"))
            self.assertEqual(got, ["f", v, "b"], v)

    def test_line_ending_in_else_or_with_continues(self):
        for v in ("else", "with", "finally"):
            got = self.term(("X", "}"), ("X", v), ("_NL", "\n"), ("X", "{"))
            self.assertEqual(got, ["}", v, "{"], v)

    def test_rule_uses_no_lookahead_so_a_closer_on_the_next_line_gets_a_term(self):
        # Lark's contextual lexer lexes each token in the parser's current state, so
        # the postlexer cannot peek; the grammar allows a TERM before a closer instead.
        got = self.term(("IDENT", "a"), ("_NL", "\n"), ("X", "}"))
        self.assertEqual(got, ["a", "TERM", "}"])

    def test_semicolon_is_a_terminator(self):
        got = self.term(("IDENT", "a"), ("SEMI", ";"), ("IDENT", "b"))
        self.assertEqual(got, ["a", "TERM", "b"])

    def test_consecutive_terminators_collapse(self):
        got = self.term(("IDENT", "a"), ("SEMI", ";"), ("_NL", "\n"), ("_NL", "\n"), ("IDENT", "b"))
        self.assertEqual(got, ["a", "TERM", "b"])

    def test_leading_terminators_are_dropped_and_trailing_ones_collapse_to_one(self):
        got = self.term(("_NL", "\n"), ("IDENT", "a"), ("_NL", "\n"), ("SEMI", ";"))
        self.assertEqual(got, ["a", "TERM"])

    def test_string_literal_that_looks_like_an_operator_still_terminates(self):
        got = self.term(("IDENT", "a"), ("STRING", '"+"'), ("_NL", "\n"), ("IDENT", "b"))
        self.assertEqual(got, ["a", '"+"', "TERM", "b"])

    def test_term_takes_the_line_of_the_newline_that_made_it(self):
        out = list(gc.terminate(toks(("IDENT", "a"), ("_NL", "\n"), ("_NL", "\n"), ("IDENT", "b"))))
        self.assertEqual([t.type for t in out], ["IDENT", "TERM", "IDENT"])
        self.assertEqual(out[1].line, 1)

    def test_the_angle_closing_a_ring_type_ends_a_line(self):
        # S4 edit E2: `history: ring<Move, 64>` at the end of a line is a whole field;
        # that `>` closes the type, it is not the binary operator.
        got = self.term(("IDENT", "h"), ("X", ":"), ("RING", "ring"), ("X", "<"), ("IDENT", "M"),
                        ("X", ","), ("INT", "64"), ("X", ">"), ("_NL", "\n"), ("X", "on"))
        self.assertEqual(got, ["h", ":", "ring", "<", "M", ",", "64", ">", "TERM", "on"])

    def test_an_identifier_named_ring_does_not_open_a_ring_type(self):
        # `ring` is contextual: only the RING token (type position) opens a ring type.
        got = self.term(("IDENT", "ring"), ("X", "<"), ("INT", "4"), ("_NL", "\n"), ("IDENT", "b"),
                        ("X", "="), ("IDENT", "a"), ("X", ">"), ("_NL", "\n"), ("IDENT", "c"))
        self.assertEqual(got, ["ring", "<", "4", "TERM", "b", "=", "a", ">", "c"])

    def test_a_comparison_gt_at_a_line_end_still_continues(self):
        got = self.term(("IDENT", "a"), ("X", ">"), ("_NL", "\n"), ("IDENT", "b"))
        self.assertEqual(got, ["a", ">", "b"])

    def test_a_less_than_earlier_does_not_make_a_later_gt_close_a_type(self):
        got = self.term(("IDENT", "a"), ("X", "<"), ("IDENT", "b"), ("_NL", "\n"),
                        ("IDENT", "c"), ("X", ">"), ("_NL", "\n"), ("IDENT", "d"))
        self.assertEqual(got, ["a", "<", "b", "TERM", "c", ">", "d"])

    def test_else_on_its_own_line_does_not_continue(self):
        # Like Go: `} else {` must share a line, because the rule cannot look ahead.
        got = self.term(("X", "}"), ("_NL", "\n"), ("X", "else"))
        self.assertEqual(got, ["}", "TERM", "else"])

    def test_a_reserved_word_lexed_as_a_name_is_marked_for_the_parser(self):
        # No rule takes the mark, so the parse stops there and check_code decides between
        # D-RESERVED-NAME and D-SYNTAX by whether a name could stand (SecondReview).
        got = list(gc.terminate(toks(("IDENT", "while"))))
        self.assertEqual([(t.type, t.value) for t in got], [(gc.RESERVED_TOKEN, "while")])


DANGLING_ELSE = r"""
start: s
s: "if" "c" s | "if" "c" s "else" s | "x"
%import common.WS
%ignore WS
"""

TERMINAL_COLLISION = r"""
start: A | B
A: /a+/
B: /a/
"""


class Conflicts(unittest.TestCase):
    """The conflict report must hear Lark's shift/reduce log on its first call in a
    fresh process; lark's import resets the 'lark' logger's level, which once
    silenced it (the CLI reported 0 while strict mode found 79)."""

    def test_toy_dangling_else_is_reported_in_a_fresh_process(self):
        import subprocess

        code = (
            "import sys; sys.path.insert(0, %r); import ldh_grammar_check as g; "
            "print(len(g.collect_conflicts(%r)))" % (os.path.dirname(os.path.abspath(__file__)), DANGLING_ELSE)
        )
        out = subprocess.run([sys.executable, "-B", "-I", "-c", code], capture_output=True, text=True, check=True)
        self.assertEqual(out.stdout.strip(), "1", out.stderr)

    def test_strict_build_names_the_toy_conflict(self):
        err = gc.strict_error(DANGLING_ELSE)
        self.assertIsNotNone(err)
        self.assertIn("Shift/Reduce", err)

    def test_strict_build_names_a_terminal_collision(self):
        # Strict mode's lexer check (needs interegular) must report, not swallow.
        err = gc.strict_error(TERMINAL_COLLISION)
        self.assertIsNotNone(err)
        self.assertIn("Collision", err)

    def test_ldh_grammar_is_conflict_free_under_strict(self):
        self.assertIsNone(gc.strict_error())

    def test_ldh_grammar_reports_zero_conflicts(self):
        self.assertEqual(gc.collect_conflicts(), [])


class Parse(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.parser = gc.build_parser()

    def ok(self, code):
        err = gc.check_code(self.parser, code)
        self.assertIsNone(err, err)

    def bad(self, code):
        self.assertIsNotNone(gc.check_code(self.parser, code))

    def test_items_and_actor(self):
        self.ok(
            "game Pong { target: dmg, edition: 1 }\n"
            "sprite ball 8x8 (dot)\n"
            "sfx blip bloop\n"
            "var p1: u8 = 0\n"
            "actor Ball 8x8 sprite ball {\n"
            "  vx: i8 = 1\n"
            "  on hit Paddle as p when moving { vx = -vx; play blip }\n"
            "  every frame { pos.x += vx }\n"
            "}\n"
            "start Title\n"
        )

    def test_if_expression_and_logic_operators(self):
        self.ok("proc f() { let x = if a && !b || c { 1 } else { 2 } }\n")

    def test_python_conditional_and_ternary_do_not_parse(self):
        self.bad("proc f() { let x = 1 if c else 2 }\n")
        self.bad("proc f() { let x = c ? 1 : 2 }\n")

    def test_let_else_spawn_and_await_expression(self):
        self.ok(
            "scene S {\n"
            "  loop {\n"
            "    let b = spawn Ball(pos: (76, 68)) else { goto Title }\n"
            "    let i = await menu [\"A\", \"B\"] wrap\n"
            "    await say \"hi\"\n"
            "    wait until b.pos.x < -8 || b.pos.x > 160\n"
            "  }\n"
            "}\n"
        )

    def test_inout_param_and_ampersand_argument(self):
        self.ok(
            "proc step(inout body: State, k: Body) { body.n += 1 }\n"
            "proc go() { step(&hero_body, HERO) }\n"
        )

    def test_bounded_while_and_record_constructor(self):
        self.ok("fn f(n: u8) -> u8 { while n > 0 max 16 { n -= 1 }; return Stats(hp: 1, atk: 2).hp }\n")

    def test_multiline_constructor_and_match(self):
        self.ok(
            "let B = platformer.Body(\n"
            "  accel: 0.125, decel: 0.25,\n"
            "  jump: -4,\n"
            ")\n"
            "proc g(c: Choice) {\n"
            "  match c {\n"
            "    Pick(i) => { use_item(i) }\n"
            "    Back => {}\n"
            "  }\n"
            "}\n"
        )

    def test_map_table_test_block_and_raster(self):
        self.ok(
            "map room cell 16 ram legend { '#': wall, '.': floor, '@': spawn Hero } \"\"\"\n"
            "#{#*18}#\n"
            "\"\"\"\n"
            "table foes: Stats (hp, atk, def) {\n"
            "  SLIME: 12 5 2\n"
            "  BAT:    9 6 1\n"
            "}\n"
            "test P2 \"paddle stops at the top\" in Play {\n"
            "  hold up for 200\n"
            "  expect Paddle.pos.y == 8\n"
            "  power_cycle\n"
            "  expect within 30: p1 == 0\n"
            "}\n"
            "raster road scroll.x { lines 0..16: 0; lines 48..144: road[line] }\n"   # R3, twelfth round
        )

    def test_allow_tear_and_seamless_goto(self):
        self.ok("scene Boss allow tear {\n  allow tear { blit(arena, 0, 2) }\n  goto Title seamless\n}\n")

    def test_await_and_spawn_are_not_sub_expressions(self):
        self.bad("proc f() { let x = 1 + await t() }\n")
        self.ok("proc f() { x = await t() }\n")

    def test_equals_label_does_not_parse(self):
        self.bad("proc f() { let s = Stats(hp = 1) }\n")

    def test_reserved_word_as_name_fails(self):
        self.bad("var loop: u8 = 1\n")

    # Protocols (rulings ▸ Third round 1): field-only, Swift-style.
    def test_protocol_declaration(self):
        self.ok("protocol Pushable { cell: Cell }\n")
        self.ok("protocol Talkable {\n  lines: text,\n  facing: Dir,\n}\n")

    def test_actor_declares_conformance_after_its_name(self):
        self.ok("actor Crate: Pushable 16x16 sprite crate {\n  cell: Cell = (0, 0)\n}\n")
        self.ok("actor Hero: Gridded, Talkable 16x16 hitbox 12x15 sprite hero {\n  cell: Cell = (0, 0)\n}\n")

    def test_protocol_typed_parameter_and_iteration_over_a_protocol(self):
        self.ok(
            "proc push(mover: Gridded, dir: Dir) -> bool {\n"
            "  for c in Pushable { if c.cell == mover.cell { return false } }\n"
            "  return true\n"
            "}\n"
            "task talk(npc: Talkable) { await say npc.lines }\n"
        )

    def test_protocol_is_reserved(self):
        self.bad("var protocol: u8 = 1\n")

    def test_protocol_without_fields_does_not_parse(self):
        self.bad("protocol Empty { }\n")

    def test_top_level_let_is_a_compile_time_constant(self):
        # Ninth-round ruling: `let` replaces `const` at the top level.
        self.ok("let SPEED: fx = 1.5\nlet MAX_SHOTS: u8 = 8\n")

    def test_pool_capacity_may_name_a_top_level_let(self):
        # Tenth-round ruling 1.
        self.ok("let MAX_SHOTS: u8 = 8\npool shots: Shot[MAX_SHOTS]\n")

    def test_const_is_reserved_and_no_longer_declares(self):
        self.bad("const SPEED: fx = 1.5\n")

    def test_scene_map_may_index_a_const_set_of_maps(self):
        # Ninth-round ruling 2: chosen once at scene start from a known set.
        self.ok("let LEVELS: map[3] = [level1, level2, level3]\nscene Level {\n  map LEVELS[level_no]\n}\n")

    def test_local_var_is_mutable_and_let_is_constant(self):
        # Seventh-round ruling: Swift's model, `var` a mutable local and `let` a constant.
        self.ok("fn f() -> u16 {\n  var x = 0\n  x = 300\n  let y: u16 = x\n  return y\n}\n")

    def test_scene_declares_its_map(self):
        # Sixth-round ruling 1: `map well` is a static declaration in the scene's body.
        self.ok("scene Play {\n  map well\n  hud bottom 2\n}\n")

    def test_protocol_field_marked_let_is_read_only(self):
        # Fifth-round ruling: `let` marks a field read-only through the protocol.
        self.ok("protocol Talkable { let name: text, mood: Mood }\n")

    def test_ring_is_usable_as_a_name(self):
        self.ok("proc f(ring: u8) {\n  let ok = ring < 4\n  let b = a >\n    c\n}\n")

    def test_gt_continues_after_a_ring_field(self):
        """Guard: green on the grammar before its ruling landed, so it pins that the
        change kept this form, not the change itself."""
        self.ok("actor H 16x16 {\n  history: ring<Move, 64>\n  on press b {\n    let q = a >\n      c\n  }\n}\n")

    # Negative tests for the new forms: each pins a ruling by what must not parse.
    def test_protocol_field_cannot_be_var(self):
        self.bad("protocol P { var x: u8 }\n")

    def test_pool_capacity_is_a_number_or_a_name_not_an_expression(self):
        self.bad("pool s: Shot[MAX + 1]\n")

    def test_scene_map_takes_a_name_or_indexed_name_not_an_expression(self):
        self.bad("scene L {\n  map = well\n}\n")
        self.bad("scene L {\n  map 1 + 2\n}\n")
        self.bad("scene L {\n  map f(x)\n}\n")

    def test_legend_entry_has_at_most_one_tile_name(self):
        self.bad("map l legend { '*': a b spawn C } \"\"\"\n*\n\"\"\"\n")

    def test_local_var_takes_a_name_and_an_initializer_without_else(self):
        self.bad("proc f() { var b = spawn B else { } }\n")
        self.bad("proc f() { var x: u8 }\n")

    def test_top_level_let_is_an_expression_constant_only(self):
        self.bad("let x = await t()\n")
        self.bad("let x = spawn B\n")

    def test_top_level_var_is_typed(self):
        self.ok("var x: u8\n")
        self.bad("var x = 1\n")

    # Spike S4 grammar edits (project/2026-11-07-spike-s4-transcription.md ▸ Grammar edits).
    def test_legend_entry_names_the_tile_under_a_spawn(self):
        # E1: Sokoban's '*' is a crate standing on a target.
        self.ok(
            "map l cell 16 ram legend { '*': target spawn Crate in crates, '@': floor spawn Hero } \"\"\"\n"
            "#@*#\n"
            "\"\"\"\n"
        )


class TwelfthRound(unittest.TestCase):
    """Surface changes from rulings ▸ Twelfth round (2026-11-08). Where a ruling
    replaced a spelling, the new one parses and the old one is refused, pinning the
    change from both sides; tests marked Guard were green before the change and only
    pin that it kept a form."""

    @classmethod
    def setUpClass(cls):
        cls.parser = gc.build_parser()

    def ok(self, code):
        err = gc.check_code(self.parser, code)
        self.assertIsNone(err, err)

    def bad(self, code, needle=None):
        err = gc.check_code(self.parser, code)
        self.assertIsNotNone(err)
        if needle is not None:
            self.assertIn(needle, err)
        return err

    # Ruling 20, R4: `win` is renamed `fixed`.
    def test_text_on_fixed_layer(self):
        self.ok("proc f() { text \"PAUSE\" at (7, 8) on fixed }\n")

    def test_text_on_win_is_refused(self):
        self.bad("proc f() { text \"PAUSE\" at (7, 8) on win }\n", "unexpected `win`")

    # Ruling 20, R3: the band's name apart from what it moves.
    def test_raster_names_its_band_and_its_target(self):
        self.ok("raster road scroll.x {\n  lines 0..16: 0\n  lines 48..144: road[line]\n}\n")
        self.ok("raster water scroll.y { lines 96..144: WAVE[line] }\n")

    def test_raster_without_a_target_is_refused(self):
        self.bad("raster scx {\n  lines 0..16: 0\n}\n")

    # Ruling 20, R5: `bank` takes a named group.
    def test_map_bank_takes_a_named_group(self):
        self.ok("map l cell 8 bank world1 legend { '.': empty } \"\"\"\n.\n\"\"\"\n")
        self.ok("map l cell 8 bank auto legend { '.': empty } \"\"\"\n.\n\"\"\"\n")

    def test_map_bank_number_is_refused(self):
        self.bad("map l cell 8 bank 2 legend { '.': empty } \"\"\"\n.\n\"\"\"\n", "unexpected `2`")

    # Ruling 20, R2: `asm` bodies are tagged by target.
    def test_asm_body_is_tagged_by_target(self):
        self.ok(
            "asm proc p(t: u16 in hl) reads [tbl] {\n"
            "  model { x = tbl[0] }\n"
            "  gb \"\"\"\n  ld a, [hl]\n  \"\"\"\n"
            "}\n"
        )

    def test_asm_body_may_carry_a_body_per_target(self):
        self.ok("asm proc p() {\n  model { x = 1 }\n  gb \"\"\"\nnop\n\"\"\"\n  nes \"\"\"\nnop\n\"\"\"\n}\n")

    def test_untagged_asm_body_is_refused(self):
        self.bad("asm proc p() {\n  model { x = 1 }\n  \"\"\"\nnop\n\"\"\"\n}\n")

    # Ruling 20, R6: the sprite override takes any target name.
    def test_sprite_override_takes_any_target_name(self):
        self.ok("sprite boss 32x32 from \"b.png\" dmg \"b.dmg.png\" (idle)\n")
        self.ok("sprite boss 32x32 from \"b.png\" nes \"b.nes.png\" (idle)\n")

    # Ruling 20, R1: raw registers are reached through `use std.hw.gb.reg`.
    def test_registers_through_a_use(self):
        """Guard: green on the grammar before its ruling landed, so it pins that the
        change kept this form, not the change itself."""
        self.ok("use std.hw.gb.reg\nproc f() { reg.scx = 0 }\n")

    # Ruling 19: scene-only settings inside an actor are a diagnostic, not ignored.
    def test_scene_settings_inside_an_actor_are_refused(self):
        for setting in ("map room", "hud top 1", "messages rows 4 at row 14", "map LEVELS[k]"):
            with self.subTest(setting=setting):
                err = self.bad(f"actor A 8x8 {{\n  {setting}\n  x: u8 = 0\n}}\n", "D-SCENE-SETTING-IN-ACTOR")
                self.assertTrue(err.startswith("2:"), err)

    def test_scene_settings_inside_a_scene_still_parse(self):
        """Guard: green on the grammar before its ruling landed, so it pins that the
        change kept this form, not the change itself."""
        self.ok("scene S {\n  map room\n  hud top 1\n  messages rows 4 at row 14\n}\n")

    # Ruling 3 (G-3): bare `map` in a scene is its current map; `Level.map` outside.
    def test_bare_map_is_an_expression(self):
        self.ok("scene Level {\n  map LEVELS[k]\n  every frame { let t = grid.tile_at(map, c) }\n}\n")
        self.ok("fn level() -> map { return Level.map }\n")

    def test_asset_handles_are_storable_values(self):
        """Guard: green on the grammar before its ruling landed, so it pins that the
        change kept this form, not the change itself."""
        self.ok("var shown: map = level1\nrecord Foe { art: picture }\n")

    # Ruling 6 (G-6): `Dir?` is the one optional value type.
    def test_optional_dir(self):
        """Guard: green on the grammar before its ruling landed, so it pins that the
        change kept this form, not the change itself."""
        self.ok("fn current_dir() -> Dir? { if held.up { return Dir.up }; return none }\n")

    # Ruling 7 (G-7): `as` from bool and to an enum or table row.
    def test_as_casts_from_bool_and_to_a_row(self):
        """Guard: green on the grammar before its ruling landed, so it pins that the
        change kept this form, not the change itself."""
        self.ok("proc f() { let dx = held.right as i8 - held.left as i8; let d = k as Dir; let r = j as spells.Row }\n")

    # Ruling 5 (G-5) and ruling 2 (G-2): a single kind's bare name; record equality.
    def test_single_kind_as_a_reference_and_record_equality(self):
        """Guard: green on the grammar before its ruling landed, so it pins that the
        change kept this form, not the change itself."""
        self.ok("proc f() { if Hero.alive { grid.place(Hero, m.from) }; let same = a.cell == b.cell }\n")

    # Ruling 11 (PG-4): a loop's bound comes from the declared hitbox, so `max` takes an
    # expression the compiler evaluates per call (rulings ▸ Twelfth round 22; 03 ▸ Callables).
    def test_loop_bound_may_be_an_expression(self):
        self.ok("fn f(k: Body, r0: i16, r1: i16) -> bool {\n  var r = r0\n  while r <= r1 max span_cells(k.box_h) { r += 1 }\n  return true\n}\n")
        self.ok("fn f(n: u8) -> u8 { while n > 0 max MAX_N + 1 { n -= 1 }; return n }\n")

    # Ruling 8 (PG-1, GG-1): `tile_at` and `props_at`; `push` without `props`, returning `Pushable?`.
    def test_tile_queries_and_push_returning_the_shoved_actor(self):
        self.ok(
            "task step(h: Hero, d: Dir) {\n"
            "  let p = props_at(Level.map, 3, 4)\n"
            "  let shoved = grid.push(h, d, Level.map)\n"
            "  if tile_at(Level.map, h.cell.x, h.cell.y) == cells.target { yield }\n"
            "}\n"
        )


class AnimTiles(unittest.TestCase):
    """`animtiles NAME (f1, f2, …) (g1, g2, …) every N` (04 §7 ▸ Background tile animation,
    2026-11-08): one frame list per base, every base stepping together (rulings ▸ Twelfth
    round 26). This class pins the lists' shape and what the grammar and checker refuse."""

    @classmethod
    def setUpClass(cls):
        cls.parser = gc.build_parser()

    def test_one_frame_animates_nothing_and_is_refused(self):
        err = gc.check_code(self.parser, "animtiles still (water) every 16\n")
        self.assertIsNotNone(err)
        self.assertIn("unexpected `)`", err)

    def frame_lists(self, code):
        tree = self.parser.parse(code)
        return [[str(t) for t in lst.children] for lst in tree.find_data("animframes")]

    # Rulings ▸ Twelfth round 26: one frame list per base, every base stepping together.
    def test_one_list_is_one_base(self):
        self.assertEqual(self.frame_lists("animtiles waves (water, water2, water3) every 16\n"),
                         [["water", "water2", "water3"]])

    def test_several_lists_animate_several_bases_in_lockstep(self):
        code = "animtiles waterfall (fall_top1, fall_top2) (fall_body1, fall_body2) every 4\n"
        self.assertIsNone(gc.check_code(self.parser, code))
        self.assertEqual(self.frame_lists(code),
                         [["fall_top1", "fall_top2"], ["fall_body1", "fall_body2"]])

    def test_a_one_frame_list_in_a_group_is_refused(self):
        err = gc.check_code(self.parser, "animtiles w (a1, a2) (b1) every 4\n")
        self.assertIsNotNone(err)
        self.assertIn("unexpected `)`", err)
        self.assertTrue(err.startswith("1:25:"), err)

    def test_lists_of_unequal_length_are_refused(self):
        err = gc.check_code(self.parser, "animtiles w (a1, a2) (b1, b2, b3) every 4\n")
        self.assertIsNotNone(err)
        self.assertIn("D-ANIMTILES-UNEQUAL-LISTS", err)
        self.assertIn("2 frames", err)
        self.assertIn("3", err)
        self.assertTrue(err.startswith("1:22:"), err)


class BarePayloadPattern(unittest.TestCase):
    """A variant pattern with no sub-patterns does not match a variant with a payload (03 ▸
    Unions; rulings ▸ Thirteenth round 3). The checker sees it when the union is declared in
    the same file and the name is no other union's or enum's payload-free member. Since the
    Twenty-fifth round a variant in a pattern is written `.Heal` or `Action.Heal`; a bare
    name binds, so it is never this error."""

    UNION = "union Action { Fight(who: u8, target: u8), Fire, Heal(target: u8), Run }\n"

    @classmethod
    def setUpClass(cls):
        cls.parser = gc.build_parser()

    def program(self, arms, prefix=""):
        return (prefix + self.UNION + "fn cost(a: Action) -> u8 {\n  match a {\n"
                + "".join(f"    {arm} => {{ return 1 }}\n" for arm in arms)
                + "  }\n  return 0\n}\n")

    def test_a_bare_payload_variant_in_a_match_arm_is_refused(self):
        err = gc.check_code(self.parser, self.program([".Fight(_, _)", ".Fire", ".Heal", ".Run"]))
        self.assertIsNotNone(err)
        self.assertIn("D-PATTERN-MISSING-PAYLOAD", err)
        self.assertIn("Action.Heal", err)
        self.assertIn(".Heal(_)", err)
        self.assertTrue(err.startswith("6:5:"), err)

    def test_the_fix_writes_one_wildcard_per_payload_field(self):
        err = gc.check_code(self.parser, self.program([".Fight", ".Fire", ".Heal(_)", ".Run"]))
        self.assertIsNotNone(err)
        self.assertIn("D-PATTERN-MISSING-PAYLOAD", err)
        self.assertIn(".Fight(_, _)", err)

    def test_a_bare_payload_variant_in_if_let_is_refused(self):
        code = self.UNION + "fn cost(a: Action) -> u8 {\n  if let .Heal = a { return 5 }\n  return 0\n}\n"
        err = gc.check_code(self.parser, code)
        self.assertIsNotNone(err)
        self.assertIn("D-PATTERN-MISSING-PAYLOAD", err)
        self.assertTrue(err.startswith("3:10:"), err)

    # Review of 369552a: a multi-line union without a trailing comma keeps its TERM as
    # a child, which the check once read as a variant and crashed on.
    def test_a_multiline_union_without_a_trailing_comma_is_checked(self):
        union = "union Action {\n  Fight(target: u8),\n  Run\n}\n"
        body = ("fn cost(a: Action) -> u8 {\n  match a {\n    ARM => { return 1 }\n"
                "    .Run => { return 2 }\n  }\n  return 0\n}\n")
        self.assertIsNone(gc.check_code(self.parser, union + body.replace("ARM", ".Fight(_)")))
        err = gc.check_code(self.parser, union + body.replace("ARM", ".Fight"))
        self.assertIsNotNone(err)
        self.assertIn("D-PATTERN-MISSING-PAYLOAD", err)

    def test_a_qualified_bare_payload_variant_is_refused(self):
        err = gc.check_code(self.parser, self.program(
            ["Action.Fight(_, _)", "Action.Fire", "Action.Heal", "Action.Run"]))
        self.assertIsNotNone(err)
        self.assertIn("D-PATTERN-MISSING-PAYLOAD", err)
        self.assertIn("Action.Heal(_)", err)
        self.assertTrue(err.startswith("6:5:"), err)

    def test_payload_variants_of_unequal_arity_in_two_unions_get_no_fix_text(self):
        code = ("union A { Hit(d: u8), Miss }\nunion B { Hit(d: u8, e: u8), Dodge }\n"
                "fn f(a: A) -> u8 {\n  match a {\n    .Hit => { return 1 }\n"
                "    .Miss => { return 2 }\n  }\n  return 0\n}\n")
        err = gc.check_code(self.parser, code)
        self.assertIsNotNone(err)
        self.assertIn("D-PATTERN-MISSING-PAYLOAD", err)
        self.assertNotIn("Hit(_", err)
        self.assertIn("A.Hit", err)
        self.assertIn("B.Hit", err)

    def test_a_bare_name_binds_and_is_never_this_error(self):
        """Twenty-fifth round 1: `Heal` alone in a pattern is a binder named Heal."""
        self.assertIsNone(gc.check_code(self.parser, self.program(["Heal"])))
        code = self.UNION + "fn cost(a: Action) -> u8 {\n  let Heal = 3\n  return Heal\n}\n"
        self.assertIsNone(gc.check_code(self.parser, code))

    # Guard, green before the check existed: the spellings the ruling keeps, and a
    # name the file also declares payload-free elsewhere (the checker cannot tell
    # which union the match is on without types, so it stays silent).
    def test_payload_patterns_and_ambiguous_names_still_pass(self):
        self.assertIsNone(gc.check_code(self.parser,
                                        self.program([".Fight(who, _)", ".Fire", ".Heal(_)", ".Run"])))
        self.assertIsNone(gc.check_code(self.parser, self.program(
            [".Fight(_, _)", ".Fire", ".Heal", ".Run"], prefix="enum Spell { Heal, Bolt }\n")))


class FourteenthRound(unittest.TestCase):
    """Surface changes from rulings ▸ Fourteenth round 1 (2026-11-09; S6 design gaps 5
    and 8) and the grammar review's ruling-free gaps (08's principle "nothing parsed is
    ignored"; sixth-session handoff ▸ The review's design gaps). Tests marked Guard were
    green before the change and only pin that it kept a form."""

    @classmethod
    def setUpClass(cls):
        cls.parser = gc.build_parser()

    def ok(self, code):
        err = gc.check_code(self.parser, code)
        self.assertIsNone(err, err)

    def bad(self, code, needle=None, at=None):
        err = gc.check_code(self.parser, code)
        self.assertIsNotNone(err)
        if needle is not None:
            self.assertIn(needle, err)
        if at is not None:
            self.assertTrue(err.startswith(at), err)
        return err

    # S6 gap 5: a spawn may be the scrutinee of `if let`, the Swift idiom.
    def test_if_let_narrows_a_spawn(self):
        self.ok("scene S {\n  if let k = spawn K in ks { k.hp = 1 } else { goto Title }\n}\n")
        self.ok("proc f() {\n  if let s = spawn Slime(pos: (8, 16)) in slimes {\n    s.hp = 2\n  }\n}\n")
        self.ok("proc f() { if let b = spawn Ball { b.vx = 1 } }\n")

    def test_spawn_is_still_not_a_sub_expression_of_if_let(self):
        """Guard: green before the change; spawn stays a whole right-hand side."""
        self.bad("proc f() { if let k = 1 + spawn K { } }\n")
        self.bad("proc f() { if spawn K { } }\n")

    # S6 gap 8 and R24's fallback: `hud` and `messages` are reserved.
    def test_hud_and_messages_as_declared_names_are_refused(self):
        for code in ("var hud: u8 = 0\n", "proc hud() { }\n", "proc f() { let messages = 1 }\n",
                     "record R { messages: u8 }\n"):
            with self.subTest(code=code):
                self.bad(code, "D-RESERVED-NAME")

    def test_a_call_named_hud_in_a_scene_body_is_refused_by_name(self):
        # Where a scene declaration may start, `hud` lexes as the keyword, so the
        # refusal must still name the word, not the `(` after it.
        err = self.bad("scene S {\n  hud()\n}\n", "D-RESERVED-NAME", at="2:3:")
        self.assertIn("`hud`", err)

    def test_a_field_named_messages_in_an_actor_is_refused_by_name(self):
        err = self.bad("actor A 8x8 {\n  messages: u8 = 0\n}\n", "D-RESERVED-NAME", at="2:3:")
        self.assertIn("`messages`", err)

    def test_a_bare_hud_on_its_own_line_is_refused_by_name(self):
        self.bad("scene S {\n  hud\n  x = 1\n}\n", "D-RESERVED-NAME", at="2:3:")
        self.bad("scene S {\n  messages = 3\n}\n", "D-RESERVED-NAME", at="2:3:")

    def test_the_newline_rule_refuses_hud_as_an_identifier(self):
        for word in ("hud", "messages"):
            with self.subTest(word=word):
                with self.assertRaises(gc.ReservedWordError):
                    list(gc.terminate(toks(("IDENT", word))))

    def test_a_screen_test_still_masks_the_hud(self):
        # 07 ▸ ldh test: `screen "file.png" masking sprites|hud|edits`; `hud` there names
        # the HUD region, the scroller's X2 (spikes/s4/scroller.ldh).
        self.ok("test X2 \"end\" in Level {\n  screen \"x2.png\" masking sprites, hud\n  screen \"y.png\" masking hud\n}\n")

    def test_every_reserved_name_carries_a_code(self):
        self.bad("var loop: u8 = 1\n", "D-RESERVED-NAME")
        self.bad("const SPEED: fx = 1.5\n", "D-CONST-SPELLING")

    def test_else_on_a_new_line_is_not_called_a_name(self):
        # spikes/s6/errors/09.ldh: a reserved word at a statement start is not always a
        # name; `else` after a `}` line is D-ELSE-ON-NEW-LINE (02 ▸ Error recovery).
        # (`finally` is contextual, so on its own line it is a name and fails later.)
        for word in ("else", "with"):
            with self.subTest(word=word):
                err = self.bad(f"proc f() {{\n  if a {{ x = 1 }}\n  {word} {{ x = 2 }}\n}}\n",
                               "D-ELSE-ON-NEW-LINE", at="3:3:")
                self.assertNotIn("D-RESERVED-NAME", err)

    # The review's gaps: input that parsed and was silently ignored.
    def test_an_asm_body_tagged_twice_for_one_target_is_refused(self):
        err = self.bad("asm proc p() {\n  model { x = 1 }\n  gb \"\"\"\nnop\n\"\"\"\n  gb \"\"\"\nnop\n\"\"\"\n}\n",
                       "D-ASM-TARGET-TWICE", at="6:3:")
        self.assertIn("gb", err)

    def test_a_sprite_override_named_twice_for_one_target_is_refused(self):
        err = self.bad("sprite s 8x8 from \"a.png\" dmg \"a.png\" dmg \"b.png\" (idle)\n",
                       "D-SPRITE-TARGET-TWICE", at="1:39:")
        self.assertIn("dmg", err)

    def test_bare_map_outside_a_scene_is_refused(self):
        for code, at in (("fn f() -> map { return map }\n", "1:24:"),
                         ("let m = map\n", "1:9:"),
                         ("actor A 8x8 {\n  every frame { let t = tile_at(map, 1, 2) }\n}\n", "2:33:")):
            with self.subTest(code=code):
                self.bad(code, "D-MAP-OUTSIDE-SCENE", at=at)

    def test_bare_map_inside_a_scene_and_named_maps_outside_still_parse(self):
        """Guard: green before the check; pins what it must not refuse."""
        self.ok("scene Level {\n  map LEVELS[k]\n  every frame { let t = tile_at(map, 1, 2) }\n}\n"
                "fn level() -> map { return Level.map }\nvar shown: map = level1\n")

    # Review nit: `animtiles` lists may wrap across lines.
    def test_animtiles_lists_wrap_across_lines(self):
        code = ("animtiles waterfall (fall_top1, fall_top2)\n"
                "  (fall_body1, fall_body2)\n"
                "  every 4\n"
                "animtiles waves (water, water2) every 16\n")
        self.ok(code)
        tree = self.parser.parse(code)
        self.assertEqual([[str(t) for t in lst.children] for lst in tree.find_data("animframes")],
                         [["fall_top1", "fall_top2"], ["fall_body1", "fall_body2"], ["water", "water2"]])

    def test_wrapped_animtiles_lists_of_unequal_length_are_still_refused(self):
        self.bad("animtiles w (a1, a2)\n  (b1, b2, b3) every 4\n", "D-ANIMTILES-UNEQUAL-LISTS", at="2:3:")


class Cli(unittest.TestCase):
    """main() counts blocks, prints the summary and sets the exit code."""

    def run_main(self, text, suffix=".md"):
        import contextlib
        import io
        import tempfile

        with tempfile.TemporaryDirectory() as d:
            path = os.path.join(d, "t" + suffix)
            with open(path, "w", encoding="utf-8") as f:
                f.write(text)
            out, err = io.StringIO(), io.StringIO()
            with contextlib.redirect_stdout(out), contextlib.redirect_stderr(err):
                rc = gc.main([path])
        return rc, out.getvalue(), err.getvalue()

    def test_one_good_and_one_bad_block_exit_1_and_count_one_failure(self):
        rc, out, _ = self.run_main("```ldh\nlet A: u8 = 1\n```\n\n```ldh\nlet = =\n```\n")
        self.assertEqual(rc, 1)
        self.assertIn("blocks: 2", out)
        self.assertIn("parsed: 1", out)
        self.assertIn("failed: 1", out)

    def test_all_good_blocks_exit_0(self):
        rc, out, _ = self.run_main("```ldh\nlet A: u8 = 1\n```\n")
        self.assertEqual(rc, 0)
        self.assertIn("failed: 0", out)

    def test_a_malformed_ldh_fence_warns_on_stderr_and_does_not_fail(self):
        for opener in ("~~~ldh", "````ldh", "```ldh title"):
            with self.subTest(opener=opener):
                rc, out, err = self.run_main(f"{opener}\nlet A: u8 = 1\n```\n")
                self.assertEqual(rc, 0)
                self.assertIn("warning", err)
                self.assertIn("1:", err)

    def test_the_design_and_the_s4_corpus_all_parse(self):
        import contextlib
        import io

        corpus = sorted(glob.glob(os.path.join(gc.REPO, "spikes", "s4", "*.ldh")))
        self.assertTrue(corpus, "spikes/s4/*.ldh not found")
        out = io.StringIO()
        with contextlib.redirect_stdout(out):
            rc = gc.main(gc.DEFAULT_PATHS + corpus)
        self.assertEqual(rc, 0, out.getvalue())
        self.assertIn("failed: 0", out.getvalue())



class CallablePlacement(unittest.TestCase):
    """A `fn`, `proc` or `task` declared inside an owner or a body is a placement error,
    D-CALLABLE-NOT-TOP-LEVEL, not D-RESERVED-NAME (leaf umO2Wx; S6 re-run finding ▸ What
    the checker caught: Haiku's `task die(...)` inside actor Hopper). Tests marked Guard
    were green before the change and only pin what it must not alter."""

    @classmethod
    def setUpClass(cls):
        cls.parser = gc.build_parser()

    def bad(self, code, needle, at):
        err = gc.check_code(self.parser, code)
        self.assertIsNotNone(err)
        self.assertIn(needle, err)
        self.assertTrue(err.startswith(at), err)
        return err

    def test_a_task_inside_an_actor_is_a_placement_error(self):
        err = self.bad("actor Hopper 8x8 {\n  task die(n: u8) {\n    wait 1\n  }\n}\n",
                       "D-CALLABLE-NOT-TOP-LEVEL", at="2:3:")
        self.assertNotIn("D-RESERVED-NAME", err)
        self.assertIn("task die", err)

    def test_fn_and_proc_inside_a_scene_are_placement_errors(self):
        for code in ("scene S {\n  proc reset() { }\n}\n",
                     "scene S {\n  fn half(x: u8) -> u8 { return x / 2 }\n}\n"):
            with self.subTest(code=code):
                self.bad(code, "D-CALLABLE-NOT-TOP-LEVEL", at="2:3:")

    def test_a_proc_inside_a_proc_body_is_a_placement_error(self):
        self.bad("proc f() {\n  proc g() { }\n}\n", "D-CALLABLE-NOT-TOP-LEVEL", at="2:3:")

    def test_the_word_as_a_name_is_still_a_reserved_name(self):
        """Guard: `task` followed by anything but a name is a name, not a declaration."""
        for code in ("actor A 8x8 {\n  task: u8 = 0\n}\n", "scene S {\n  task = 3\n}\n",
                     "proc f() {\n  proc()\n}\n"):
            with self.subTest(code=code):
                self.bad(code, "D-RESERVED-NAME", at="2:3:")

    def test_top_level_callables_still_parse(self):
        """Guard."""
        self.assertIsNone(gc.check_code(
            self.parser, "fn half(x: u8) -> u8 { return x / 2 }\nproc p() { }\ntask t() { wait 1 }\n"))


class ReviewFindings(unittest.TestCase):
    """The 2026-11-09 code review of 3c0ff92 and 9b40be7: a message naming a parse
    tree, a placement error missed for a contextual-keyword name, and a malformed
    scene declaration called a name."""

    @classmethod
    def setUpClass(cls):
        cls.parser = gc.build_parser()

    def err(self, code):
        e = gc.check_code(self.parser, code)
        self.assertIsNotNone(e)
        return e

    def test_asm_target_twice_names_the_asm(self):
        e = self.err("asm proc p() {\n  model { x = 1 }\n  gb \"\"\"\nnop\n\"\"\"\n  gb \"\"\"\nnop\n\"\"\"\n}\n")
        self.assertIn("asm p has two gb bodies", e)

    def test_a_callable_named_by_a_contextual_keyword_is_still_misplaced(self):
        for code in ("scene S {\n  fn anim() { }\n}\n", "scene S {\n  proc allow() { }\n}\n",
                     "test T \"t\" in S {\n  fn set() { }\n}\n"):
            with self.subTest(code=code):
                e = self.err(code)
                self.assertIn("D-CALLABLE-NOT-TOP-LEVEL", e)
                self.assertTrue(e.startswith("2:3:"), e)

    def test_a_malformed_hud_declaration_is_not_called_a_name(self):
        for code in ("scene S {\n  hud left 1\n}\n", "scene S {\n  messages row 4\n}\n"):
            with self.subTest(code=code):
                self.assertNotIn("D-RESERVED-NAME", self.err(code))


class Fonts(unittest.TestCase):
    """The language side of fonts (rulings ▸ Seventeenth round 1 and Twenty-first round
    1-2; leaf vSBc4M): a font is declared fixed or variable from a `.yaff` file, strings
    take `\\u{…}` and `\\g{…}` escapes, and `say` and `text` take a speed clause. Tests
    marked Guard were green before the change and only pin that it kept a form."""

    @classmethod
    def setUpClass(cls):
        cls.parser = gc.build_parser()

    def ok(self, code):
        err = gc.check_code(self.parser, code)
        self.assertIsNone(err, err)

    def bad(self, code):
        self.assertIsNotNone(gc.check_code(self.parser, code), code)

    def test_a_font_is_declared_fixed_or_variable(self):
        self.ok("font talk variable from \"assets/fonts/talk.yaff\"\n")
        self.ok("font digits fixed from \"assets/fonts/digits.yaff\"\n")

    def test_a_font_file_is_optional_by_convention(self):
        self.ok("font talk variable\nfont hudfont fixed\n")

    def test_a_font_without_fixed_or_variable_does_not_parse(self):
        for code in ("font talk from \"talk.png\"\n", "font talk\n", "font talk wide\n"):
            with self.subTest(code=code):
                self.bad(code)

    def test_variable_and_speed_stay_usable_as_names(self):
        """Guard: they become contextual keywords, never reserved."""
        self.ok("var speed: u8 = 2\nvar variable: u8 = 0\nproc p() { speed = variable + 1 }\n")

    def test_say_takes_a_speed_clause(self):
        self.ok("scene S {\n  await say \"Hello\" speed 2\n  await say \"Hi\" speed max\n"
                "  await say msg speed text_speed\n}\n")

    def test_text_takes_a_speed_clause_after_its_layer(self):
        self.ok("scene S {\n  text \"Hi\" at (1, 2) speed 3\n  text \"Hi\" at (1, 2) on fixed speed max\n}\n")

    def test_text_and_the_message_box_name_their_font(self):
        self.ok("scene S {\n  messages rows 4 at row 14 font talk\n"
                "  text \"Hi\" at (1, 2) font talk\n  text \"Hi\" at (1, 2) on fixed font talk speed 2\n}\n")

    def test_the_font_clause_comes_before_speed(self):
        """Guard: refused before the clause existed; pins one order after it."""
        self.bad("scene S {\n  text \"Hi\" at (1, 2) speed 2 font talk\n}\n")

    def test_a_speed_clause_needs_a_value(self):
        """Guard: refused before the clause existed, and still refused with it."""
        self.bad("scene S {\n  await say \"Hello\" speed\n}\n")

    def test_say_without_a_speed_still_parses(self):
        """Guard."""
        self.ok("scene S {\n  await say \"Hello\"\n  text \"Hi\" at (1, 2) on bg\n}\n")

    def test_strings_take_code_point_and_named_glyph_escapes(self):
        self.ok("let A: text = \"\\u{2665} \\u{E9} \\u{10FFFF}\"\n")
        self.ok("let B: text = \"Press \\g{btn_a} or \\g{Heart2}\"\n")

    def test_the_older_escapes_still_lex(self):
        """Guard."""
        self.ok("let C: text = \"say \\\"hi\\\" \\\\ then\\n{score}\"\n")

    def test_an_unknown_or_malformed_escape_does_not_lex(self):
        for body in ("\\q", "\\t", "\\u2665", "\\u{}", "\\u{1234567}", "\\u{zz}",
                     "\\g{}", "\\g{btn a}", "\\g{9lives}", "\\gheart"):
            with self.subTest(body=body):
                self.bad(f"let D: text = \"{body}\"\n")



class TwentyThirdRound(unittest.TestCase):
    """Rulings ▸ Twenty-third round (2026-11-09; leaf SILAmL): keywords match whole
    words, a contextual keyword where its statement could begin is not a name (and the
    checker says so, D-KEYWORD-AS-NAME), `held.` takes a button name, `start` included,
    and a plain parse error is D-SYNTAX. Tests marked Guard were green before the change
    and only pin what it must not alter."""

    @classmethod
    def setUpClass(cls):
        cls.parser = gc.build_parser()

    def ok(self, code):
        err = gc.check_code(self.parser, code)
        self.assertIsNone(err, err)

    def bad(self, code, needle, at=None):
        err = gc.check_code(self.parser, code)
        self.assertIsNotNone(err, code)
        self.assertIn(needle, err)
        if at is not None:
            self.assertTrue(err.startswith(at), err)
        return err

    # Ruling 1: a keyword is a whole word, so a longer word is never split after it.
    def test_a_word_that_begins_with_a_keyword_is_not_split(self):
        for code in ("variable: u8 = 0\n", "gameboy { target: dmg }\n", "letx = 1\n",
                     "fnf() { }\n"):
            with self.subTest(code=code):
                self.bad(code, "D-SYNTAX", at="1:1:")

    def test_names_that_begin_with_keywords_still_parse(self):
        """Guard."""
        self.ok("var variable: u8 = 0\nvar gameboy: u8 = 0\nproc f() {\n  anim walking\n"
                "  letter = variable + gameboy\n  wait pressed_count\n}\n")

    # Ruling 2: where its statement could begin, a contextual keyword is the keyword,
    # and using it as a name there is named.
    def test_a_contextual_keyword_as_a_variable_at_a_statement_start_is_named(self):
        err = self.bad("proc f() {\n  anim = 3\n}\n", "D-KEYWORD-AS-NAME", at="2:3:")
        self.assertIn("anim starts an anim statement here", err)
        err = self.bad("scene S {\n  allow += 1\n}\n", "D-KEYWORD-AS-NAME", at="2:3:")
        self.assertIn("rename the variable", err)

    def test_assigning_anim_points_at_the_anim_statement(self):
        # `anim` is also every actor's own field (01 ▸ Actor body), set with `anim run`.
        err = self.bad("actor A 8x8 {\n  every frame { anim = hero.run }\n}\n", "D-KEYWORD-AS-NAME",
                       at="2:17:")
        self.assertIn("write anim NAME, without =", err)

    def test_a_contextual_keyword_called_after_await_is_named(self):
        err = self.bad("proc f() {\n  await fade(x)\n}\n", "D-KEYWORD-AS-NAME", at="2:9:")
        self.assertIn("rename the task", err)
        self.bad("proc f() {\n  let r = await dialog.show()\n}\n", "D-KEYWORD-AS-NAME", at="2:17:")
        # The keyword reading wins even where the rest parses: a dialog showing (1).
        self.ok("proc f() {\n  await dialog(1)\n}\n")

    def test_a_contextual_keyword_as_a_field_or_a_call_is_named(self):
        err = self.bad("actor A 8x8 {\n  anim: u8 = 0\n}\n", "D-KEYWORD-AS-NAME", at="2:3:")
        self.assertIn("rename the field", err)
        err = self.bad("scene S {\n  anim(2)\n}\n", "D-KEYWORD-AS-NAME", at="2:3:")
        self.assertIn("rename the proc", err)

    def test_a_test_statement_word_as_a_name_in_a_test_is_named(self):
        for word in ("hold", "tick", "set", "expect", "screen", "power_cycle"):
            with self.subTest(word=word):
                self.bad(f"test T \"t\" {{\n  {word} = 2\n}}\n", "D-KEYWORD-AS-NAME", at="2:3:")

    def test_a_button_wait_word_as_a_name_is_named(self):
        self.bad("proc f() {\n  wait press + 1\n}\n", "D-KEYWORD-AS-NAME", at="2:8:")

    def test_a_malformed_statement_is_not_called_a_name(self):
        """Guard: a word or number after the keyword means the statement went wrong."""
        for code in ("proc f() {\n  anim 3\n}\n", "proc f() {\n  allow tears { }\n}\n",
                     "proc f() {\n  await fade sideways 8\n}\n", "proc f() {\n  wait press x\n}\n"):
            with self.subTest(code=code):
                self.assertNotIn("D-KEYWORD-AS-NAME", self.bad(code, "D-SYNTAX"))

    def test_contextual_keywords_stay_names_elsewhere(self):
        """Guard: only where the statement could begin is the word the keyword."""
        self.ok("proc f() {\n  let anim = 3\n  x = anim + allow\n  hold = fade(dialog)\n"
                "  await step(anim)\n}\n")
        self.ok("proc f() {\n  anim walk\n  anim none\n  allow tear { }\n  await fade in 8\n"
                "  wait press a\n}\ntest T \"t\" {\n  tick (3)\n  power_cycle\n}\n")

    # Ruling 3: after a button set, the grammar takes a button name, `start` included.
    def test_a_button_set_takes_start(self):
        self.ok("proc f() {\n  if held.start { x = 1 }\n  let p = pressed.start || released.start\n"
                "  let a = held.a && pressed.select\n}\n")

    def test_start_after_anything_else_is_still_a_reserved_name(self):
        """Guard: every `.start` was refused before the change."""
        for code, at in (("proc f() {\n  let y = x.start\n}\n", "2:13:"),
                         ("proc f() {\n  let y = self.held.start\n}\n", "2:21:"),
                         ("proc f() {\n  held.start = true\n}\n", "2:8:")):
            with self.subTest(code=code):
                self.bad(code, "D-RESERVED-NAME", at=at)

    def test_start_after_a_parenthesized_button_set_is_a_reserved_name(self):
        # Only the bare name counts, as ldh-syntax reads it: the parentheses make an expression.
        self.bad("proc f() {\n  let y = (held).start\n}\n", "D-RESERVED-NAME", at="2:18:")

    def test_a_field_named_start_is_still_a_reserved_name(self):
        """Guard: Ben, 2026-11-09: inside an actor `start = 3` would read confusingly."""
        self.bad("actor A 8x8 {\n  start: u8 = 0\n}\n", "D-RESERVED-NAME", at="2:3:")

    # Ruling 4: a plain parse error is D-SYNTAX, `unexpected X; expected Y`.
    def test_a_plain_parse_error_is_d_syntax(self):
        err = self.bad("proc f() {\n  x = = 1\n}\n", "D-SYNTAX", at="2:7:")
        self.assertIn("unexpected `=`; expected", err)

    def test_text_that_does_not_lex_is_d_syntax(self):
        self.bad("let x = 1 $ 2\n", "D-SYNTAX: unexpected `$`", at="1:11:")

    def test_input_that_ends_too_soon_is_d_syntax(self):
        # At the end of the input, as ldh-syntax gives: past the last character.
        err = self.bad("proc f() {\n", "D-SYNTAX", at="2:1:")
        self.assertIn("unexpected end of input", str.__str__(err))


class SecondReview(unittest.TestCase):
    """The 2026-11-09 review of 2b6a206 and be52467 (leaf df9DaY): where a reserved word
    stands decides whether it is a name, a `.start` error is reported in source order,
    and an error at the end of the input is positioned there. Each expected code and
    position is ldh-syntax's. Tests marked Guard were green before the change."""

    @classmethod
    def setUpClass(cls):
        cls.parser = gc.build_parser()

    def at(self, code, want):
        """`want` is `L:C: CODE` and maybe `: wording`. Position and code are asserted
        so that freeze_fixtures records them; the wording only on a plain copy, since
        it is the Lark checker's own and not normative."""
        err = gc.check_code(self.parser, code)
        self.assertIsNotNone(err, code)
        position, _, rest = want.partition(" ")
        self.assertTrue(err.startswith(position), err)
        self.assertIn(rest.split(":")[0], err)
        self.assertTrue(str.__str__(err).startswith(want), err)
        return err

    def test_a_reserved_word_where_no_name_can_stand_is_d_syntax(self):
        for code, want in (("proc f() {\n  wait press if\n}\n", "2:14: D-SYNTAX: unexpected `if`"),
                           ("proc f() {\n  await fade start\n}\n", "2:14: D-SYNTAX: unexpected `start`"),
                           ("proc f() {\n  await fade if\n}\n", "2:14: D-SYNTAX"),
                           ("proc f() let\n", "1:10: D-SYNTAX: unexpected `let`"),
                           ("let x = 1 let\n", "1:11: D-SYNTAX"),
                           ("proc f() {\n  x = 1 await\n}\n", "2:9: D-SYNTAX"),
                           ("proc f() {\n  if x await { }\n}\n", "2:8: D-SYNTAX")):
            with self.subTest(code=code):
                self.at(code, want)

    def test_a_reserved_word_where_a_name_can_stand_is_still_a_reserved_name(self):
        """Guard."""
        for code, want in (("var loop: u8 = 0\n", "1:5: D-RESERVED-NAME"),
                           ("proc f() {\n  let x = loop + 1\n}\n", "2:11: D-RESERVED-NAME"),
                           ("proc f() {\n  x = loop\n}\n", "2:7: D-RESERVED-NAME"),
                           ("proc f(match: u8) { }\n", "1:8: D-RESERVED-NAME"),
                           ("actor A 8x8 {\n  task: u8 = 0\n}\n", "2:3: D-RESERVED-NAME"),
                           ("const X = 1\n", "1:1: D-CONST-SPELLING"),
                           ("proc f() {\n  if x { }\n  else { }\n}\n", "3:3: D-ELSE-ON-NEW-LINE")):
            with self.subTest(code=code):
                self.at(code, want)

    def test_start_is_reported_before_a_later_syntax_error(self):
        self.at("proc f() {\n  x = a.start\n  let = 1\n}\n", "2:9: D-RESERVED-NAME")

    def test_end_of_input_is_positioned_at_the_end(self):
        for code, want in (("proc f() {\n  x = 1\n", "3:1:"), ("proc f() {\n  x = 1", "2:8:"),
                           ("let x =\n", "2:1:"), ("let x = 1 +", "1:12:"),
                           ("proc f() {\n  x = 1\n\n\n", "5:1:"), ('test t "x" {\n  power_cycle\n;', "3:2:")):
            with self.subTest(code=code):
                self.at(code, want + " D-SYNTAX: unexpected end of input")

    def test_fn_in_a_raster_body_is_not_top_level(self):
        """Guard: 08 ▸ D-CALLABLE-NOT-TOP-LEVEL: wherever fn, proc or task and a name start a member."""
        self.at("raster r scroll.x {\n  lines 0..16: 0\n  fn x() { }\n}\n", "3:3: D-CALLABLE-NOT-TOP-LEVEL")

    def test_a_number_after_hud_is_a_malformed_declaration(self):
        """Guard."""
        self.at("scene S {\n  hud 2\n}\n", "2:7: D-SYNTAX")
        self.at("scene S {\n  messages 4\n}\n", "2:12: D-SYNTAX")


class TwentyFifthRound(unittest.TestCase):
    """Rulings ▸ Twenty-fifth round 1: an enum member or union variant is written `.name`
    where the type comes from context, or `Type.name` anywhere, in an expression and in a
    pattern; a bare name in a pattern always binds. `is` takes a variant the same two ways
    (open question 35, provisional)."""

    UNION = "union Action { Fight(target: u8), Fire, Heal(target: u8), Run }\n"

    @classmethod
    def setUpClass(cls):
        cls.parser = gc.build_parser()

    def ok(self, code):
        self.assertIsNone(gc.check_code(self.parser, code), code)

    def bad(self, code, want):
        err = gc.check_code(self.parser, code)
        self.assertIsNotNone(err, code)
        self.assertIn(want, err)
        return err

    def test_a_leading_dot_member_is_an_expression(self):
        self.ok("proc f(d: Dir) {\n  let e: Dir = .down\n  face(.up)\n  if d == .left { turn(to: .right) }\n}\n")

    def test_a_leading_dot_variant_takes_a_payload(self):
        self.ok(self.UNION + "proc f() {\n  let a: Action = .Fight(target: 1)\n"
                "  let b = Action.Heal(target: 2)\n}\n")

    def test_a_leading_dot_pattern_names_a_member_or_variant(self):
        self.ok(self.UNION + "fn cost(a: Action) -> u8 {\n  match a {\n    .Fight(t) => { return t }\n"
                "    .Fire => { return 1 }\n    Action.Heal(_) => { return 2 }\n    .Run => { return 3 }\n"
                "  }\n  return 0\n}\n")

    def test_a_leading_dot_pattern_nests_and_stands_in_if_let(self):
        self.ok("union O { wrap(e: E), nothing }\nenum E { fire, ice }\nfn f(o: O) -> u8 {\n"
                "  if let .wrap(e) = o { return 1 }\n  match o {\n    .wrap(.fire) => { return 2 }\n"
                "    _ => { return 3 }\n  }\n  return 0\n}\n")

    def test_a_fixed_point_literal_with_a_leading_dot_is_still_a_number(self):
        """Guard: `.25` lexes as one number, never a dot and a name."""
        self.ok("let X: fx = .25\n")

    def test_is_takes_a_dotted_or_qualified_variant(self):
        self.ok(self.UNION + "fn f(a: Action) -> bool {\n  return a is .Fire || a is Action.Run\n}\n")

    def test_a_leading_dot_member_stands_after_an_opening_bracket(self):
        self.ok("let L: Dir[2] = [.up, .down]\nproc f() {\n  g((.up), .left)\n}\n")

    def test_a_dot_after_a_space_is_not_a_field_access(self):
        """Open question 36: a `.` that touches no operand before it starts an implicit
        member, so `b .c` is a name followed by a member, which does not parse."""
        self.bad("proc f() {\n  let a = b .c\n}\n", "D-SYNTAX")

    def test_is_with_a_bare_name_is_refused(self):
        """D-BARE-MEMBER since the ruling on open question 35 (Twenty-eighth round 1); it was
        D-SYNTAX at the token after the name. test_ldh_grammar_twenty_eighth pins the rest."""
        self.bad(self.UNION + "fn f(a: Action) -> bool {\n  return a is Fire\n}\n", "D-BARE-MEMBER")

    def test_a_dot_with_no_name_is_refused(self):
        """Guard."""
        self.bad("proc f() {\n  let d: Dir = .\n}\n", "D-SYNTAX")

    def test_a_leading_dot_cannot_start_a_statement(self):
        """Guard: a statement is never an expression, so `.down` alone does not parse."""
        self.bad("proc f() {\n  .down\n}\n", "D-SYNTAX")


class TemplateHoles(unittest.TestCase):
    """Each hole of a string literal standing as an expression is an expression, with an
    optional format (rulings ▸ Forty-second round 5, open question 133; 02 ▸ Literals).
    ldh-syntax parses holes into the tree; these cases, frozen into fixtures/, hold it to
    the same verdicts and positions. Tests marked Guard were green before the change."""

    @classmethod
    def setUpClass(cls):
        cls.parser = gc.build_parser()

    def ok(self, code):
        err = gc.check_code(self.parser, code)
        self.assertIsNone(err, err)

    def bad(self, code, needle, at):
        err = gc.check_code(self.parser, code)
        self.assertIsNotNone(err, code)
        self.assertIn(needle, err)
        self.assertTrue(err.startswith(at), err)
        return err

    def test_a_hole_holds_any_expression_and_a_format(self):
        self.ok("proc f() {\n  text \"hp {a.b:3} of {max_hp}!\" at (0, 0)\n}\n")
        self.ok("let A = \"{a == .Idle} {foes[t].name} {f(x, y: 2) + 1} {if a { 1 } else { 2 }} {n as u8}\"\n")
        self.ok("let A = \"{n} {n:3} {n:03} {n:+} {x:fx} { a + 1 }\"\n")

    def test_a_format_starts_at_the_first_colon_outside_brackets(self):
        self.ok("let A = \"{f(x: 1):3} {[for i in 0..2: i][0]:2}\"\n")

    def test_escapes_are_read_before_holes(self):
        """Guard."""
        self.ok("let T = \"a\\n{b}\\u{7B}c\\\\\"\n")

    def test_a_string_that_is_no_expression_has_no_holes(self):
        """Guard: an asset's file, a test's name, a pattern and a table cell are no templates."""
        self.ok("sprite hero 8x8 from \"a{b}.png\" (idle)\n")
        self.ok("test t \"x {y\" {\n  tick 1\n}\n")
        self.ok("fn f(s: text) -> u8 {\n  match s {\n    \"{a}\" => 1,\n    _ => 0\n  }\n  return 0\n}\n")
        self.ok("record R { s: text }\ntable T: R (s) {\n  A: \"{n\"\n}\n")

    def test_an_empty_hole_wants_an_expression_at_its_close(self):
        self.bad("let A = \"ab {} c\"\n", "D-SYNTAX", at="1:14:")

    def test_junk_after_a_holes_expression_is_an_error_where_it_starts(self):
        self.bad("let A = \"{a b}\"\n", "D-SYNTAX", at="1:13:")

    def test_a_bad_expression_in_a_hole_is_an_error_inside_the_string(self):
        self.bad("proc f() {\n  await say \"é{a +}\"\n}\n", "D-SYNTAX", at="2:19:")

    def test_an_unclosed_hole_is_an_error_at_its_brace(self):
        self.bad("proc f() {\n  await say \"hp {a\"\n}\n", "D-SYNTAX", at="2:17:")

    def test_a_brace_closing_no_hole_is_an_error(self):
        self.bad("let A = \"a } b\"\n", "D-SYNTAX", at="1:12:")
        self.bad("let A = \"{a}}\"\n", "D-SYNTAX", at="1:13:")

    def test_a_doubled_brace_is_not_a_literal_brace(self):
        self.bad("let A = \"{{a}}\"\n", "D-SYNTAX", at="1:11:")

    def test_an_empty_or_malformed_format_is_an_error(self):
        self.bad("let A = \"{n:}\"\n", "D-SYNTAX", at="1:13:")
        self.bad("let A = \"{n:3 x}\"\n", "D-SYNTAX", at="1:14:")
        self.bad("let A = \"{n:0.5}\"\n", "D-SYNTAX", at="1:14:")

    def test_text_that_lexes_nowhere_in_a_hole_is_an_error_there(self):
        self.bad("let A = \"{a ü}\"\n", "D-SYNTAX", at="1:13:")
        self.bad("let A = \"{a; b}\"\n", "D-SYNTAX", at="1:12:")
        self.bad("let A = \"{b;}\"\n", "D-SYNTAX", at="1:12:")

    def test_a_hole_names_reserved_words_and_spellings_as_elsewhere(self):
        self.bad("let A = \"{let}\"\n", "D-RESERVED-NAME", at="1:11:")
        self.bad("let A = \"{0...3}\"\n", "D-RANGE-SPELLING", at="1:12:")

    def test_holes_in_a_later_string_are_checked_too(self):
        self.bad("let A = \"{a}\"\nlet B = \"{b c}\"\n", "D-SYNTAX", at="2:13:")


class BraceEscapes(unittest.TestCase):
    """`\\{` and `\\}` are escapes for a literal brace in any string, beside `\\u{7B}` and
    `\\u{7D}` (rulings ▸ Forty-third round 7, open question 140; 02 ▸ Literals). Escapes are
    read before holes, so an escaped brace never opens or closes a hole, inside a hole's
    text included. crates/ldh-syntax/tests/brace_escapes.rs holds the Rust parser to the
    same verdicts and positions."""

    @classmethod
    def setUpClass(cls):
        cls.parser = gc.build_parser()

    def ok(self, code):
        err = gc.check_code(self.parser, code)
        self.assertIsNone(err, err)

    def bad(self, code, at):
        err = gc.check_code(self.parser, code)
        self.assertIsNotNone(err, code)
        self.assertIn("D-SYNTAX", err)
        self.assertTrue(err.startswith(at), err)
        return err

    def test_a_string_takes_the_brace_escapes(self):
        self.ok("let A = \"a\\{b\\}c\"\n")
        self.ok("let A = \"\\\\\\{n\\}\"\n")

    def test_escaped_braces_stand_beside_a_real_hole(self):
        self.ok("let A = \"\\{ {n} \\}\"\n")
        self.assertEqual(ldh_template.template_pieces("\\{ {n} \\}"), [("hole", 3, None, 5)])

    def test_escaped_braces_alone_are_no_hole(self):
        """Guard: template_pieces already skipped any two-byte escape."""
        self.assertEqual(ldh_template.template_pieces("\\{nosuch\\}"), [])

    def test_an_escaped_brace_may_end_the_string(self):
        self.ok("let A = \"{n}\\{\"\n")
        self.ok("let A = \"\\{\"\n")

    def test_an_escaped_brace_in_a_string_that_is_no_template_is_a_character(self):
        self.ok("sprite hero 8x8 from \"a\\{b\\}.png\" (idle)\n")
        self.ok("test t \"x \\} y \\{\" {\n  tick 1\n}\n")
        self.ok("fn f(s: text) -> u8 {\n  match s {\n    \"\\{a\\}\" => 1,\n    _ => 0\n  }\n  return 0\n}\n")
        self.ok("record R { s: text }\ntable T: R (s) {\n  A: \"\\{n\\}\"\n}\n")

    def test_an_escaped_close_brace_in_a_hole_does_not_close_it(self):
        self.bad("let A = \"{n \\}}\"\n", at="1:13:")
        self.bad("let A = \"{n \\}\"\n", at="1:10:")

    def test_an_escaped_open_brace_in_a_hole_opens_nothing(self):
        self.bad("let A = \"{\\{n}\"\n", at="1:11:")

    def test_a_lone_close_brace_and_a_doubled_open_brace_stay_errors(self):
        self.bad("let A = \"\\{ } b\"\n", at="1:13:")
        self.bad("let A = \"{{a}}\\}\"\n", at="1:11:")

    def test_the_stray_brace_errors_name_the_short_escapes(self):
        self.assertIn("`\\}`", self.bad("let A = \"a } b\"\n", at="1:12:"))
        self.assertIn("`\\{`", self.bad("let A = \"a { b\"\n", at="1:12:"))


if __name__ == "__main__":
    unittest.main()
