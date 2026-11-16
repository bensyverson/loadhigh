//! Checker gaps, unit 3 (project/2026-11-10-checker-gap-audit.md; leaf
//! `LbZ4Us`): the built-ins' signatures (`tile_at`, `props_at`, `settile`,
//! `center`, `say`, `menu`), the built-in values `camera`, `held`,
//! `pressed` and `released`, a menu's result as `Choice`, the typed index
//! `arr.Index`, D-TARGETS-SHAPE, and a constant index outside its array
//! (rulings ▸ Forty-third round 3 and 5).

fn all(src: &str) -> Vec<String> {
    let parse = ldh_syntax::check("t.ldh", src);
    assert!(parse.errors().is_empty(), "{src}\n{:?}", parse.errors());
    let parses = [parse];
    ldh_check::check(&parses)
        .diagnostics
        .iter()
        .map(|d| {
            format!(
                "{}: {} | {}",
                d.code.name(),
                d.message,
                d.remedy.as_deref().unwrap_or("")
            )
        })
        .collect()
}

fn codes(src: &str) -> Vec<String> {
    all(src)
        .into_iter()
        .map(|d| d.split(':').next().unwrap_or("").to_owned())
        .collect()
}

/// Two tilesets, a map of each (one by its legend, one by `tiles`), two
/// record arrays and a byte array.
const DECLS: &str = "tiles ts (empty, wall, door)
tiles other (rock, sand)
map level cell 8 legend { '.': empty, '#': wall } \"\"\"
#.
\"\"\"
map cave cell 8 tiles other legend { '.': rock } \"\"\"
.
\"\"\"
record Foe { name: text, hp: u8 }
record Bare { name: text }
var foes: Foe[4]
var bares: Bare[2]
var xs: u8[4]
var g: bool = false
var n: u8 = 0
";

fn with(body: &str) -> String {
    format!("{DECLS}{body}")
}

fn one(src: &str, starts: &str) {
    let got = all(src);
    assert_eq!(got.len(), 1, "{src}\n{got:#?}");
    assert!(got[0].starts_with(starts), "{got:#?}");
}

#[test]
fn the_declarations_check_clean() {
    let src = with(
        "proc p() {\n  settile(level, 1, 2, ts.wall)\n  settile(cave, 0, 0, other.sand)\n  let t = tile_at(level, 1, 2)\n  let s = props_at(level, 1, 2)\n  g = tile_at(level, 0, 0) == ts.door\n  center(\"hi\", 3)\n}\n",
    );
    assert_eq!(all(&src), Vec::<String>::new());
}

#[test]
fn tile_at_is_the_maps_tile_kind() {
    one(
        &with("proc p() {\n  let q: bool = tile_at(level, 1, 2)\n}\n"),
        "D-TYPE-MISMATCH: expected bool in local q, found ts.Tile (tile_at(level, 1, 2))",
    );
}

#[test]
fn a_tileset_member_is_its_tile_kind() {
    one(
        &with("proc p() {\n  let q: u8 = ts.wall\n}\n"),
        "D-TYPE-MISMATCH: expected u8 in local q, found ts.Tile (ts.wall)",
    );
}

#[test]
fn a_tileset_member_it_lacks_is_unknown() {
    let src = with("proc p() {\n  settile(level, 1, 2, ts.wal)\n}\n");
    assert_eq!(codes(&src), vec!["D-UNKNOWN-NAME"], "{:#?}", all(&src));
}

#[test]
fn tile_at_types_and_counts_its_arguments() {
    one(
        &with("proc p() {\n  let t = tile_at(level, true, 2)\n}\n"),
        "D-TYPE-MISMATCH: expected i16 in argument cx of tile_at, found bool (true)",
    );
    one(
        &with("proc p() {\n  let t = tile_at(level)\n}\n"),
        "D-ARG-COUNT: tile_at: nothing is passed for cx: i16, cy: i16",
    );
    one(
        &with("proc p() {\n  let t = tile_at(3, 1, 2)\n}\n"),
        "D-TYPE-MISMATCH: expected map in argument m of tile_at, found 3",
    );
}

#[test]
fn props_at_types_and_counts_its_arguments() {
    one(
        &with("proc p() {\n  let s = props_at(level, 1, false)\n}\n"),
        "D-TYPE-MISMATCH: expected i16 in argument cy of props_at, found bool (false)",
    );
    one(
        &with("proc p() {\n  let s = props_at(level, 1, 2, 3)\n}\n"),
        "D-ARG-COUNT: props_at takes 3 arguments; this call passes 4",
    );
}

#[test]
fn settile_types_its_coordinates() {
    let src = with("proc p() {\n  settile(level, true, false, ts.wall)\n}\n");
    assert_eq!(
        codes(&src),
        vec!["D-TYPE-MISMATCH", "D-TYPE-MISMATCH"],
        "{:#?}",
        all(&src)
    );
}

#[test]
fn settile_takes_the_map_and_four_arguments() {
    // The short form `settile(x, y, tile)` does not exist: its arguments
    // bind m, x and y, and the tile is missing.
    let got = all(&with("proc p() {\n  settile(1, 2, ts.wall)\n}\n"));
    assert!(
        got[0].starts_with("D-ARG-COUNT: settile: nothing is passed for tile, declared"),
        "{got:#?}"
    );
    assert!(
        got[1].starts_with("D-TYPE-MISMATCH: expected map in argument m of settile"),
        "{got:#?}"
    );
}

// clear_edits(m) (question 730 (b), applied provisionally, Ben leaning
// (b), not yet ruled): one map argument and no result, as settile's map.

#[test]
fn clear_edits_takes_a_map_and_has_no_result() {
    assert!(all(&with("proc p() {\n  clear_edits(level)\n}\n")).is_empty());
}

#[test]
fn clear_edits_of_a_number_is_a_mismatch() {
    one(
        &with("proc p() {\n  clear_edits(3)\n}\n"),
        "D-TYPE-MISMATCH: expected map in argument m of clear_edits",
    );
}

#[test]
fn clear_edits_writes_the_background_so_a_fn_may_not_call_it() {
    // It puts the map's logged cells back, on the screen too where the
    // scene shows the map: settile's effect.
    one(
        &with("fn f() -> u8 {\n  clear_edits(level)\n  return 1\n}\n"),
        "D-FN-IMPURE: fn f writes field background",
    );
}

#[test]
fn clear_edits_takes_one_argument() {
    one(
        &with("proc p() {\n  clear_edits(level, cave)\n}\n"),
        "D-ARG-COUNT: clear_edits takes 1 argument",
    );
}

#[test]
fn settiles_tile_is_of_the_maps_tileset() {
    one(
        &with("proc p() {\n  settile(level, 1, 2, 7)\n}\n"),
        "D-TYPE-MISMATCH: expected ts.Tile in argument tile of settile, found 7",
    );
    one(
        &with("proc p() {\n  settile(level, 1, 2, other.rock)\n}\n"),
        "D-TYPE-MISMATCH: expected ts.Tile in argument tile of settile, found other.Tile (other.rock)",
    );
    one(
        &with("proc p() {\n  settile(cave, 1, 2, ts.wall)\n}\n"),
        "D-TYPE-MISMATCH: expected other.Tile in argument tile of settile, found ts.Tile",
    );
}

#[test]
fn center_takes_two_arguments() {
    let src = with("proc p() {\n  center()\n}\n");
    assert_eq!(codes(&src), vec!["D-ARG-COUNT"], "{:#?}", all(&src));
}

#[test]
fn camera_is_a_v2() {
    one(
        &with("proc p() {\n  g = camera.x\n}\n"),
        "D-TYPE-MISMATCH: expected bool in var g, found px (camera.x)",
    );
    let src = with("proc p() {\n  camera.x = 4\n  let c: v2 = camera\n}\n");
    assert_eq!(all(&src), Vec::<String>::new());
}

#[test]
fn a_buttons_state_is_a_bool() {
    one(
        &with("proc p() {\n  n = held.left\n}\n"),
        "D-TYPE-MISMATCH: expected u8 in var n, found bool (held.left)",
    );
    one(
        &with("proc p() {\n  n = pressed.a\n}\n"),
        "D-TYPE-MISMATCH: expected u8 in var n, found bool (pressed.a)",
    );
    one(
        &with("proc p() {\n  n = released.start\n}\n"),
        "D-TYPE-MISMATCH: expected u8 in var n, found bool (released.start)",
    );
    let src = with("proc p() {\n  g = held.up || pressed.b || released.select\n}\n");
    assert_eq!(all(&src), Vec::<String>::new());
}

#[test]
fn a_button_that_does_not_exist_is_unknown() {
    let src = with("proc p() {\n  g = held.nosuch\n}\n");
    assert_eq!(codes(&src), vec!["D-UNKNOWN-NAME"], "{:#?}", all(&src));
}

#[test]
fn a_menus_result_is_a_choice() {
    one(
        &with("task t() {\n  let c = await menu [\"A\", \"B\"]\n  let k: u8 = c\n}\n"),
        "D-TYPE-MISMATCH: expected u8 in local k, found Choice (c)",
    );
    one(
        &with("task t() {\n  let c = await menu [\"A\", \"B\"]\n  g = c == .Back\n}\n"),
        "D-UNION-EQUALITY",
    );
    let src = with(
        "task t() {\n  let c = await menu [\"A\", \"B\"] wrap\n  if c is .Back { return }\n  match c {\n    .Pick(i) => { n = i }\n    .Back => {}\n  }\n}\n",
    );
    assert_eq!(all(&src), Vec::<String>::new());
}

#[test]
fn a_menus_items_and_says_text_are_texts() {
    one(
        &with("task t() {\n  let c = await menu [\"A\", true]\n}\n"),
        "D-TYPE-MISMATCH: expected text in argument item of menu, found bool (true)",
    );
    one(
        &with("task t() {\n  await say 5\n}\n"),
        "D-TYPE-MISMATCH: expected text in argument text of say, found 5",
    );
    let src = with("task t() {\n  await say \"hi {n}\"\n}\n");
    assert_eq!(all(&src), Vec::<String>::new());
}

#[test]
fn menu_targets_needs_a_name_and_an_hp() {
    one(
        &with("task t() {\n  let c = await menu targets bares\n}\n"),
        "D-TARGETS-SHAPE: menu targets bares: record Bare has no hp: u8 field",
    );
    let src = with("task t() {\n  let c = await menu targets foes axis vertical\n}\n");
    assert_eq!(all(&src), Vec::<String>::new());
}

#[test]
fn a_typed_index_is_no_bool() {
    one(
        &with("proc p() {\n  let i: foes.Index = true\n}\n"),
        "D-TYPE-MISMATCH: expected foes.Index in local i, found bool (true)",
    );
}

#[test]
fn a_literal_typed_index_must_be_in_range() {
    let src = with("proc p() {\n  let i: foes.Index = 3\n  n = foes[i].hp\n}\n");
    assert_eq!(all(&src), Vec::<String>::new());
    one(
        &with("proc p() {\n  let i: foes.Index = 4\n}\n"),
        "D-LITERAL-RANGE: 4 does not fit foes.Index (max 3) in i",
    );
}

#[test]
fn a_cast_gives_a_typed_index_and_arithmetic_a_u8() {
    one(
        &with("proc p() {\n  let b: bool = n as foes.Index\n}\n"),
        "D-TYPE-MISMATCH: expected bool in local b, found foes.Index (n as foes.Index)",
    );
    one(
        &with("proc p() {\n  let i = n as foes.Index\n  let b: bool = i + 1\n}\n"),
        "D-TYPE-MISMATCH: expected bool in local b, found u8 (i + 1)",
    );
    let src =
        with("proc p() {\n  let i = n as foes.Index\n  let m: u8 = i + 1\n  let w: u16 = i\n}\n");
    assert_eq!(all(&src), Vec::<String>::new());
}

#[test]
fn one_arrays_index_is_not_anothers() {
    one(
        &with("proc p() {\n  let i = n as bares.Index\n  let j: foes.Index = i\n}\n"),
        "D-TYPE-MISMATCH: expected foes.Index in local j, found bares.Index (i)",
    );
    one(
        &with("proc p() {\n  let j: foes.Index = n\n}\n"),
        "D-TYPE-MISMATCH: expected foes.Index in local j, found u8 (n)",
    );
}

#[test]
fn a_constant_index_outside_its_array_is_refused() {
    one(
        &with("proc p() {\n  n = xs[89]\n}\n"),
        "D-LITERAL-RANGE: 89 does not fit an index of xs (max 3) in xs[89]",
    );
    one(
        &with("proc p() {\n  xs[89] = 1\n}\n"),
        "D-LITERAL-RANGE: 89 does not fit an index of xs (max 3) in xs[89]",
    );
    one(
        &with("proc p() {\n  n = foes[89].hp\n}\n"),
        "D-LITERAL-RANGE: 89 does not fit an index of foes (max 3) in foes[89]",
    );
    one(
        &with("proc p() {\n  foes[89].hp = 1\n}\n"),
        "D-LITERAL-RANGE: 89 does not fit an index of foes (max 3) in foes[89]",
    );
    one(
        &with("proc p() {\n  n = xs[-1]\n}\n"),
        "D-LITERAL-RANGE: -1 does not fit an index of xs (max 3) in xs[-1]",
    );
}

#[test]
fn a_folded_constant_index_is_named_by_its_value() {
    one(
        &with("proc p() {\n  n = foes[2 + 2].hp\n}\n"),
        "D-LITERAL-RANGE: 4 does not fit an index of foes (max 3) in foes[2 + 2]",
    );
    one(
        &with("proc p() {\n  n = xs[0x10]\n}\n"),
        "D-LITERAL-RANGE: 16 does not fit an index of xs (max 3) in xs[0x10]",
    );
}

#[test]
fn a_cameras_member_it_lacks_is_unknown_read_or_written() {
    let src = with("proc p() {\n  camera.z = 1\n  n = camera.w\n}\n");
    assert_eq!(
        codes(&src),
        vec!["D-UNKNOWN-NAME", "D-UNKNOWN-NAME"],
        "{:#?}",
        all(&src)
    );
}

#[test]
fn an_index_in_range_or_not_constant_is_not_refused() {
    let src = with(
        "proc p() {\n  n = xs[3]\n  xs[0] = 1\n  n = foes[3].hp\n  n = xs[n]\n  xs[n] = 2\n}\n",
    );
    assert_eq!(all(&src), Vec::<String>::new());
}

/// A parameter, a field and a union payload written `foes.Index` are typed
/// as a local's annotation is, whether the array is declared before or
/// after them (the written-type seam of symbols.rs).
#[test]
fn a_typed_index_in_a_parameter_a_field_and_a_payload_is_typed() {
    for src in [
        with("proc hit(t: foes.Index) {\n}\nproc p() {\n  hit(true)\n}\n"),
        format!(
            "proc hit(t: foes.Index) {{\n}}\nproc p() {{\n  hit(true)\n}}\n{}",
            with("")
        ),
        with("record Aim { t: foes.Index }\nproc p() {\n  let a = Aim(t: true)\n}\n"),
        with(
            "union Act { Fight(target: foes.Index), Run }\nproc p() {\n  let a: Act = .Fight(target: true)\n}\n",
        ),
        format!(
            "var cur: foes.Index = 0\nproc p() {{\n  cur = true\n}}\n{}",
            with("")
        ),
    ] {
        let got = all(&src);
        assert!(
            got.iter()
                .any(|d| d.starts_with("D-TYPE-MISMATCH: expected foes.Index")),
            "{src}\n{got:#?}"
        );
    }
}
