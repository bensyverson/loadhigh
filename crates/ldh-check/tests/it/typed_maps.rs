//! A map handle's type carries its tileset (rulings ▸ Sixty-seventh round
//! 9; 03 ▸ Asset handles, Tile kinds and frames): `cave.Map` holds only
//! maps of tileset `cave`, a map of another tileset passed or stored there
//! is D-TYPE-MISMATCH where it is passed, and `tile_at` and `settile`
//! through such a handle are typed by its tileset. Bare `map` is the one
//! tileset's handle in a program with one; with several, bare `map`
//! reaching `tile_at` or `settile` is D-TILE-AT-TILESETS.

use super::core_elab_stmts::{refused, typed};

fn all(src: &str) -> Vec<String> {
    let parse = ldh_syntax::check("t.ldh", src);
    assert!(parse.errors().is_empty(), "{src}\n{:?}", parse.errors());
    ldh_check::check(&[parse])
        .diagnostics
        .iter()
        .map(|d| {
            format!(
                "{} {}: {} | {}",
                d.primary.line,
                d.code.name(),
                d.message,
                d.remedy.as_deref().unwrap_or("")
            )
        })
        .collect()
}

#[track_caller]
fn has(t: &str, want: &str) {
    assert!(t.contains(want), "wanted {want} in:\n{t}");
}

/// Two tilesets, a map of each (lines 3 and 6), and a third map of
/// `forest` by its legend (line 9). The body starts on line 12.
const TWO: &str = "tiles forest (grass, tree)
tiles cave (rock, mud)
map level1 cell 8 ram tiles forest legend { '.': grass } \"\"\"
.
\"\"\"
map level2 cell 8 ram tiles cave legend { '.': rock } \"\"\"
.
\"\"\"
map level3 cell 8 ram legend { '.': tree } \"\"\"
.
\"\"\"
";

/// One tileset and two maps of it; the body starts on line 8.
const ONE: &str = "tiles ts (empty, wall)
map level cell 8 ram legend { '.': empty, '#': wall } \"\"\"
.#
\"\"\"
map other cell 8 ram legend { '.': empty, '#': wall } \"\"\"
#.
\"\"\"
";

fn two(body: &str) -> String {
    format!("{TWO}{body}")
}

fn one(body: &str) -> String {
    format!("{ONE}{body}")
}

const WRITE: &str = "or change the declaration";

// ---- typed handles ---------------------------------------------------------

#[test]
fn tile_at_through_a_typed_handle_is_a_kind_of_its_tileset() {
    let got = all(&two(
        "proc dig(m: cave.Map) {\n  let q: bool = tile_at(m, 0, 0)\n}\n",
    ));
    assert_eq!(
        got,
        vec![format!(
            "13 D-TYPE-MISMATCH: expected bool in local q, found cave.Tile (tile_at(m, 0, 0)) | write a value of bool, {WRITE}"
        )]
    );
}

#[test]
fn settile_through_a_typed_handle_takes_a_kind_of_its_tileset() {
    let got = all(&two(
        "proc dig(m: cave.Map) {\n  settile(m, 0, 0, forest.grass)\n}\n",
    ));
    assert_eq!(
        got,
        vec![format!(
            "13 D-TYPE-MISMATCH: expected cave.Tile in argument tile of settile, found forest.Tile (forest.grass) | write a value of cave.Tile, {WRITE}"
        )]
    );
}

#[test]
fn pin_a_typed_handle_reads_and_writes_its_own_kinds_clean() {
    let got = all(&two(
        "proc dig(m: cave.Map) {\n  if tile_at(m, 0, 0) == cave.rock { settile(m, 0, 0, cave.mud) }\n}\nscene Main {\n  dig(level2)\n}\n",
    ));
    assert_eq!(got, Vec::<String>::new());
}

#[test]
fn a_map_of_another_tileset_passed_to_a_typed_handle_is_a_mismatch() {
    let got = all(&two(
        "proc dig(m: cave.Map) {\n  settile(m, 0, 0, cave.mud)\n}\nscene Main {\n  dig(level1)\n  dig(level3)\n  dig(level2)\n}\n",
    ));
    assert_eq!(
        got,
        vec![
            format!(
                "16 D-TYPE-MISMATCH: expected cave.Map in argument m of dig, found forest.Map (level1) | write a value of cave.Map, {WRITE}"
            ),
            format!(
                "17 D-TYPE-MISMATCH: expected cave.Map in argument m of dig, found forest.Map (level3) | write a value of cave.Map, {WRITE}"
            ),
        ]
    );
}

#[test]
fn a_map_of_another_tileset_stored_in_a_typed_place_is_a_mismatch() {
    let got = all(&two(
        "var kept: cave.Map = level1\nlet PAIR: cave.Map[2] = [level2, level3]\nfn pick() -> cave.Map {\n  return level1\n}\nproc p() {\n  let k: cave.Map = level3\n}\n",
    ));
    assert_eq!(
        got,
        vec![
            format!(
                "12 D-TYPE-MISMATCH: expected cave.Map in var kept, found forest.Map (level1) | write a value of cave.Map, {WRITE}"
            ),
            format!(
                "13 D-TYPE-MISMATCH: expected cave.Map in array element 1, found forest.Map (level3) | write a value of cave.Map, {WRITE}"
            ),
            format!(
                "15 D-TYPE-MISMATCH: expected cave.Map in return of pick, found forest.Map (level1) | write a value of cave.Map, {WRITE}"
            ),
            format!(
                "18 D-TYPE-MISMATCH: expected cave.Map in local k, found forest.Map (level3) | write a value of cave.Map, {WRITE}"
            ),
        ]
    );
}

#[test]
fn a_bare_map_passed_to_a_typed_handle_is_a_mismatch() {
    // A bare `map` may hold a map of any tileset, so nothing proves it is
    // a cave map: the fix is to type the parameter it came from.
    let got = all(&two(
        "proc dig(m: cave.Map) {\n  settile(m, 0, 0, cave.mud)\n}\nproc outer(n: map) {\n  dig(n)\n}\n",
    ));
    assert_eq!(
        got,
        vec![format!(
            "16 D-TYPE-MISMATCH: expected cave.Map in argument m of dig, found map (n) | write a value of cave.Map, {WRITE}"
        )]
    );
}

#[test]
fn pin_a_typed_handle_passes_where_a_bare_map_is_expected() {
    // props_at and a bare `map` parameter take a map of any tileset.
    let got = all(&two(
        "proc look(m: map) {\n  let p = props_at(m, 0, 0)\n}\nproc dig(m: cave.Map) {\n  look(m)\n  let p = props_at(m, 0, 0)\n  var any: map = m\n}\n",
    ));
    assert_eq!(got, Vec::<String>::new());
}

#[test]
fn a_map_name_scene_map_and_let_array_element_have_their_maps_type() {
    let got = all(&two(
        "let CAVES = [level2, level2]\nvar i: u8 = 0\nscene Deep {\n  map level2\n  let a: bool = tile_at(map, 0, 0)\n}\nproc p() {\n  let b: bool = tile_at(Deep.map, 0, 0)\n  let c: bool = tile_at(CAVES[i], 0, 0)\n  let d: bool = tile_at(level2, 0, 0)\n}\n",
    ));
    let at = |line: u32, local: &str, expr: &str| {
        format!(
            "{line} D-TYPE-MISMATCH: expected bool in local {local}, found cave.Tile ({expr}) | write a value of bool, {WRITE}"
        )
    };
    assert_eq!(
        got,
        vec![
            at(16, "a", "tile_at(map, 0, 0)"),
            at(19, "b", "tile_at(Deep.map, 0, 0)"),
            at(20, "c", "tile_at(CAVES[i], 0, 0)"),
            at(21, "d", "tile_at(level2, 0, 0)"),
        ]
    );
}

// ---- bare `map` --------------------------------------------------------------

fn bare(line: u32, call: &str, map: &str) -> String {
    format!(
        "{line} D-TILE-AT-TILESETS: {call}({map}, …): {map} is a map of any tileset (forest, cave); a tile kind needs one | write the handle's type as forest.Map, naming its tileset, or use props_at, which needs none"
    )
}

#[test]
fn a_bare_map_reaching_tile_at_with_two_tilesets_is_refused_uncalled() {
    // No caller is followed: the type alone refuses it.
    let got = all(&two("proc dig(m: map) {\n  let t = tile_at(m, 0, 0)\n}\n"));
    assert_eq!(got, vec![bare(13, "tile_at", "m")]);
}

#[test]
fn a_bare_map_reaching_settile_with_two_tilesets_is_refused_even_with_one_caller() {
    let got = all(&two(
        "proc dig(m: map) {\n  settile(m, 0, 0, cave.mud)\n}\nscene Main {\n  dig(level2)\n}\n",
    ));
    assert_eq!(got, vec![bare(13, "settile", "m")]);
}

#[test]
fn a_scene_showing_maps_of_two_tilesets_has_a_bare_map() {
    let got = all(&two(
        "let LEVELS = [level1, level2]\nvar stage: u8 = 0\nscene Level {\n  map LEVELS[stage]\n  let t = tile_at(map, 1, 2)\n}\n",
    ));
    assert_eq!(got, vec![bare(16, "tile_at", "map")]);
}

#[test]
fn bare_map_in_a_program_of_one_tileset_is_that_tilesets_handle() {
    let got = all(&one(
        "proc dig(m: map) {\n  let q: bool = tile_at(m, 0, 0)\n  settile(m, 0, 0, ts.wall)\n}\nscene Main {\n  dig(level)\n  dig(other)\n}\n",
    ));
    assert_eq!(
        got,
        vec![format!(
            "9 D-TYPE-MISMATCH: expected bool in local q, found ts.Tile (tile_at(m, 0, 0)) | write a value of bool, {WRITE}"
        )]
    );
}

#[test]
fn pin_props_at_through_a_bare_map_with_two_tilesets_checks_clean() {
    let got = all(&two(
        "proc look(m: map) {\n  let p = props_at(m, 1, 2)\n}\nscene Main {\n  look(level1)\n  look(level2)\n}\n",
    ));
    assert_eq!(got, Vec::<String>::new());
}

// ---- the elaborator ----------------------------------------------------------

#[test]
fn the_elaborator_types_a_typed_handle_and_its_tile_kinds() {
    let t = typed(&two(
        "fn deep(m: cave.Map) -> bool {\n  let k = tile_at(m, 0, 0)\n  return k == cave.rock\n}\nproc go() {\n  let d = deep(level2)\n}\n",
    ));
    has(&t, "m: cave.Map");
    has(&t, "let k: cave.Tile = tile_at(m, 0i16, 0i16)");
}

#[test]
fn the_elaborator_refuses_a_map_of_another_tileset_for_a_typed_handle() {
    let d = refused(&two(
        "proc dig(m: cave.Map) {\n  settile(m, 0, 0, cave.mud)\n}\nproc go() {\n  dig(level1)\n}\n",
    ));
    assert!(d.starts_with("D-TYPE-MISMATCH"), "{d}");
    assert!(d.contains("expected cave.Map"), "{d}");
    assert!(d.contains("forest.Map"), "{d}");
}

#[test]
fn the_elaborator_reads_bare_map_as_the_one_tilesets_handle() {
    let t = typed(&one(
        "proc dig(m: map) {\n  settile(m, 0, 0, ts.wall)\n}\nproc go() {\n  dig(level)\n}\n",
    ));
    has(&t, "m: ts.Map");
}

#[test]
fn pin_the_elaborator_gives_a_let_array_of_two_tilesets_bare_map_elements() {
    // Its elements' types differ, `forest.Map` and `cave.Map`; they meet
    // as `map`, not as an array the elaborator cannot type.
    let t = typed(&two(
        "let LEVELS = [level1, level2]\nproc look(i: u8) {\n  let p = props_at(LEVELS[i], 0, 0)\n}\n",
    ));
    has(&t, "props_at(LEVELS[i], 0i16, 0i16)");
}

// ---- `T.Tile` written as a type ----------------------------------------------

#[test]
fn a_written_tile_type_is_its_tilesets_kind() {
    // `T.Map`'s sibling: it was untyped, so `keep(cave.rock)` checked clean.
    let got = all(&two(
        "proc keep(k: forest.Tile) {\n}\nproc p() {\n  keep(cave.rock)\n  keep(forest.tree)\n}\n",
    ));
    assert_eq!(
        got,
        vec![format!(
            "15 D-TYPE-MISMATCH: expected forest.Tile in argument k of keep, found cave.Tile (cave.rock) | write a value of forest.Tile, {WRITE}"
        )]
    );
}
