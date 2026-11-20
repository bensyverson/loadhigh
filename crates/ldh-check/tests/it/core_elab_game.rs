//! The manifest `game` and a scene's `map` in the typed AST (leaf
//! Gq9lnJ, the integrator's decisions on leaf VQzw8m's report): each
//! designed setting as a typed field, and `map` as an expression of type
//! map, so `map LEVELS[n]` reads an array of maps.

use super::core_elab_stmts::{probe, typed};

/// A one-cell map asset named `name`, of tileset `ts` (a map whose tileset
/// is not known is refused, D-MAP-NO-TILESET, question 891 (b)).
fn map(name: &str) -> String {
    format!("map {name} tiles ts cell 8 ram legend {{ '.': empty }} \"\"\"\n.\n\"\"\"\n")
}

const TS: &str = "tiles ts (empty)\n";

#[track_caller]
fn has(t: &str, want: &str) {
    assert!(t.contains(want), "wanted {want} in:\n{t}");
}

#[test]
fn the_manifest_gives_its_typed_settings() {
    let t =
        typed("game Demo { target: dmg, edition: 1, sram: 8192 }\nscene S {\n  wait 1\n}\nstart S");
    has(&t, "game Demo { target: dmg, edition: 1, sram: 8192 }");
}

#[test]
fn a_manifest_with_no_target_takes_the_default() {
    let t = typed("game Demo { edition: 1 }\nscene S {\n  wait 1\n}\nstart S");
    has(&t, "game Demo { target: dmg, edition: 1 }");
}

#[test]
fn the_manifest_font_names_a_font_asset() {
    let t = typed(
        "font big fixed from \"big.png\"\ngame Demo { target: dmg, edition: 1, font: big }\nscene S {\n  wait 1\n}\nstart S",
    );
    has(&t, "font: big }");
}

#[test]
fn a_setting_no_part_designs_is_a_defect() {
    // `type_ticks` (spike s4's gap G33): the typing speed's name is open.
    let p = probe(
        "game Demo { target: dmg, edition: 1, type_ticks: 2 }\nscene S {\n  wait 1\n}\nstart S",
    );
    assert!(p.program.is_none());
    assert!(
        p.defects
            .iter()
            .any(|d| d.contains("a game setting no part designs: type_ticks")),
        "{:?}",
        p.defects
    );
}

#[test]
fn a_scene_map_is_a_map_expression() {
    let t = typed(&format!(
        "{TS}{}scene S {{\n  map room\n  wait 1\n}}\nstart S",
        map("room")
    ));
    has(&t, "map room");
}

#[test]
fn a_scene_map_may_index_an_array_of_maps() {
    let t = typed(&format!(
        "{TS}{}{}let LEVELS: map[2] = [a, b]\nvar n: u8 = 0\nscene S {{\n  map LEVELS[n]\n  wait 1\n}}\nstart S",
        map("a"),
        map("b")
    ));
    has(&t, "map LEVELS[n]");
}
