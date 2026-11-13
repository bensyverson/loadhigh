//! Rulings ▸ Forty-seventh round 5 to 7 (questions 234 to 236; leaf
//! `UdWh4z`): D-SCENE-NOT-CURRENT once per actor and scene field, and
//! D-TILE-AT-TILESETS once per handle and callable, at the first place,
//! counting the others; D-OPTIONAL-UNCHECKED still at every access; and
//! the remedies of D-TEMPLATE-HOLE-NOT-ADDRESSABLE and D-OPTIONAL-UNCHECKED
//! where their first wording cannot be followed.

use ldh_diag::Diagnostic;

fn checked(src: &str) -> Vec<Diagnostic> {
    let p = ldh_syntax::check("t.ldh", src);
    assert!(p.errors().is_empty(), "{src}\n{:?}", p.errors());
    ldh_check::check(&[p]).diagnostics
}

/// Each diagnostic as `CODE: message | remedy :line`.
fn all(src: &str) -> Vec<String> {
    checked(src)
        .iter()
        .map(|d| {
            format!(
                "{}: {} | {} :{}",
                d.code.name(),
                d.message,
                d.remedy.as_deref().unwrap_or(""),
                d.primary.line
            )
        })
        .collect()
}

// ---- ruling 5: once per cause ------------------------------------------------

const SCENE_REMEDY: &str =
    "move the field to a program-wide var, or read it only from Level's own code";

#[test]
fn a_scene_field_named_at_three_places_is_reported_once() {
    let got = all(
        "actor Coin 8x8 {\n  every frame {\n    if Level.won { kill self }\n    Level.won = true\n  }\n  on press a {\n    Level.won = false\n  }\n}\nscene Level {\n  won: bool = false\n  spawn Coin(pos: (8, 8))\n}\nscene Bonus {\n  spawn Coin(pos: (8, 8))\n}\n",
    );
    assert_eq!(
        got,
        vec![format!(
            "D-SCENE-NOT-CURRENT: Coin can be spawned in Bonus, where Level.won does not exist; and 2 more places in actor Coin | {SCENE_REMEDY} :3"
        )]
    );
}

#[test]
fn two_fields_and_two_actors_are_four_causes() {
    let got = all(
        "actor Coin 8x8 {\n  every frame {\n    Level.won = true\n    Level.score += 1\n    Level.won = false\n  }\n}\nactor Gem 8x8 {\n  every frame {\n    Level.won = true\n    Level.score += 1\n  }\n}\nscene Level {\n  won: bool = false\n  score: u8 = 0\n  spawn Coin(pos: (8, 8))\n  spawn Gem(pos: (8, 8))\n}\nscene Bonus {\n  spawn Coin(pos: (8, 8))\n  spawn Gem(pos: (8, 8))\n}\n",
    );
    assert_eq!(
        got,
        vec![
            format!(
                "D-SCENE-NOT-CURRENT: Coin can be spawned in Bonus, where Level.won does not exist; and 1 more place in actor Coin | {SCENE_REMEDY} :3"
            ),
            format!(
                "D-SCENE-NOT-CURRENT: Coin can be spawned in Bonus, where Level.score does not exist | {SCENE_REMEDY} :4"
            ),
            format!(
                "D-SCENE-NOT-CURRENT: Gem can be spawned in Bonus, where Level.won does not exist | {SCENE_REMEDY} :10"
            ),
            format!(
                "D-SCENE-NOT-CURRENT: Gem can be spawned in Bonus, where Level.score does not exist | {SCENE_REMEDY} :11"
            ),
        ]
    );
}

const MAPS: &str = "tiles forest (grass, tree)
tiles cave (rock, mud)
map level1 cell 8 tiles forest legend { '.': grass } \"\"\"
.
\"\"\"
map level2 cell 8 tiles cave legend { '.': rock } \"\"\"
.
\"\"\"
";

// The wording of rulings ▸ Sixty-seventh round 9: the handle is judged by its
// type (a bare `map` of any tileset), not by the maps passed to it.
const TILE_REMEDY: &str =
    "write the handle's type as forest.Map, naming its tileset, or use props_at, which needs none";

#[test]
fn a_handle_used_at_three_places_in_one_proc_is_reported_once() {
    let got = all(&format!(
        "{MAPS}proc probe(m: map) {{\n  let t = tile_at(m, 0, 0)\n  settile(m, 1, 1, forest.grass)\n  let u = tile_at(m, 2, 2)\n}}\nscene Main {{\n  probe(level1)\n  probe(level2)\n}}\n"
    ));
    assert_eq!(
        got,
        vec![format!(
            "D-TILE-AT-TILESETS: tile_at(m, …): m is a map of any tileset (forest, cave); a tile kind needs one; and 2 more places in proc probe | {TILE_REMEDY} :10"
        )]
    );
}

#[test]
fn two_handles_and_two_callables_are_separate_causes() {
    let got = all(&format!(
        "{MAPS}proc two(a: map, b: map) {{\n  let t = tile_at(a, 0, 0)\n  let u = tile_at(b, 0, 0)\n  let v = tile_at(a, 1, 1)\n}}\nproc other(a: map) {{\n  let t = tile_at(a, 0, 0)\n}}\nscene Main {{\n  two(level1, level1)\n  two(level2, level2)\n  other(level1)\n  other(level2)\n}}\n"
    ));
    let opts = "a map of any tileset (forest, cave); a tile kind needs one";
    assert_eq!(
        got,
        vec![
            format!(
                "D-TILE-AT-TILESETS: tile_at(a, …): a is {opts}; and 1 more place in proc two | {TILE_REMEDY} :10"
            ),
            format!("D-TILE-AT-TILESETS: tile_at(b, …): b is {opts} | {TILE_REMEDY} :11"),
            format!("D-TILE-AT-TILESETS: tile_at(a, …): a is {opts} | {TILE_REMEDY} :15"),
        ]
    );
}

// ---- ruling 6: a template's remedy where no let can stand before it -------

const TEMPLATE_FIXED: &str =
    "keep the value in a var, update it where atk changes, and name the var in the hole";

#[test]
fn a_top_level_template_is_told_to_keep_the_value_in_a_var() {
    let got = all(
        "var atk: u8 = 3\nvar msg: text = \"Hit for {atk * 2}!\"\nlet tag = \"x{atk + 1}\"\nscene Main {\n  await say msg\n}\n",
    );
    assert_eq!(
        got,
        vec![
            format!(
                "D-TEMPLATE-HOLE-NOT-ADDRESSABLE: template stored in msg has hole {{atk * 2}}, which has no address | {TEMPLATE_FIXED} :2"
            ),
            format!(
                "D-TEMPLATE-HOLE-NOT-ADDRESSABLE: template stored in tag has hole {{atk + 1}}, which has no address | {TEMPLATE_FIXED} :3"
            ),
        ]
    );
}

#[test]
fn a_field_default_template_is_told_to_keep_the_value_in_a_var() {
    let got = all("var atk: u8 = 3\nactor Sign 8x8 {\n  label: text = \"{atk * 2}\"\n}\n");
    assert_eq!(
        got,
        vec![format!(
            "D-TEMPLATE-HOLE-NOT-ADDRESSABLE: template stored in label has hole {{atk * 2}}, which has no address | {TEMPLATE_FIXED} :3"
        )]
    );
}

#[test]
fn a_hole_reading_two_names_names_both() {
    let got = all("var atk: u8 = 3\nvar hp: u8 = 9\nvar msg: text = \"{atk + hp}\"\n");
    assert_eq!(
        got,
        vec![
            "D-TEMPLATE-HOLE-NOT-ADDRESSABLE: template stored in msg has hole {atk + hp}, which has no address | keep the value in a var, update it where atk or hp changes, and name the var in the hole :3"
        ]
    );
}

#[test]
fn pin_a_local_template_keeps_the_let_remedy() {
    let got = all(
        "var atk: u8 = 3\nscene Main {\n  let msg = \"Hit for {atk * 2}!\"\n  await say msg\n}\n",
    );
    assert_eq!(
        got,
        vec![
            "D-TEMPLATE-HOLE-NOT-ADDRESSABLE: template stored in msg has hole {atk * 2}, which has no address | let d = atk * 2 first :3"
        ]
    );
}

// ---- ruling 7: D-OPTIONAL-UNCHECKED's remedy where no spawn bound it ------
//
// Changed by leaf `VFAGKn` (rulings ▸ Forty-eighth round 22): once `if let
// b` and `guard let b` were built, every remedy leads with them; the new
// name ruling 7 asked for is no longer needed, since `if let b` is no
// shadow (Forty-seventh round 8). Changed again by leaf `5MZetN` (the
// optional-chaining design ▸ P10): a write's remedy offers its chain form
// first, then `if let b`; where a spawn bound the name the row's remedy
// stays first and the chain form follows.

const DECLS: &str = "actor Ball 8x8 {\n  vx: i8 = 0\n}\n";

#[test]
fn a_parameter_is_told_to_unwrap_it() {
    let got = all(&format!("{DECLS}proc p(b: Ball?) {{\n  b.vx = 1\n}}\n"));
    assert_eq!(
        got,
        vec![
            "D-OPTIONAL-UNCHECKED: b may be none here (its type is Ball?) | chain it, skipped when none: b?.vx = 1, or unwrap it: if let b { … } :5"
        ]
    );
}

#[test]
fn a_declared_optional_is_told_to_unwrap_it() {
    let got = all(&format!(
        "{DECLS}scene Main {{\n  var t: Ball? = none\n  t.vx = 2\n}}\n"
    ));
    assert_eq!(
        got,
        vec![
            "D-OPTIONAL-UNCHECKED: t may be none here (its type is Ball?) | chain it, skipped when none: t?.vx = 2, or unwrap it: if let t { … } :6"
        ]
    );
}

/// A parameter named `s` is unwrapped under its own name too.
#[test]
fn a_parameter_named_s_is_told_to_unwrap_s() {
    let got = all(&format!("{DECLS}proc p(s: Ball?) {{\n  s.vx = 1\n}}\n"));
    assert_eq!(
        got,
        vec![
            "D-OPTIONAL-UNCHECKED: s may be none here (its type is Ball?) | chain it, skipped when none: s?.vx = 1, or unwrap it: if let s { … } :5"
        ]
    );
}

#[test]
fn pin_a_spawned_local_keeps_the_spawn_remedy_at_every_access() {
    let got = all(&format!(
        "{DECLS}scene Main {{\n  let b = spawn Ball(pos: (8, 8))\n  b.vx = 2\n  b.vx = 3\n}}\n"
    ));
    let remedy = "unwrap it: if let b { … }, or guard let b else { … }, or use spawn … else { }, or chain it, skipped when none:";
    assert_eq!(
        got,
        vec![
            format!(
                "D-OPTIONAL-UNCHECKED: b may be none here (spawn of Ball can fail) | {remedy} b?.vx = 2 :6"
            ),
            format!(
                "D-OPTIONAL-UNCHECKED: b may be none here (spawn of Ball can fail) | {remedy} b?.vx = 3 :7"
            ),
        ]
    );
}
