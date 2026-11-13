//! Tables, raster bands, a scene's settings and the declarations' facts in
//! the typed AST (design part 12 ▸ Positions, ▸ The typed AST 7; review
//! rv47 F1, F2 and S2): each cell `Exactly` its column's type, each band
//! value `Exactly` its target's type with `line` a `u8`, and every
//! declaration part either filled or a checker defect, so no typed AST is
//! given with a part missing.

use super::core_elab_stmts::{probe, refused, typed};

#[track_caller]
fn has(t: &str, want: &str) {
    assert!(t.contains(want), "want {want:?} in:\n{t}");
}

#[track_caller]
fn defect(src: &str, what: &str) {
    let p = probe(src);
    assert!(p.program.is_none(), "a typed AST with a gap:\n{src}");
    assert!(
        p.defects.iter().any(|d| d.contains(what)),
        "want a defect {what:?}, got {:?}",
        p.defects
    );
}

const FOE: &str =
    "record Foe { hp: u8 = 0, lvl: i8 = 0, name: text = \"\", tough: bool = false }\n";

// ---- table cells ----------------------------------------------------------

#[test]
fn every_cell_of_a_row_is_in_the_typed_ast_with_its_columns_type() {
    let t = typed(&format!(
        "{FOE}table foes: Foe (hp, lvl, name, tough) {{\n  SLIME: 3 -2 \"SLIME\" false\n  BAT: (9) 1 \"BAT\" true\n}}"
    ));
    has(&t, "table foes: Foe (hp, lvl, name, tough) {");
    has(&t, "SLIME: 3u8 -2i8 \"SLIME\" false");
    has(&t, "BAT: 9u8 1i8 \"BAT\" true");
}

#[test]
fn an_unlabeled_row_and_a_constant_cell_are_typed() {
    let t = typed(&format!(
        "let N = 7\n{FOE}table foes: Foe (hp) {{\n  N\n  4\n}}"
    ));
    has(&t, "  7u8\n");
    has(&t, "  4u8\n");
}

#[test]
fn an_implicit_member_cell_is_typed_by_its_column() {
    let t = typed(
        "enum Facing { left, up }\nrecord R { f: Facing = .left }\ntable rs: R (f) {\n  A: .up\n  B: (.left)\n}",
    );
    has(&t, "A: Facing.up");
    has(&t, "B: Facing.left");
}

#[test]
fn a_cell_of_another_type_is_refused_at_the_cell() {
    let d = refused(&format!("{FOE}table foes: Foe (hp) {{\n  SLIME: true\n}}"));
    assert!(d.starts_with("D-TYPE-MISMATCH"), "{d}");
    assert!(d.contains("column hp of foes"), "{d}");
    let d = refused(&format!("{FOE}table foes: Foe (tough) {{\n  SLIME: 1\n}}"));
    assert!(d.starts_with("D-TYPE-MISMATCH"), "{d}");
}

#[test]
fn a_cell_past_its_columns_range_is_refused() {
    let d = refused(&format!("{FOE}table foes: Foe (lvl) {{\n  SLIME: 200\n}}"));
    assert!(d.starts_with("D-LITERAL-RANGE"), "{d}");
}

// ---- raster bands ---------------------------------------------------------

#[test]
fn a_band_value_is_its_targets_type_and_line_is_a_u8() {
    let t = typed(
        "let ROAD: u8[144] = [for i in 0..144: 0]\nraster road scroll.x {\n  lines 0..16: 0\n  lines 16..144: ROAD[line]\n}",
    );
    has(&t, "raster road scroll.x {");
    has(&t, "lines 0..16: 0u8");
    has(&t, "lines 16..144: ROAD[line]");
    let t = typed("raster curtain show {\n  lines 8..144: true\n}");
    has(&t, "raster curtain show {");
    has(&t, "lines 8..144: true");
}

#[test]
fn a_band_value_of_another_type_is_refused() {
    let d = refused("raster road scroll.y {\n  lines 0..8: true\n}");
    assert!(d.starts_with("D-TYPE-MISMATCH"), "{d}");
    let d = refused("raster curtain show {\n  lines 0..8: 1\n}");
    assert!(d.starts_with("D-TYPE-MISMATCH"), "{d}");
}

// ---- a scene's settings ---------------------------------------------------

#[test]
fn a_scenes_settings_are_in_the_typed_ast() {
    let t = typed(
        "actor Ship 8x8 {\n  loop { yield }\n}\nraster road scroll.x {\n  lines 0..8: 0\n}\nscene Main allow tear {\n  hud top 1\n  messages rows 4 at row 14\n  sprites cycle keep Ship\n  voices pulse2, noise\n  raster road\n  loop { yield }\n}",
    );
    has(&t, "scene Main allow tear");
    has(&t, "hud top 1");
    has(&t, "messages rows 4 at row 14");
    has(&t, "sprites cycle keep Ship");
    has(&t, "voices pulse2, noise");
    has(&t, "raster road\n");
}

#[test]
fn voices_all_is_in_the_typed_ast() {
    let t = typed("scene Main {\n  voices all\n  loop { yield }\n}");
    has(&t, "voices all");
}

// ---- the declarations' facts ----------------------------------------------

#[test]
fn start_seeds_pools_hitboxes_and_frames_are_filled() {
    let t = typed(
        "sprite hero 16x16 (idle, run1, run2)\nactor Hero 16x16 hitbox 12x14 at (2, 1) sprite hero {\n  loop { yield }\n}\npool heroes: Hero[4] recycle\nrng dice seeded 42\nscene Main {\n  loop { yield }\n}\nstart Main",
    );
    has(&t, "start Main");
    has(&t, "rng dice seeded 42");
    has(&t, "pool heroes: Hero[4] recycle");
    has(&t, "frames 3");
    has(&t, "hitbox 12x14 at (2, 1)");
}

#[test]
fn a_game_manifest_is_a_defect_until_its_typed_shape_is_designed() {
    defect(
        "game Pong { target: dmg, edition: 1 }",
        "a declaration not built: game Pong",
    );
}
