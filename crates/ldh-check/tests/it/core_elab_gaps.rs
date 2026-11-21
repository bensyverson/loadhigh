//! Expression forms that kept corpus programs from a typed AST (leaf
//! Gq9lnJ), each built as 03/04/05 state it.

use super::core_elab_stmts::{refused, typed};

#[track_caller]
fn has(t: &str, want: &str) {
    assert!(t.contains(want), "wanted {want} in:\n{t}");
}

#[test]
fn dir_written_with_its_enum_name_is_the_built_in_dir() {
    // fixtures/parse/checker/TwelfthRound.optional_dir.ldh; topdown.ldh.
    let t = typed(
        "var d: Dir = Dir.down\nfn behind() -> Dir? {\n  if d == Dir.up { return Dir.down }\n  return none\n}",
    );
    has(&t, "var d: Dir = Dir.down");
}

#[test]
fn a_qualified_dir_member_in_a_table_cell_is_a_dir() {
    // Review rv48 F5 (probe rv48_red_a_qualified_dir_member_is_a_dir).
    let p =
        super::core_elab_stmts::probe("record R { d: Dir }\ntable t: R (d) {\n  TWO: Dir.up\n}");
    assert!(p.diags.is_empty(), "{:?}", p.diags);
}

#[test]
fn a_value_that_needs_its_place_says_nothing_after_the_place_fails() {
    // plat.ldh's `set walkers[0]?.pos = (64, 120)` (review rv48 F4): the
    // place's own failure is the one report; the tuple, which only its
    // place could type, adds no D-ANNOTATION-NEEDED.
    for src in [
        "proc go() {\n  nosuch = (1, 2)\n}",
        "proc go() {\n  nosuch.pos = (1, 2)\n}",
    ] {
        let p = super::core_elab_stmts::probe(src);
        assert!(p.diags.is_empty(), "{src}\n{:?}", p.diags);
    }
}

#[test]
fn an_untyped_let_that_is_no_constant_is_read_with_its_value_type() {
    // plat.ldh's `let HERO_BODY = platformer.Body(…)`, read before it is
    // declared here.
    let t = typed("record R { a: u8 = 1 }\nproc go() {\n  x = K.a\n}\nlet K = R()");
    has(&t, "x = K.a");
}

#[test]
fn a_member_of_props_at_is_a_tile_property() {
    // std.platformer's `props_at(m, c, r).solid` (rulings ▸ Forty-fourth
    // round 2): TileProps' standard properties first, then the program's.
    let t = typed(
        "tiles ts from \"t.png\" (a, b)\ntileprops ts { slick: [a] }\nfn probe(m: map) -> bool {\n  return props_at(m, 0, 0).solid || props_at(m, 1, 1).slick\n}",
    );
    has(&t, "props_at(m, 0i16, 0i16).solid");
    has(&t, ".slick");
}

#[test]
fn a_sprited_kinds_root_fields_have_their_sprites_types() {
    // Part 12:233 (the integrator's call, 2026-11-12, now in 03): `frame`
    // is Frame(sprite), `anim` an optional Anim(sprite), `pal` an optional
    // palette (rulings ▸ Sixty-seventh round 4 (4)).
    let t = typed(
        "sprite hero 16x16 from \"h.png\" (idle, run)\npalette warm (black, darkgray, lightgray, white)\nactor H 16x16 sprite hero {\n  let f = frame\n  let a = anim\n  pal = warm\n}",
    );
    has(&t, "let f: frame of hero = @frame");
    has(&t, "let a: animation of hero? = @anim");
    has(&t, "@pal = some<palette?>(warm)");
}

#[test]
fn a_sprites_frames_and_animations_and_a_tilesets_kinds_are_values() {
    // 03 ▸ Tile kinds and frames are values typed by their asset:
    // `hero.idle` a frame, `hero.walk` an animation, `ts.wall` a tile kind.
    let t = typed(
        "sprite hero 16x16 from \"h.png\" (idle, run) {\n  walk: [idle, run] every 8\n}\ntiles ts from \"t.png\" (floor, wall)\nactor H 16x16 sprite hero {\n  frame = hero.run\n  self.anim = hero.walk\n}\nproc probe() {\n  let k = ts.wall\n  let same = k == ts.floor\n}",
    );
    has(&t, "@frame = hero.run");
    has(&t, "self.anim = some<animation of hero?>(hero.walk)");
    has(&t, "let k: ts.Tile = ts.wall");
    has(&t, "(k == ts.floor");
    has(&t, "sprite hero");
    has(&t, "frames idle, run");
}

#[test]
fn a_sprites_frames_are_an_array_of_its_frames() {
    // 03 ▸ Tile kinds and frames: `hero.frames[k]` (blocks.ldh).
    let t = typed(
        "sprite hero 16x16 from \"h.png\" (idle, run)\nactor H 16x16 sprite hero {\n  frame = hero.frames[1]\n}",
    );
    has(&t, "@frame = hero.frames[1u8]");
}

#[test]
fn a_frame_a_sprite_lacks_is_unknown() {
    // D-UNKNOWN-FRAME, the walk's wording, since the check moved here (leaf
    // `n3OK3g`); it was the elaborator's own D-UNKNOWN-NAME, which the
    // checker dropped beside the walk's report.
    let d = refused(
        "sprite hero 16x16 from \"h.png\" (idle, run)\nactor H 16x16 sprite hero {\n  frame = hero.jump\n}",
    );
    assert!(
        d.starts_with("D-UNKNOWN-FRAME [jump] sprite hero has no frame or animation jump"),
        "{d}"
    );
}

#[test]
fn a_pool_subscript_is_an_optional_reference() {
    // 03 ▸ Optional references, Revision 82: `walkers[0]` is a `Walker?`
    // (plat.ldh, pong.ldh's `paddles[0]`).
    let t = typed(
        "actor Walker 8x8 {\n  squashed: bool = false\n}\npool walkers: Walker[2]\nproc go() {\n  walkers[0]?.squashed = true\n  let w = walkers[1]\n}",
    );
    has(&t, "let w: Walker? = walkers[1u8]");
}

#[test]
fn shown_and_played_are_a_tests_bools() {
    // 07 ▸ Tests: `shown` and `played` are read in `test` blocks only
    // (pong.ldh's `expect shown("PONG")`, `expect played(bloop)`).
    let t = typed(
        "sfx bloop\nscene Main {\n  loop { yield }\n}\ntest T \"t\" {\n  expect shown(\"PONG\")\n  expect played(bloop)\n}",
    );
    has(&t, "shown(\"PONG\")");
    has(&t, "played(bloop)");
}

#[test]
fn shown_outside_a_test_is_test_only() {
    let d = refused("proc go() {\n  ok = shown(\"PONG\")\n}");
    assert!(d.starts_with("D-TEST-ONLY"), "{d}");
}

#[test]
fn the_backgrounds_palette_is_a_palette_place() {
    // 04 §7 ▸ The background's palette (rpg.ldh's `bg.pal = inverted`).
    // A read of it, `let p = bg.pal`, typed `palette` here until it was
    // refused (D-PALETTE-WRITE-ONLY, rulings ▸ Hundred-twenty-sixth round
    // 1; tests/it/bg_pal_read.rs).
    let t = typed(
        "palette inverted (white, lightgray, darkgray, black)\nproc go() {\n  bg.pal = inverted\n}",
    );
    has(&t, "bg.pal = inverted");
}

#[test]
fn a_scene_field_named_outside_its_scene_is_qualified() {
    // 03 ▸ Naming a scene's field: `Level.won` (plat.ldh, platformer.ldh).
    let t = typed(
        "scene Level {\n  won: bool = false\n  score: u8 = 0\n}\nproc win() {\n  Level.won = true\n  Level.score += 1\n}\nfn done() -> bool {\n  return Level.won\n}",
    );
    has(&t, "Level.won = true");
    has(&t, "Level.score = (Level.score + 1u8");
    has(&t, "return Level.won");
}

#[test]
fn a_scene_field_the_scene_lacks_is_unknown() {
    let d = refused(
        "scene Level {\n  won: bool = false\n}\nfn done() -> bool {\n  return Level.lost\n}",
    );
    assert!(d.starts_with("D-UNKNOWN-NAME"), "{d}");
}

#[test]
fn a_dir_member_that_is_none_is_refused() {
    let d = refused("var d: Dir = Dir.north");
    assert!(
        d.starts_with("D-UNKNOWN-MEMBER") || d.contains("north"),
        "{d}"
    );
}
