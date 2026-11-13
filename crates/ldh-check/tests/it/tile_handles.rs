//! D-TILE-AT-TILESETS (03 ▸ Asset handles; 08; rulings ▸ Sixty-seventh
//! round 9): in a program of several tilesets, `tile_at` and `settile`
//! through a bare `map` (a `map` parameter, `Level.map` or bare `map` of a
//! scene that can show maps of two tilesets, an element of a `let` array of
//! two tilesets' maps, a `fn` returning `map`) are refused by the handle's
//! type alone, whatever maps reach it; the same handle typed `forest.Map`
//! checks clean, and `props_at` needs no tileset. (Until the ruling, leaf
//! `6rUrBq` followed each handle to the maps it could hold, and refused it
//! only where two of those had two tilesets; the tests of that analysis
//! were rewritten here.)

fn all(src: &str) -> Vec<String> {
    let parse = ldh_syntax::check("t.ldh", src);
    assert!(parse.errors().is_empty(), "{src}\n{:?}", parse.errors());
    let parses = [parse];
    ldh_check::check(&parses)
        .diagnostics
        .iter()
        .map(|d| {
            format!(
                "{}:{} {}: {} | {}",
                d.primary.line,
                d.primary.col,
                d.code.name(),
                d.message,
                d.remedy.as_deref().unwrap_or("")
            )
        })
        .collect()
}

/// Two tilesets and a map of each, a third map of the first tileset by its
/// legend.
const DECLS: &str = "tiles forest (grass, tree)
tiles cave (rock, mud)
map level1 cell 8 tiles forest legend { '.': grass } \"\"\"
.
\"\"\"
map level2 cell 8 tiles cave legend { '.': rock } \"\"\"
.
\"\"\"
map level3 cell 8 legend { '.': tree } \"\"\"
.
\"\"\"
";

fn with(body: &str) -> String {
    format!("{DECLS}{body}")
}

const REMEDY: &str =
    "write the handle's type as forest.Map, naming its tileset, or use props_at, which needs none";

fn msg(at: &str, call: &str, map: &str) -> String {
    format!(
        "{at} D-TILE-AT-TILESETS: {call}({map}, …): {map} is a map of any tileset (forest, cave); a tile kind needs one | {REMEDY}"
    )
}

#[test]
fn a_map_parameter_is_refused_whatever_its_callers_pass() {
    // One caller passing a forest map, or none at all: the type decides.
    let src = with(
        "proc probe(m: map) {\n  let t = tile_at(m, 1, 2)\n}\nproc lone(m: map) {\n  let t = tile_at(m, 1, 2)\n}\nscene Main {\n  probe(level1)\n}\n",
    );
    assert_eq!(
        all(&src),
        vec![msg("13:19", "tile_at", "m"), msg("16:19", "tile_at", "m")]
    );
}

#[test]
fn settile_through_a_map_parameter_is_refused() {
    let src = with("proc probe(m: map) {\n  settile(m, 1, 2, forest.tree)\n}\n");
    assert_eq!(all(&src), vec![msg("13:11", "settile", "m")]);
}

#[test]
fn a_handle_named_by_label_is_judged_by_its_type() {
    let src = with("proc probe(m: map) {\n  let t = tile_at(m: m, cx: 1, cy: 2)\n}\n");
    assert_eq!(all(&src), vec![msg("13:22", "tile_at", "m")]);
}

#[test]
fn a_scene_map_chosen_from_a_let_array_of_two_tilesets_is_refused_from_outside() {
    let src = with(
        "let LEVELS = [level1, level2]\nvar stage: u8 = 0\nactor Hero 8x8 {\n  every frame {\n    let t = tile_at(Level.map, 1, 2)\n  }\n}\nscene Level {\n  map LEVELS[stage]\n  spawn Hero(pos: (8, 8))\n}\n",
    );
    assert_eq!(all(&src), vec![msg("16:21", "tile_at", "Level.map")]);
}

#[test]
fn bare_map_in_a_scene_shown_from_a_let_array_of_two_tilesets_is_refused() {
    let src = with(
        "let LEVELS = [level1, level2]\nvar stage: u8 = 0\nscene Level {\n  map LEVELS[stage]\n  let t = tile_at(map, 1, 2)\n}\n",
    );
    assert_eq!(all(&src), vec![msg("16:19", "tile_at", "map")]);
}

#[test]
fn an_element_of_a_let_array_of_two_tilesets_is_refused() {
    let src = with(
        "let LEVELS = [level1, level2]\nproc p(i: u8) {\n  let t = tile_at(LEVELS[i], 1, 2)\n}\n",
    );
    assert_eq!(all(&src), vec![msg("14:19", "tile_at", "LEVELS[i]")]);
}

#[test]
fn a_fn_returning_a_bare_map_is_refused() {
    let src = with(
        "var stage: u8 = 0\nfn pick() -> map {\n  if stage == 0 { return level1 }\n  return level3\n}\nproc p() {\n  let t = tile_at(pick(), 1, 2)\n}\n",
    );
    assert_eq!(all(&src), vec![msg("18:19", "tile_at", "pick()")]);
}

#[test]
fn pin_every_handle_form_typed_by_its_tileset_checks_clean() {
    let src = with(
        "let WOODS = [level1, level3]\nlet TYPED: forest.Map[2] = [level1, level3]\nvar stage: u8 = 0\nfn pick() -> forest.Map {\n  return WOODS[stage]\n}\nproc probe(m: forest.Map) {\n  let t = tile_at(m, 1, 2)\n  settile(m, 0, 0, forest.tree)\n  let u = tile_at(pick(), 0, 0)\n  let v = tile_at(WOODS[stage], 0, 0)\n  let w = tile_at(TYPED[stage], 0, 0)\n}\nactor Hero 8x8 {\n  every frame {\n    let t = tile_at(Level.map, 1, 2)\n  }\n}\nscene Level {\n  map WOODS[stage]\n  spawn Hero(pos: (8, 8))\n  let t = tile_at(map, 1, 2)\n  probe(level1)\n  probe(level3)\n}\n",
    );
    assert_eq!(all(&src), Vec::<String>::new());
}

#[test]
fn pin_props_at_needs_no_one_tileset() {
    let src = with(
        "proc probe(m: map) {\n  let p = props_at(m, 1, 2)\n}\nscene Main {\n  probe(level1)\n  probe(level2)\n}\n",
    );
    assert_eq!(all(&src), Vec::<String>::new());
}

#[test]
fn pin_a_typed_handle_passed_around_a_cycle_is_judged_once() {
    // Recursion is refused; the handle's type needs no analysis to end.
    let src = with(
        "proc probe(m: forest.Map, n: u8) {\n  let t = tile_at(m, 1, 2)\n  if n > 0 { probe(m, n - 1) }\n}\nscene Main {\n  probe(level1, 3)\n}\n",
    );
    assert_eq!(
        all(&src),
        vec![
            "12:6 D-RECURSION: proc probe calls itself via probe | use a loop with a bound, or a ring"
        ]
    );
}

#[test]
fn pin_a_scene_of_one_map_checks_clean_from_outside_and_inside() {
    let src = with(
        "actor Hero 8x8 {\n  every frame {\n    let t = tile_at(Level.map, 1, 2)\n  }\n}\nscene Level {\n  map level1\n  spawn Hero(pos: (8, 8))\n  let t = tile_at(map, 1, 2)\n}\n",
    );
    assert_eq!(all(&src), Vec::<String>::new());
}

#[test]
fn pin_a_map_parameter_in_a_program_of_one_tileset_checks_clean() {
    let src = "tiles forest (grass, tree)\nmap level1 cell 8 tiles forest legend { '.': grass } \"\"\"\n.\n\"\"\"\nproc probe(m: map) {\n  let t = tile_at(m, 1, 2)\n  settile(m, 0, 0, forest.tree)\n}\n";
    assert_eq!(all(src), Vec::<String>::new());
}
