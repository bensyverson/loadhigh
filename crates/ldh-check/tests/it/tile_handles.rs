//! D-TILE-AT-TILESETS (03 ▸ Asset handles; 08; checker gap audit unit 6,
//! leaf `6rUrBq`): `tile_at` and `settile` through a map handle (a `map`
//! parameter, `Level.map`, bare `map` in a scene, a `fn`'s result, an
//! element of a top-level `let` array of maps) need every map the handle
//! can hold to share one tileset; `props_at` needs none.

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

/// Two tilesets and a map of each, a third map of the first tileset, and
/// a map whose tileset is unknown (its legend names no kind).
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

const REMEDY: &str = "split the set, or use props_at, which needs none";

#[test]
fn a_parameter_called_with_maps_of_two_tilesets_is_refused() {
    let src = with(
        "proc probe(m: map) {\n  let t = tile_at(m, 1, 2)\n}\nscene Main {\n  probe(level1)\n  probe(level2)\n}\n",
    );
    assert_eq!(
        all(&src),
        vec![format!(
            "13:19 D-TILE-AT-TILESETS: tile_at(m, …): m can hold level1 (tiles forest) and level2 (tiles cave); a tile kind needs one tileset | {REMEDY}"
        )]
    );
}

fn msg(at: &str, call: &str, map: &str) -> String {
    format!(
        "{at} D-TILE-AT-TILESETS: {call}({map}, …): {map} can hold level1 (tiles forest) and level2 (tiles cave); a tile kind needs one tileset | {REMEDY}"
    )
}

#[test]
fn settile_through_a_mixed_parameter_is_refused() {
    let src = with(
        "proc probe(m: map) {\n  settile(m, 1, 2, forest.tree)\n}\nscene Main {\n  probe(level1)\n  probe(level2)\n}\n",
    );
    assert_eq!(all(&src), vec![msg("13:11", "settile", "m")]);
}

#[test]
fn a_named_argument_counts_as_a_map_the_parameter_holds() {
    let src = with(
        "proc probe(m: map) {\n  let t = tile_at(m, 1, 2)\n}\nscene Main {\n  probe(m: level1)\n  probe(m: level2)\n}\n",
    );
    assert_eq!(all(&src), vec![msg("13:19", "tile_at", "m")]);
}

#[test]
fn a_parameter_passed_on_holds_what_its_callers_pass() {
    let src = with(
        "proc probe(m: map) {\n  let t = tile_at(m, 1, 2)\n}\nproc outer(n: map) {\n  probe(n)\n}\nscene Main {\n  outer(level1)\n  outer(level2)\n}\n",
    );
    assert_eq!(all(&src), vec![msg("13:19", "tile_at", "m")]);
}

#[test]
fn a_scene_map_chosen_from_a_let_array_is_refused_from_outside() {
    let src = with(
        "let LEVELS = [level1, level2]\nvar stage: u8 = 0\nactor Hero 8x8 {\n  every frame {\n    let t = tile_at(Level.map, 1, 2)\n  }\n}\nscene Level {\n  map LEVELS[stage]\n  spawn Hero(pos: (8, 8))\n}\n",
    );
    assert_eq!(all(&src), vec![msg("16:21", "tile_at", "Level.map")]);
}

#[test]
fn bare_map_in_a_scene_shown_from_a_let_array_is_refused() {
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
fn a_fn_returning_maps_of_two_tilesets_is_refused() {
    let src = with(
        "var stage: u8 = 0\nfn pick() -> map {\n  if stage == 0 { return level1 }\n  return level2\n}\nproc p() {\n  let t = tile_at(pick(), 1, 2)\n}\n",
    );
    assert_eq!(all(&src), vec![msg("18:19", "tile_at", "pick()")]);
}

#[test]
fn pin_maps_of_one_tileset_check_clean() {
    // level3's tileset is forest, by its legend.
    let src = with(
        "proc probe(m: map) {\n  let t = tile_at(m, 1, 2)\n  settile(m, 0, 0, forest.tree)\n}\nscene Main {\n  probe(level1)\n  probe(level3)\n}\n",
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
fn pin_a_parameter_never_called_or_called_with_one_map_checks_clean() {
    let src = with(
        "proc probe(m: map) {\n  let t = tile_at(m, 1, 2)\n}\nproc lone(m: map) {\n  let t = tile_at(m, 1, 2)\n}\nscene Main {\n  probe(level2)\n}\n",
    );
    assert_eq!(all(&src), Vec::<String>::new());
}

#[test]
fn pin_a_handle_from_an_untraced_source_adds_no_tileset() {
    // A local, a var and a field are not followed: only level1 is known.
    let src = with(
        "var kept: map = level2\nproc probe(m: map) {\n  let t = tile_at(m, 1, 2)\n}\nscene Main {\n  let k = level2\n  probe(level1)\n  probe(k)\n  probe(kept)\n}\n",
    );
    assert_eq!(all(&src), Vec::<String>::new());
}

#[test]
fn pin_a_parameter_passed_around_a_cycle_terminates() {
    // Recursion is refused, but the handle analysis must still end on it.
    let src = with(
        "proc probe(m: map, n: u8) {\n  let t = tile_at(m, 1, 2)\n  if n > 0 { probe(m, n - 1) }\n}\nscene Main {\n  probe(level1, 3)\n}\n",
    );
    assert_eq!(
        all(&src),
        vec![
            "12:6 D-RECURSION: proc probe calls itself via probe | use a loop with a bound, or a ring"
        ]
    );
}

#[test]
fn a_cycle_of_parameters_still_gathers_every_callers_map() {
    let src = with(
        "proc probe(m: map, n: u8) {\n  let t = tile_at(m, 1, 2)\n  if n > 0 { probe(m, n - 1) }\n}\nscene Main {\n  probe(level1, 3)\n  probe(level2, 3)\n}\n",
    );
    assert_eq!(
        all(&src),
        vec![
            "12:6 D-RECURSION: proc probe calls itself via probe | use a loop with a bound, or a ring".to_owned(),
            msg("13:19", "tile_at", "m"),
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
