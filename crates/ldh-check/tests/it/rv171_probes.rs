//! Review rv171's probes.

use ldh_diag::Diagnostic;

fn checked(src: &str) -> Vec<Diagnostic> {
    let parse = ldh_syntax::check("t.ldh", src);
    assert!(parse.errors().is_empty(), "{src}\n{:?}", parse.errors());
    let parses = [parse];
    ldh_check::check(&parses).diagnostics
}

fn names(src: &str) -> Vec<String> {
    checked(src)
        .iter()
        .map(|d| {
            format!(
                "{} {}:{} {}",
                d.code.name(),
                d.primary.line,
                d.primary.col,
                d.message
            )
        })
        .collect()
}

fn show(decls: &str, template: &str) -> String {
    format!("{decls}proc show() {{\n  text \"{template}\" at (0, 0)\n}}\n")
}

/// A width, `+` and `.N` on a bool are refused (a width takes a number).
#[test]
fn formats_on_a_bool_are_refused() {
    for h in ["{b:3}", "{b:03}", "{b:+}", "{b:.1}"] {
        let src = show("var b: bool = true\n", h);
        let got = names(&src);
        assert!(
            got.len() == 1 && got[0].starts_with("D-HOLE-FORMAT"),
            "{h}: {got:#?}"
        );
    }
}

/// `.N` reaches a v2's px component and a record's field.
#[test]
fn points_reach_aliases_components_and_fields() {
    let src = show(
        "record R { s: fx, p: v2 }\nvar r: R\nvar v: v2 = (1, 2)\n",
        "{r.s:.1}{v.x:.2}{r.p.y:.0}",
    );
    assert_eq!(names(&src), Vec::<String>::new());
}

// ---- D-INDEX-OF-EMPTY on a Row; orderings (c9047e26) ------------------------

fn codes(src: &str) -> Vec<String> {
    checked(src)
        .iter()
        .map(|d| format!("{} {}", d.code.name(), d.primary.line))
        .collect()
}

/// An empty table's Row in a scene's field, an actor's field, a record's
/// field, a parameter and an array.
#[test]
fn an_empty_tables_row_is_refused_wherever_written() {
    let src = "record R { a: u8 }
table tb: R (a) { }
record H { h: tb.Row }
actor A 8x8 { h: tb.Row }
proc f(h: tb.Row) { }
var o: tb.Row[2]
scene S {
  h: tb.Row
  wait 1
}
";
    let got = codes(src);
    let refused: Vec<_> = got
        .iter()
        .filter(|c| c.starts_with("D-INDEX-OF-EMPTY"))
        .collect();
    assert_eq!(refused.len(), 5, "{got:#?}");
}

/// An ordering of an index beside a plain integer, a literal or its own
/// collection's index stays clean (question 785: both options keep it).
#[test]
fn orderings_within_one_collection_stay_clean() {
    let src = "var xs: u8[4]
var i: xs.Index = 0
var j: xs.Index = 1
var n: u8 = 2
proc f() {
  if i < j { n = 1 }
  if i <= n { n = 1 }
  if 3 > i { n = 1 }
  if i >= j { n = 1 }
}
";
    assert_eq!(codes(src), Vec::<String>::new());
}

/// Two arrays' indexes under `<` are refused, as under `==`.
#[test]
fn an_ordering_of_two_arrays_indexes_is_refused() {
    let src = "var xs: u8[4]
var ys: u8[4]
var i: xs.Index = 0
var j: ys.Index = 1
var n: u8 = 2
proc f() {
  if i < j { n = 1 }
  if i == j { n = 1 }
  if i as u8 < j as u8 { n = 1 }
}
";
    assert_eq!(codes(src), vec!["D-TYPE-MISMATCH 7", "D-TYPE-MISMATCH 8"]);
}

// ---- W-KIND-NEVER-SPAWNED (715060c3) ----------------------------------------

fn kinds_warned(src: &str) -> Vec<String> {
    let sources = [ldh_check::SourceFile {
        name: "t.ldh".into(),
        text: src.into(),
    }];
    let ds = ldh_check::check_sources(&sources, &ldh_check::CheckOptions::default())
        .expect("no --target")
        .diagnostics;
    let errors: Vec<_> = ds
        .iter()
        .filter(|d| d.severity == ldh_diag::Severity::Error)
        .map(|d| format!("{}: {}", d.code.name(), d.message))
        .collect();
    assert!(errors.is_empty(), "{errors:?}\n{src}");
    ds.iter()
        .filter(|d| d.code == ldh_diag::Code::KindNeverSpawned)
        .map(|d| d.message.clone())
        .collect()
}

const SPARK: &str = "actor Spark 8x8 { }
pool sparks: Spark[2]
proc make() -> u8 {
  spawn Spark() in sparks else { return 0 }
  return 1
}
record Q { b: u8 = make() }
";

/// An actor's field written with no default starts at its type's
/// defaults (04 ▸ Power-on), so `Q.b`'s `make()` runs at each spawn of
/// Hero and spawns a Spark.
#[test]
fn a_kind_fields_implied_default_that_spawns_is_live() {
    let src = format!("{SPARK}actor Hero 8x8 {{ q: Q }}\nscene S {{ spawn Hero }}\nstart S\n");
    assert_eq!(kinds_warned(&src), Vec::<String>::new());
}

/// A scene's field with no default, likewise, at the scene's start.
#[test]
fn a_scene_fields_implied_default_that_spawns_is_live() {
    let src = format!("{SPARK}scene S {{\n  q: Q\n  wait 1\n}}\nstart S\n");
    assert_eq!(kinds_warned(&src), Vec::<String>::new());
}

/// A pool passed through two callees, from an actor's handler, and from a
/// task awaited in a `let`.
#[test]
fn pools_passed_onward_from_kinds_and_tasks_are_live() {
    let src = "protocol Ammo { hp: u8 }
actor Shot: Ammo 8x8 { hp: u8 = 1 }
actor Rock: Ammo 8x8 { hp: u8 = 1 }
proc fire(into: pool Ammo) { spawn Ammo() in into else { return } }
proc volley(into: pool Ammo) { fire(into) }
proc barrage(into: pool Ammo) { volley(into) }
task later(into: pool Ammo) -> u8 {
  wait 1
  barrage(into)
  return 1
}
pool shots: Shot[4]
pool rocks: Rock[4]
actor Hero 8x8 {
  on press a { barrage(shots) }
  loop { yield }
}
scene S {
  spawn Hero
  let r = await later(rocks)
  wait r
}
start S
";
    assert_eq!(kinds_warned(src), Vec::<String>::new());
}

/// A construction in a scene's code that leaves out `b` (the control).
#[test]
fn a_construction_in_a_scene_reaches_its_defaults() {
    let src = format!("{SPARK}scene S {{\n  let q = Q()\n  wait q.b\n}}\nstart S\n");
    assert_eq!(kinds_warned(&src), Vec::<String>::new());
}

/// n scenes each spawning Hero, whose script has n statements: the game
/// check's spawn walk once re-walked Hero's code once per scene.
fn many_scenes(n: usize) -> String {
    let mut s = String::from("var g: u8 = 0\nactor Hero 8x8 {\n");
    for i in 0..n {
        s.push_str(&format!("  g = {}\n", i % 200));
    }
    s.push_str("  loop { yield }\n}\n");
    for i in 0..n {
        let body = if std::env::var("RV171_NOSPAWN").is_ok() {
            "g = 1"
        } else {
            "spawn Hero"
        };
        s.push_str(&format!(
            "scene S{i} {{\n  {body}\n  loop {{ yield }}\n}}\n"
        ));
    }
    s.push_str("start S0\n");
    s
}

fn time_game(n: usize) -> std::time::Duration {
    let sources = [ldh_check::SourceFile {
        name: "t.ldh".into(),
        text: many_scenes(n),
    }];
    (0..2)
        .map(|_| {
            let start = std::time::Instant::now();
            let out = ldh_check::check_sources(&sources, &ldh_check::CheckOptions::default());
            let took = start.elapsed();
            std::hint::black_box(out.map(|o| o.diagnostics.len()).ok());
            took
        })
        .min()
        .unwrap()
}

/// Green since leaf Swijfa: each kind's code is summarized once (ldh-ir
/// spawns.rs ▸ `Spawns`).
#[test]
#[ignore = "pre-release: a timing bound, which needs a quiet core"]
fn prerelease_timing_rv171_game_check_is_linear_in_scenes_and_kind_code() {
    for n in [500, 2000] {
        let parse = ldh_syntax::check("t.ldh", &many_scenes(n));
        let parses = [parse];
        let start = std::time::Instant::now();
        std::hint::black_box(ldh_check::check(&parses).diagnostics.len());
        eprintln!("fragment check {n}: {:?}", start.elapsed());
    }
    let small = time_game(500);
    let big = time_game(2000);
    eprintln!(
        "500: {small:?}  2000: {big:?}  ratio {:.1}",
        big.as_secs_f64() / small.as_secs_f64()
    );
    assert!(big < small * 6, "500: {small:?}, 2000: {big:?}");
}
