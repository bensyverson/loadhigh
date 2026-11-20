//! Fixes of review rv21's findings in unit 6's passes (leaf `TyuGsy`):
//! the cases next to each probe in rv21_probes.rs, and the correct
//! programs each fix must leave clean (the `pin_` tests). For
//! D-OPTIONAL-UNCHECKED a false report on a correct program is far worse
//! than a miss, so the pins outnumber the reds.

use ldh_diag::{Code, Diagnostic};

fn checked(src: &str) -> Vec<Diagnostic> {
    let p = ldh_syntax::check("t.ldh", src);
    assert!(p.errors().is_empty(), "{src}\n{:?}", p.errors());
    ldh_check::check(&[p]).diagnostics
}

/// Each diagnostic as `CODE: message :line`.
fn all(src: &str) -> Vec<String> {
    checked(src)
        .iter()
        .map(|d| format!("{}: {} :{}", d.code.name(), d.message, d.primary.line))
        .collect()
}

fn clean(src: &str) {
    assert_eq!(all(src), Vec::<String>::new(), "{src}");
}

fn codes(src: &str) -> Vec<Code> {
    checked(src).iter().map(|d| d.code).collect()
}

/// A single kind Ball and a pooled kind Shot (lines 1 to 9).
const DECLS: &str = "actor Ball 8x8 {
  vx: i8 = 0
}
actor Shot 8x8 {
  vx: i8 = 0
}
pool shots: Shot[4]
var flag: bool = false
var g: i8 = 0
";

fn with(body: &str) -> String {
    format!("{DECLS}{body}")
}

fn unchecked(name: &str, reason: &str, line: usize) -> String {
    format!("D-OPTIONAL-UNCHECKED: {name} may be none here ({reason}) :{line}")
}

const BALL: &str = "its type is Ball?";

// ---- F1: a field read in a condition is not a test of the name -------------

#[test]
fn a_field_read_in_a_wait_until_is_unchecked() {
    let got = all(&with("task a(b: Ball?) {\n  wait until b.vx > 0\n}\n"));
    assert_eq!(got, vec![unchecked("b", BALL, 11)]);
}

#[test]
fn a_field_read_beside_an_or_without_a_test_is_unchecked() {
    let got = all(&with(
        "proc a(b: Ball?) {\n  if flag || b.vx > 0 {\n    g = 1\n  }\n}\n",
    ));
    assert_eq!(got, vec![unchecked("b", BALL, 11)]);
}

#[test]
fn a_field_read_in_an_else_if_condition_is_unchecked() {
    let got = all(&with(
        "proc a(b: Ball?) {\n  if flag {\n    g = 1\n  } else if b.vx > 0 {\n    g = 2\n  }\n}\n",
    ));
    assert_eq!(got, vec![unchecked("b", BALL, 13)]);
}

#[test]
fn a_field_read_beside_an_and_without_a_test_is_unchecked() {
    let got = all(&with(
        "proc a(b: Ball?) {\n  while flag && b.vx > 0 max 4 {\n    g = 1\n  }\n}\n",
    ));
    assert_eq!(got, vec![unchecked("b", BALL, 11)]);
}

/// The read before the test is unchecked; the test then narrows its own
/// block as before.
#[test]
fn a_field_read_in_a_condition_before_a_none_test_is_unchecked() {
    let got = all(&with(
        "proc a(b: Ball?) {\n  if b.vx > 0 {\n    g = 1\n  }\n  if let b {\n    b.vx = 1\n  }\n}\n",
    ));
    assert_eq!(got, vec![unchecked("b", BALL, 11)]);
}

#[test]
fn pin_a_field_read_in_a_condition_after_narrowing_checks_clean() {
    clean(&with(
        "proc a(b: Ball?) {\n  if let b {\n    if b.vx > 0 {\n      b.vx = 1\n    }\n    while b.vx > 0 max 4 {\n      b.vx -= 1\n    }\n    match b.vx {\n      0 => { g = 0 }\n      _ => { g = 1 }\n    }\n    let v: i8 = if b.vx > 0 { 1 } else { 2 }\n  }\n}\n",
    ));
}

#[test]
fn pin_a_field_read_after_an_early_exit_checks_clean() {
    clean(&with(
        "proc a(b: Ball?) {\n  guard let b else { return }\n  if b.vx > 0 {\n    b.vx = 1\n  }\n}\n",
    ));
}

/// A test narrows only what runs after it (rulings ▸ Forty-eighth round 7, leaf
/// `U2NIKF`): `c.vx > 0 || c == none` reads `c.vx` first. Before, this was
/// `pin_an_or_with_a_none_test_stays_silent`, clean.
#[test]
/// `||` narrowed its later operand until rulings ▸ Seventy-sixth round 1.
fn an_or_narrows_neither_operand() {
    let got = all(&with(
        "proc a(b: Ball?, c: Ball?) {\n  if b == none || b.vx > 0 {\n    g = 1\n  }\n  if c.vx > 0 || c == none {\n    g = 2\n  }\n}\n",
    ));
    assert_eq!(
        got,
        vec![unchecked("b", BALL, 11), unchecked("c", BALL, 14)]
    );
}

#[test]
/// An `&&` chain with a none test, until rulings ▸ Seventy-sixth round 1.
fn pin_a_chain_with_an_unwrap_checks_clean() {
    clean(&with(
        "proc a(b: Ball?, c: Ball?) {\n  if let b, b.vx > 0 {\n    b.vx = 1\n  }\n  if flag, let c, c.vx > 0, flag {\n    c.vx = 1\n  }\n}\n",
    ));
}

#[test]
/// `b.alive` is a test, no access; it narrowed until rulings ▸
/// Seventy-sixth round 1.
fn alive_in_a_condition_is_a_test_that_narrows_nothing() {
    let got = all(&with(
        "proc a(b: Ball?, c: Ball?) {\n  if b.alive && b.vx > 0 {\n    b.vx = 1\n  }\n  while c.alive max 4 {\n    c.vx = 1\n  }\n}\n",
    ));
    assert_eq!(
        got,
        vec![
            unchecked("b", BALL, 11),
            unchecked("b", BALL, 12),
            unchecked("c", BALL, 15)
        ]
    );
}

/// `wait until` and `while` narrow; after a match whose `none =>` arm falls
/// through, `d` may be none (question 223 ruled, leaf `U2NIKF`). Before,
/// this was `pin_a_name_tested_by_while_wait_or_match_checks_clean`, clean.
/// The `match d` with a falling-through `none =>` arm is an `if let d` now:
/// rulings ▸ Sixty-first round 1 refuses the arm.
#[test]
/// `wait until` and `while` tests narrowed until rulings ▸ Seventy-sixth
/// round 1; an `if let` unwraps its block alone.
fn a_name_tested_by_while_or_wait_is_unchecked_and_if_let_ends_with_its_block() {
    let got = all(&with(
        "task a(b: Ball?, c: Ball?, d: Ball?) {\n  wait until b != none\n  b.vx = 1\n  while c != none max 4 {\n    c.vx = 1\n    wait 1\n  }\n  if let d { d.vx = 1 }\n  if d.vx > 0 { g = 1 }\n}\n",
    ));
    assert_eq!(
        got,
        vec![
            unchecked("b", BALL, 12),
            unchecked("c", BALL, 14),
            unchecked("d", BALL, 18)
        ]
    );
}

/// `if let k = b` narrows its block only, so `b.vx` after it is judged;
/// `let j = c else { return }` narrows `c` after it (question 223 ruled,
/// leaf `U2NIKF`). Before, this was
/// `pin_if_let_and_let_else_values_then_used_check_clean`, clean.
#[test]
/// `let j = c else` narrowed `c` too until rulings ▸ Seventy-sixth round 1;
/// it binds `j` alone.
fn if_let_and_let_else_bind_their_new_name_alone() {
    let got = all(&with(
        "proc a(b: Ball?, c: Ball?) {\n  if let k = b {\n    if k.vx > 0 { k.vx = 1 }\n  }\n  b.vx = 2\n  let j = c else { return }\n  if j.vx > 0 { j.vx = 1 }\n  c.vx = 1\n}\n",
    ));
    assert_eq!(
        got,
        vec![unchecked("b", BALL, 14), unchecked("c", BALL, 17)]
    );
}

/// A call's argument proves nothing (question 223 ruled, leaf `U2NIKF`).
/// Before, this was `pin_a_name_passed_to_a_call_in_a_condition_stays_silent`,
/// clean.
#[test]
fn a_name_passed_to_a_call_in_a_condition_is_not_narrowed() {
    let got = all(&with(
        "fn near(b: Ball?) -> bool {\n  return flag\n}\nproc a(b: Ball?) {\n  if near(b) {\n    b.vx = 1\n  }\n}\n",
    ));
    assert_eq!(got, vec![unchecked("b", BALL, 15)]);
}

// ---- F2: only a match's own arm patterns are binders -----------------------

#[test]
fn a_spawn_bound_in_a_nested_block_of_a_match_arm_is_judged() {
    let got = all(&with(
        "proc m() {\n  match g {\n    0 => {\n      if flag {\n        let b = spawn Ball(pos: (8, 8))\n        b.vx = 1\n      }\n    }\n    _ => { }\n  }\n}\n",
    ));
    assert_eq!(got, vec![unchecked("b", "spawn of Ball can fail", 15)]);
}

/// Nested `match`es with `none =>` arms until rulings ▸ Sixty-first round
/// 1 refused the arm; nested `if let`s bind the same names now.
#[test]
fn pin_nested_unwrap_binders_check_clean() {
    clean(&with(
        "proc m(b: Ball?, c: Ball?) {\n  if let k = b {\n    k.vx = 1\n    if let j = c { j.vx = k.vx }\n  }\n}\n",
    ));
}

// ---- F3, F4: silence and reasons belong to one declaration -----------------

#[test]
fn an_early_exit_in_one_block_does_not_check_a_sibling_of_the_same_name() {
    let got = all(&with(
        "proc r(c: Ball?, d: Ball?) {\n  if flag {\n    let b = c\n    guard let b else { return }\n    b.vx = 1\n  } else {\n    let b = d\n    b.vx = 2\n  }\n}\n",
    ));
    assert_eq!(got, vec![unchecked("b", BALL, 17)]);
}

#[test]
/// An assignment narrowed `b` here until rulings ▸ Seventy-sixth round 1;
/// a `guard let` stands in for it.
fn an_unwrap_in_one_block_does_not_check_a_sibling_of_the_same_name() {
    let got = all(&with(
        "proc r(c: Ball?, f: Ball) {\n  if flag {\n    var b: Ball? = c\n    guard let b else { return }\n    b.vx = 1\n  }\n  if flag {\n    var b: Ball? = c\n    b.vx = 2\n  }\n}\n",
    ));
    assert_eq!(got, vec![unchecked("b", BALL, 18)]);
}

#[test]
fn pin_siblings_of_one_name_each_checked_stay_clean() {
    clean(&with(
        "proc r(c: Ball?, d: Ball?) {\n  if flag {\n    let b = c\n    guard let b else { return }\n    b.vx = 1\n  } else {\n    let b = d\n    if let k = b { k.vx = 2 }\n    if let b { b.vx = 3 }\n  }\n  repeat 2 {\n    let b = spawn Shot(pos: (8, 8)) else { return }\n    b.vx = 4\n  }\n}\n",
    ));
}

#[test]
fn pin_a_handler_local_is_not_its_owners() {
    clean(
        "actor Ball 8x8 {\n  vx: i8 = 0\n}\nactor Seeker 8x8 {\n  target: Ball? = none\n  let t = target\n  if t == none { return }\n  every frame {\n    let t = target\n    if let u = t { u.vx = 1 }\n  }\n}\n",
    );
}

// ---- F5: a field the scene does not declare is only unknown ----------------

#[test]
fn a_misspelled_scene_field_read_is_only_unknown() {
    let src = "actor Coin 8x8 {\n  every frame {\n    if Level.wno { kill self }\n  }\n}\nscene Level {\n  won: bool = false\n  spawn Coin(pos: (8, 8))\n}\nscene Bonus {\n  spawn Coin(pos: (8, 8))\n}\n";
    assert_eq!(codes(src), vec![Code::UnknownName]);
}

#[test]
fn pin_a_declared_scene_field_read_from_two_scenes_is_still_refused() {
    let src = "actor Coin 8x8 {\n  every frame {\n    if Level.won { kill self }\n    Level.won = true\n  }\n}\nscene Level {\n  won: bool = false\n  spawn Coin(pos: (8, 8))\n}\nscene Bonus {\n  spawn Coin(pos: (8, 8))\n}\n";
    // Once per actor and field since the Forty-seventh round 5 (leaf
    // `UdWh4z`); it was once per place.
    assert_eq!(codes(src), vec![Code::SceneNotCurrent]);
}

// ---- F6: a whole array of maps is not a map --------------------------------

const MAPS: &str = "tiles forest (grass, tree)
tiles cave (rock, mud)
map level1 cell 8 tiles forest legend { '.': grass } \"\"\"
.
\"\"\"
map level2 cell 8 tiles cave legend { '.': rock } \"\"\"
.
\"\"\"
map level3 cell 8 tiles forest legend { '.': tree } \"\"\"
.
\"\"\"
let LEVELS = [level1, level2]
let SAME = [level1, level3]
";

#[test]
fn a_whole_array_of_maps_is_a_type_mismatch_for_each_call() {
    let got = all(&format!(
        "{MAPS}proc a() {{\n  let t = tile_at(SAME, 0, 0)\n  settile(LEVELS, 0, 0, forest.grass)\n  let p = props_at(LEVELS, 0, 0)\n}}\n"
    ));
    // SAME's maps are all forest's, so its elements are `forest.Map`
    // (rulings ▸ Sixty-seventh round 9); LEVELS's two tilesets meet as `map`.
    assert_eq!(
        got,
        vec![
            "D-TYPE-MISMATCH: expected map in argument m of tile_at, found forest.Map[2] (SAME) :15",
            "D-TYPE-MISMATCH: expected map in argument m of settile, found map[2] (LEVELS) :16",
            "D-TYPE-MISMATCH: expected map in argument m of props_at, found map[2] (LEVELS) :17",
        ]
    );
}

#[test]
fn pin_an_element_of_an_array_of_maps_is_a_map() {
    clean(&format!(
        "{MAPS}proc a(i: u8) {{\n  let t = tile_at(SAME[i], 0, 0)\n  settile(SAME[1], 0, 0, forest.grass)\n  let p = props_at(LEVELS[i], 0, 0)\n  let q = props_at(level2, 1, 1)\n}}\n"
    ));
}

// ---- F7: map parameters settle by a worklist -------------------------------
// The worklist is retired with the handle analysis (rulings ▸ Sixty-seventh
// round 9): a bare `map` parameter is refused by its type in a program of
// two tilesets, and a diamond of `forest.Map` parameters checks clean.

#[test]
fn pin_map_parameters_through_a_diamond_of_two_tilesets_are_refused() {
    let got = all(&format!(
        "{MAPS}proc leaf(m: map) {{\n  let t = tile_at(m, 0, 0)\n}}\nproc l(m: map) {{\n  leaf(m)\n}}\nproc r(m: map) {{\n  leaf(m)\n}}\nproc top(a: map, b: map) {{\n  l(a)\n  r(b)\n}}\nscene Main {{\n  top(b: level2, a: level1)\n}}\n"
    ));
    assert_eq!(
        got,
        vec![
            "D-TILE-AT-TILESETS: tile_at(m, …): m is a map of any tileset (forest, cave); a tile kind needs one :15"
        ]
    );
}

#[test]
fn pin_map_parameters_through_a_diamond_of_one_tileset_check_clean() {
    clean(&format!(
        "{MAPS}proc leaf(m: forest.Map) {{\n  let t = tile_at(m, 0, 0)\n}}\nproc l(m: forest.Map) {{\n  leaf(m)\n}}\nproc r(m: forest.Map) {{\n  leaf(m)\n}}\nproc top(m: forest.Map) {{\n  l(m)\n  r(m)\n}}\nscene Main {{\n  top(level1)\n  r(level3)\n}}\n"
    ));
}

// ---- question 230: steps typed by tries, linear in locals -------------------

/// The fastest of three checks of `src`.
fn time(src: &str) -> std::time::Duration {
    let parses = [ldh_syntax::check("t.ldh", src)];
    assert!(parses[0].errors().is_empty(), "{:?}", parses[0].errors());
    (0..3)
        .map(|_| {
            let t = std::time::Instant::now();
            let _ = ldh_check::check(&parses);
            t.elapsed()
        })
        .min()
        .expect("three runs")
}

/// `n` counters, each from 200 and stepped down twice, so each is tried
/// as `u8`, `u16` and `i16` (leaf `q7cxbM`): one walk, at most six tries
/// per local over its own steps.
#[test]
#[ignore = "pre-release: a timing bound, which needs a quiet core"]
fn prerelease_timing_many_stepped_locals_are_linear() {
    let mk = |n: usize| {
        let mut s = String::from("proc p() {\n");
        for k in 0..n {
            s.push_str(&format!(
                "  var k{k} = 200\n  k{k} = k{k} - 1\n  k{k} = (k{k} - 1) % 7\n"
            ));
        }
        s.push_str("}\n");
        s
    };
    let (small, large) = (mk(250), mk(2000));
    assert!(!codes(&small).contains(&Code::AnnotationNeeded));
    let (a, b) = (time(&small), time(&large));
    let a = a.max(std::time::Duration::from_millis(2));
    assert!(
        b.as_secs_f64() <= a.as_secs_f64() * 16.0,
        "{a:?} then {b:?}"
    );
}
