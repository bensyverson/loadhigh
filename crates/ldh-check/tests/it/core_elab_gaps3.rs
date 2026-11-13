//! More forms that kept corpus programs from a typed AST (leaf Gq9lnJ,
//! agent gap69): an awaited std task, a map read through a handle, `blit`.

use super::core_elab_stmts::{refused, typed};

#[track_caller]
fn has(t: &str, want: &str) {
    assert!(t.contains(want), "wanted {want} in:\n{t}");
}

#[test]
fn an_awaited_std_task_is_typed() {
    // sokoban.ldh's and rpg.ldh's `await grid.slide(h, d, 8, shoved)`: the
    // source awaits it, so it is no task called outside await.
    let t = typed(
        "use std.grid { Gridded }\ntask go(g: Gridded) {\n  await grid.slide(g, Dir.up, 8, none)\n}",
    );
    has(&t, "await task grid.slide(g, Dir.up, 8u8, none)");
}

#[test]
fn a_std_task_called_outside_await_is_still_refused() {
    // The guard stays where the source does not await.
    let p = super::core_elab_stmts::probe(
        "use std.grid { Gridded }\nproc go(g: Gridded) {\n  grid.slide(g, Dir.up, 8, none)\n}",
    );
    assert!(p.program.is_none(), "{p:?}");
}

const LEVEL: &str = "tiles level_tiles (empty, wall)\nmap level cell 8 ram legend { '.': empty, '#': wall } \"\"\"\n.#\n\"\"\"\nmap other_level cell 8 ram legend { '.': empty, '#': wall } \"\"\"\n#.\n\"\"\"\n";

#[test]
fn a_named_scenes_map_is_a_map() {
    // 03 ▸ Naming a scene's field: sokoban.ldh's `Level.map`, read as a
    // value and passed where a map goes.
    let t = typed(&format!(
        "{LEVEL}scene Level {{\n  map level\n}}\nfn solid() -> bool {{\n  return props_at(Level.map, 0, 0).solid\n}}"
    ));
    has(&t, "props_at(Level.map, 0i16, 0i16)");
}

#[test]
fn the_current_scenes_map_is_a_map() {
    let t = typed(&format!(
        "{LEVEL}scene Level {{\n  map level\n  let s = props_at(map, 0, 0).solid\n}}"
    ));
    has(&t, "props_at(map, 0i16, 0i16)");
}

#[test]
fn tile_at_through_a_handle_is_a_kind_of_the_one_tileset_its_maps_share() {
    // 05 ▸ tile_at: the map's tileset's kind. Through a handle (a
    // parameter, `Level.map`) every map the program declares is of one
    // tileset, so the handle's is that one (sokoban.ldh's
    // `tile_at(Level.map, c.x, c.y) == cells.target`).
    let t = typed(&format!(
        "{LEVEL}scene Level {{\n  map level\n}}\nfn wall_at(m: map) -> bool {{\n  let k = tile_at(m, 0, 0)\n  return k == level_tiles.wall\n}}\nfn here() -> bool {{\n  return tile_at(Level.map, 1, 0) == level_tiles.wall\n}}"
    ));
    has(&t, "let k: level_tiles.Tile = tile_at(m, 0i16, 0i16)");
    has(&t, "tile_at(Level.map, 1i16, 0i16)");
}

#[test]
fn settile_through_a_handle_takes_a_kind_of_the_one_tileset() {
    let t = typed(&format!(
        "{LEVEL}proc wall(m: map) {{\n  settile(m, 0, 0, level_tiles.wall)\n}}"
    ));
    has(&t, "settile(m, 0i16, 0i16, level_tiles.wall)");
}

#[test]
fn settile_through_a_handle_of_another_tilesets_kind_is_a_mismatch() {
    // Two tilesets, so the handle names its own (rulings ▸ Sixty-seventh
    // round 9): a bare `map` here is D-TILE-AT-TILESETS, today's checker's.
    let d = refused(&format!(
        "{LEVEL}tiles other (rock)\nproc wall(m: level_tiles.Map) {{\n  settile(m, 0, 0, other.rock)\n}}"
    ));
    assert!(d.starts_with("D-TYPE-MISMATCH"), "{d}");
    assert!(d.contains("level_tiles.Tile"), "{d}");
}

#[test]
fn a_dialogs_choice_is_a_choice() {
    // rpg.ldh's inn: `let c = await dialog "…" choice ["YES", "NO"]` then
    // `match c { .Pick(i) => …, .Back => {} }` (05-kernel-rogue ▸ branching
    // dialog; 04 §9's one result type).
    let t = typed(
        "task inn() {\n  let c = await dialog \"Rest?\" choice [\"YES\", \"NO\"]\n  match c {\n    .Pick(i) => { x = i }\n    .Back => {}\n  }\n}",
    );
    has(&t, "let c: Choice = await dialog");
}

#[test]
fn a_std_callables_pool_parameter_takes_a_conforming_pool() {
    // 05-kernel-racer.L25's `racer.place(others)`, `others` a pool of a
    // kind conforming to std.racer's `Rival` (03 ▸ Pool parameters).
    let t = typed(
        "use std.racer { Rival }\nactor Other: Rival 8x8 {\n  gap: px = 0\n  lane: i8 = 0\n  pace: fx = 2.5\n}\npool others: Other[5]\nfn rank() -> u8 {\n  return racer.place(others)\n}",
    );
    has(&t, "fn racer.place(others)");
}

const ART: &str = "picture art 16x16 from \"a.png\"\n";

#[test]
fn blit_takes_a_picture_and_a_u8_column_and_row() {
    // 04 ▸ blit(picture, col, row); col and row are u8 (05 Revision 40,
    // the integrator's call): rpg.ldh's `1 + (i as u8) * 6`.
    let t = typed(&format!(
        "{ART}proc show(i: u8) {{\n  blit(art, 0, 2)\n  blit(art, 1 + i * 6, 2)\n}}"
    ));
    has(&t, "blit(art, 0u8, 2u8)");
}

#[test]
fn blit_of_a_wider_column_narrows() {
    let d = refused(&format!("{ART}proc show(i: u16) {{\n  blit(art, i, 0)\n}}"));
    assert!(d.starts_with("D-NARROWING"), "{d}");
    assert!(d.contains("argument col of blit"), "{d}");
}

#[test]
fn todays_checker_counts_and_types_blits_arguments() {
    // The one signature (builtins.rs) serves both checkers.
    for (src, code) in [
        ("proc show() {\n  blit(art, true, 0)\n}", "D-TYPE-MISMATCH"),
        ("proc show() {\n  blit(3, 0, 0)\n}", "D-TYPE-MISMATCH"),
        ("proc show() {\n  blit(art, 0)\n}", "D-ARG-COUNT"),
    ] {
        let src = format!("{ART}{src}\n");
        let parses = [ldh_syntax::check("t.ldh", &src)];
        let d = ldh_check::check(&parses).diagnostics;
        assert!(d.iter().any(|d| d.code.name() == code), "{d:?}\n{src}");
    }
}

#[test]
fn blit_of_no_picture_is_a_mismatch() {
    let d = refused("proc show() {\n  blit(3, 0, 0)\n}");
    assert!(d.starts_with("D-TYPE-MISMATCH"), "{d}");
}
