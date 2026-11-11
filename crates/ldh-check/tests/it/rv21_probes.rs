//! Probes from the independent review rv21 of c3ee989 (checker gap audit
//! unit 6: D-TILE-AT-TILESETS, D-TEMPLATE-HOLE-NOT-ADDRESSABLE,
//! D-SCENE-NOT-CURRENT and D-OPTIONAL-UNCHECKED). Each asserts the behavior
//! the design states; the ignored ones are red today, each with its reason.
//! Forms questions 220 to 223 leave silent are not probed as red.

use ldh_diag::{Code, Diagnostic};

fn checked(src: &str) -> Vec<Diagnostic> {
    let p = ldh_syntax::check("t.ldh", src);
    assert!(p.errors().is_empty(), "{src}\n{:?}", p.errors());
    ldh_check::check(&[p]).diagnostics
}

fn show(ds: &[Diagnostic]) -> Vec<String> {
    ds.iter()
        .map(|d| format!("{}: {} :{}", d.code.name(), d.message, d.primary.line))
        .collect()
}

/// Each diagnostic as `CODE: message :line`.
fn all(src: &str) -> Vec<String> {
    show(&checked(src))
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

// ---- D-OPTIONAL-UNCHECKED: idioms that must stay clean ----------------------

/// The spawn idioms a game author writes: `else { return }` then use, in a
/// loop and across waits (the binder is the reference itself); the same
/// name bound in two sibling blocks; `if let` with nested blocks; `!= none`
/// narrowing reaching a `repeat`, a `match`, a `race` and a `finally`
/// inside its block; an `&&` chain with the test first or last.
#[test]
fn idiomatic_spawn_uses_check_clean() {
    clean(&with(
        "task a() {
  let b = spawn Ball(pos: (8, 8)) else { return }
  b.vx = 1
  repeat 4 {
    b.vx += 1
    wait 1
  }
}
proc b2() {
  if flag {
    let b = spawn Shot(pos: (8, 8)) else { return }
    b.vx = 1
  } else {
    let b = spawn Shot(pos: (8, 8)) else { return }
    b.vx = 2
  }
}
proc c() {
  let s = spawn Shot(pos: (8, 8))
  if let t = s {
    t.vx = 1
    if flag {
      t.vx = 2
    }
  }
}
task d() {
  let s = spawn Shot(pos: (8, 8))
  if s != none {
    s.vx = 1
    repeat 3 {
      s.vx += 1
    }
    match g {
      0 => { s.vx = 0 }
      _ => { s.vx = 1 }
    }
    race {
      s.vx = 1
      wait 2
    } with {
      wait 3
    }
  }
}
proc e(b: Ball?, c: Ball?) {
  if b != none && flag {
    b.vx = 1
  }
  if flag && c != none && c.vx > 0 {
    c.vx = 1
  }
}
",
    ));
}

// ---- D-OPTIONAL-UNCHECKED: a field read in a condition ----------------------

/// 03 ▸ Optional references: "Reading a field through an un-narrowed `Kind?`
/// is D-OPTIONAL-UNCHECKED." `if s.vx > 0` reads a field of `s`, which no
/// form has narrowed; it tests `s.vx`, not `s` (Revision 57's silent side
/// is "a name once tested in any other way", `if b == none { return }`).
/// optional_flow.rs `if_stmt` adds every name the condition mentions to
/// `silenced` before it walks the condition (line 229), so the read in the
/// condition is never judged, and nor is any later access to `s`.
#[test]
#[ignore = "red: optional_flow.rs if_stmt silences every name its condition mentions before judging the condition's own field reads"]
fn a_field_read_in_an_if_condition_is_unchecked() {
    let got = all(&with(
        "proc a() {\n  let s = spawn Shot(pos: (8, 8))\n  if s.vx > 0 {\n    g = 1\n  }\n}\n",
    ));
    assert_eq!(got, vec![unchecked("s", "spawn in shots can fail", 12)]);
}

/// The same silencing hides every later access: `s` was never tested, so
/// the write after the `if` is unchecked too (each access is reported,
/// optional_flow.rs's own test `each_unchecked_access_is_reported`).
#[test]
#[ignore = "red: optional_flow.rs if_stmt silences s for the rest of the item once its condition mentions s.vx"]
fn a_field_read_in_a_condition_does_not_check_later_accesses() {
    let got = all(&with(
        "proc a() {\n  let s = spawn Shot(pos: (8, 8))\n  if s.vx > 0 {\n    g = 1\n  }\n  s.vx = 3\n}\n",
    ));
    assert_eq!(
        got,
        vec![
            unchecked("s", "spawn in shots can fail", 12),
            unchecked("s", "spawn in shots can fail", 15),
        ]
    );
}

/// `match t.vx`, an `if` expression's condition, a `while` condition: the
/// same read, silenced the same way (`visit` for MatchStmt and WhileStmt,
/// lines 119 to 128; `if_expr`, line 260).
#[test]
#[ignore = "red: optional_flow.rs silences the names a match scrutinee, a while condition or an if expression's condition mentions before judging them"]
fn a_field_read_as_a_scrutinee_or_loop_condition_is_unchecked() {
    let got = all(&with(
        "proc b(t: Ball?) {\n  match t.vx {\n    0 => { g = 1 }\n    _ => { g = 2 }\n  }\n}\nproc c(t: Ball?) {\n  let v: i8 = if t.vx > 0 { 1 } else { 2 }\n}\nproc d(t: Ball?) {\n  while t.vx > 0 max 4 {\n    g = 1\n  }\n}\n",
    ));
    assert_eq!(
        got,
        vec![
            unchecked("t", "its type is Ball?", 11),
            unchecked("t", "its type is Ball?", 17),
            unchecked("t", "its type is Ball?", 20),
        ]
    );
}

// ---- D-OPTIONAL-UNCHECKED: silence keyed by name ----------------------------

/// A `let` in a `match` arm is not a pattern of the match: its spawn result
/// is a fresh `Shot?`, written unchecked. optional_flow.rs `visit`
/// (MatchStmt, lines 131 to 141) silences the words of every `Pattern`
/// node among the match's descendants, which includes the pattern of each
/// `let` in an arm's body.
#[test]
#[ignore = "red: optional_flow.rs silences the words of every Pattern under a match, a let's pattern in an arm included"]
fn a_spawn_bound_in_a_match_arm_is_still_judged() {
    let got = all(&with(
        "proc m() {\n  match g {\n    0 => {\n      let b = spawn Shot(pos: (8, 8))\n      b.vx = 1\n    }\n    _ => { }\n  }\n}\n",
    ));
    assert_eq!(got, vec![unchecked("b", "spawn in shots can fail", 14)]);
}

/// Two sibling blocks may each bind `b` (only a nested one is
/// D-SHADOWS-LOCAL). The first is checked by `if let`; the second, a
/// different local holding a `Ball?` that nothing tests, is written
/// unchecked. `silenced` is a set of names per item (optional_flow.rs line
/// 42), so the first block's `if let … = b` silences the second `b`.
#[test]
#[ignore = "red: optional_flow.rs keys silenced by name, so a test of one local silences a different local of the same name in a sibling block"]
fn a_test_of_one_local_does_not_check_a_sibling_of_the_same_name() {
    let got = all(&with(
        "proc r2(c: Ball?) {\n  if flag {\n    let b = spawn Shot(pos: (8, 8))\n    if let k = b { k.vx = 1 }\n  }\n  if flag {\n    let b = c\n    b.vx = 2\n  }\n}\n",
    ));
    assert_eq!(got, vec![unchecked("b", "its type is Ball?", 17)]);
}

/// The reason names how *this* local may be none. `reasons` is keyed by
/// name and `bound` never clears an entry (optional_flow.rs lines 207 to
/// 213), so a sibling block's spawn into `shots` is blamed for a `b` that
/// holds the parameter `c`.
#[test]
#[ignore = "red: optional_flow.rs keeps a sibling block's spawn reason for a later local of the same name"]
fn the_reason_belongs_to_the_local_that_is_read() {
    let got = all(&with(
        "proc r(c: Ball?) {\n  if flag {\n    let b = spawn Shot(pos: (8, 8)) else { return }\n    b.vx = 1\n  } else {\n    let b = c\n    b.vx = 2\n  }\n}\n",
    ));
    assert_eq!(got, vec![unchecked("b", "its type is Ball?", 16)]);
}

// ---- D-SCENE-NOT-CURRENT ----------------------------------------------------

/// Handlers, a pool spawned by a top-level proc only Level calls, a test
/// that spawns the kind, scenes reached by `goto` (seamless too): every
/// actor here can be live only in Level.
#[test]
fn actors_live_only_in_their_scene_check_clean() {
    clean(
        "actor Coin 8x8 {
  on press a {
    Level.won = true
  }
}
actor Gem 8x8 {
  every frame {
    if Level.won { kill self }
  }
}
pool gems: Gem[4]
actor Bat 8x8 {
  every frame {
    Level.score += 1
  }
}
proc drop_gem() {
  spawn Gem(pos: (8, 8))
}
scene Title {
  on press start { goto Level }
}
scene Level {
  won: bool = false
  score: u8 = 0
  spawn Coin(pos: (8, 8))
  drop_gem()
  spawn Bat(pos: (8, 8))
  on press start { goto Level seamless }
}
scene Bonus {
  wait 1
  goto Level
}
test T1 \"level\" in Level {
  spawn Bat(pos: (8, 8))
}
",
    );
}

/// A misspelled scene field is one mistake: D-UNKNOWN-NAME with the
/// nearest field (08 style rule 3, one diagnostic per cause). Built,
/// scene_current.rs `scene_field` asks only that the base resolve to a
/// scene, so the same token also draws D-SCENE-NOT-CURRENT, which says
/// `Level.wno` exists in Level.
#[test]
#[ignore = "red: scene_current.rs judges a field the scene does not declare, beside D-UNKNOWN-NAME"]
fn a_misspelled_scene_field_is_only_unknown() {
    let src = "actor Coin 8x8 {\n  every frame {\n    Level.wno = true\n  }\n}\nscene Level {\n  won: bool = false\n  spawn Coin(pos: (8, 8))\n}\nscene Bonus {\n  spawn Coin(pos: (8, 8))\n}\n";
    assert_eq!(codes(src), vec![Code::UnknownName]);
}

/// The time to check `src`, the fastest of three.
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

/// `scenes` scenes, each calling one helper that spawns all 60 kinds, and
/// every kind naming S0's field: every scene holds every kind.
fn many_scenes(scenes: usize) -> String {
    let kinds = 60;
    let mut s = String::new();
    for k in 0..kinds {
        s.push_str(&format!(
            "actor K{k} 8x8 {{\n  every frame {{\n    if S0.f {{ kill self }}\n  }}\n}}\npool p{k}: K{k}[4]\n"
        ));
    }
    s.push_str("proc spawn_all() {\n");
    for k in 0..kinds {
        s.push_str(&format!("  spawn K{k}(pos: (8, 8))\n"));
    }
    s.push_str("}\n");
    for k in 0..scenes {
        s.push_str(&format!(
            "scene S{k} {{\n  f: bool = false\n  spawn_all()\n}}\n"
        ));
    }
    s
}

/// The builder's note: `Facts::held` costs scenes × reachable kinds. With
/// the kinds fixed, that is linear in the scenes; 40 scenes and 60 kinds
/// (a large real game) is the small case.
#[test]
#[ignore = "pre-release: a timing bound, which needs a quiet core"]
fn prerelease_many_scenes_holding_every_kind_are_linear_in_scenes() {
    let (small, large) = (many_scenes(40), many_scenes(160));
    assert_eq!(codes(&small).len(), 60);
    let (a, b) = (time(&small), time(&large));
    let a = a.max(std::time::Duration::from_millis(2));
    assert!(b.as_secs_f64() <= a.as_secs_f64() * 8.0, "{a:?} then {b:?}");
}

// ---- D-TILE-AT-TILESETS -----------------------------------------------------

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
";

/// Handles of one tileset through two layers of procs, labels out of
/// order on a proc of two map parameters, a default, and a `fn` returning
/// an element of a `let` array of one tileset: all clean.
#[test]
fn handles_of_one_tileset_through_layers_check_clean() {
    clean(&format!(
        "{MAPS}let SAME = [level1, level3]
proc inner(m: map) {{
  let t = tile_at(m, 1, 2)
  settile(m, 0, 0, forest.tree)
}}
proc mid(m: map) {{
  inner(m)
}}
proc outer(k: map, n: u8) {{
  mid(k)
}}
proc two(a: map, b: map) {{
  let t = tile_at(a, 0, 0)
  let u = tile_at(b, 0, 0)
}}
proc dflt(m: map = level3) {{
  let t = tile_at(m, 0, 0)
}}
fn pick(i: u8) -> map {{
  return SAME[i]
}}
scene Main {{
  outer(level1, 1)
  outer(level3, 2)
  two(b: level2, a: level1)
  dflt()
  dflt(level1)
  let t = tile_at(pick(0), 0, 0)
  let k = tile_at(SAME[1], 0, 0)
}}
"
    ));
}

/// An array of maps is not a map handle: passing the whole array is a type
/// error (expected map in argument m of tile_at, as `tile_at(5, 0, 0)`
/// already reports). tile_handles.rs `held` reads a bare top-level `let`
/// name as any of its elements (line 250), so `tile_at(LEVELS, 0, 0)` is
/// reported as D-TILE-AT-TILESETS, "LEVELS can hold level1 … and level2",
/// and nothing says the argument is not a map.
#[test]
#[ignore = "red: tile_handles.rs held reads an unindexed let array as a handle, and the checker does not refuse an array as tile_at's map"]
fn a_whole_array_of_maps_passed_as_a_handle_is_a_type_mismatch() {
    let src = format!(
        "{MAPS}let LEVELS = [level1, level2]\nproc a() {{\n  let t = tile_at(LEVELS, 0, 0)\n}}\n"
    );
    assert_eq!(codes(&src), vec![Code::TypeMismatch]);
}

/// A chain of `n` procs passing one `map` parameter down. Each round of
/// tile_handles.rs `solve` scans every slot and, in the HashMap's order,
/// may move the maps only one link, so the rounds grow with the chain:
/// measured 2026-11-11 with the release `ldh check`, 2,000 links 0.18 s
/// and 4,000 links 0.72 s (0.03 s with `props_at`, which skips the pass).
fn chain(n: usize) -> String {
    let mut s = String::from(MAPS);
    s.push_str("proc p0(m: map) {\n  let t = tile_at(m, 0, 0)\n}\n");
    for k in 1..n {
        s.push_str(&format!("proc p{k}(m: map) {{\n  p{}(m)\n}}\n", k - 1));
    }
    s.push_str(&format!(
        "scene Main {{\n  p{0}(level1)\n  p{0}(level2)\n}}\n",
        n - 1
    ));
    s
}

#[test]
#[ignore = "red: tile_handles.rs solve re-scans every slot each round, and a chain of n parameters takes up to n rounds"]
fn a_long_chain_of_map_parameters_settles_in_linear_time() {
    // Debug build, 2026-11-11: 500 then 4,000 links took 0.16 s then 8.7 s.
    let (small, large) = (chain(200), chain(1600));
    assert_eq!(codes(&small), vec![Code::TileAtTilesets]);
    let (a, b) = (time(&small), time(&large));
    let a = a.max(std::time::Duration::from_millis(2));
    assert!(
        b.as_secs_f64() <= a.as_secs_f64() * 16.0,
        "{a:?} then {b:?}"
    );
}

// ---- declaration order ------------------------------------------------------

/// Every use before its declaration (callers before callees, the scene
/// that spawns before the actor, maps before their tilesets): the same
/// two diagnostics as in source order.
#[test]
fn both_whole_program_rules_ignore_declaration_order() {
    let src = "scene Main {
  outer(level1)
  outer(level2)
}
scene Bonus {
  spawn Coin(pos: (8, 8))
}
proc outer(n: map) {
  probe(n)
}
proc probe(m: map) {
  let t = tile_at(m, 1, 2)
}
actor Coin 8x8 {
  every frame {
    Level.won = true
  }
}
scene Level {
  won: bool = false
  spawn Coin(pos: (8, 8))
}
map level1 cell 8 tiles forest legend { '.': grass } \"\"\"
.
\"\"\"
map level2 cell 8 tiles cave legend { '.': rock } \"\"\"
.
\"\"\"
tiles forest (grass, tree)
tiles cave (rock, mud)
";
    assert_eq!(
        all(src),
        vec![
            "D-TILE-AT-TILESETS: tile_at(m, …): m can hold level1 (tiles forest) and level2 (tiles cave); a tile kind needs one tileset :12",
            "D-SCENE-NOT-CURRENT: Coin can be spawned in Bonus, where Level.won does not exist :16",
        ]
    );
}

// ---- D-TEMPLATE-HOLE-NOT-ADDRESSABLE ----------------------------------------

/// Templates shown at once take any hole; stored ones take names, fields,
/// cells and constants; a hole calling a proc stays D-PROC-IN-EXPRESSION.
#[test]
fn shown_and_addressable_templates_check_clean() {
    clean(
        "var atk: u8 = 3
var xs: u8[4]
var i: u8 = 0
fn twice(n: u8) -> u8 {
  return n * 2
}
task tell(t: text) {
  await say t
}
scene Main {
  let a = \"{xs[i]} {atk} {xs[2]}\"
  await say \"{atk * 2} {twice(atk)}\"
  text \"{atk + 1}\" at (1, 1)
  await tell(\"{atk}\")
  await say a
}
",
    );
}

/// A task argument is stored by label as by position.
#[test]
fn a_labeled_task_argument_is_stored() {
    let got = all(
        "var atk: u8 = 3\nfn twice(n: u8) -> u8 {\n  return n * 2\n}\ntask tell(t: text) {\n  await say t\n}\nscene Main {\n  await tell(t: \"{twice(atk)}\")\n}\n",
    );
    assert_eq!(
        got,
        vec![
            "D-TEMPLATE-HOLE-NOT-ADDRESSABLE: template stored in parameter t of task tell has hole {twice(atk)}, which has no address :9"
        ]
    );
}
