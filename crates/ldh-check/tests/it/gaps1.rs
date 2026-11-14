//! Checker gaps, unit 1 (project/2026-11-10-checker-gap-audit.md; leaf
//! `GaU6rN`): an unknown field on a base whose type is known, a return's
//! value against the declared return type, D-TYPE-MISMATCH's remedy where
//! no `as` conversion exists (question 151), and the facts a place's base
//! leaves for the effects pass.

use ldh_diag::Diagnostic;

fn checked(src: &str) -> Vec<Diagnostic> {
    let parse = ldh_syntax::check("t.ldh", src);
    assert!(parse.errors().is_empty(), "{src}\n{:?}", parse.errors());
    let parses = [parse];
    ldh_check::check(&parses)
        .diagnostics
        .into_iter()
        // D-CHECKER-GAP stays filtered for a_return_that_fits_or_is_unknown_stays_legal: `t.Index`
        // of a table names no type (03 ▸ Tables gives `t.Row`), which today's walk leaves
        // Unknown and the elaborator refuses (question 432). These tests ask about the other codes.
        .filter(|d| d.code != ldh_diag::Code::CheckerGap)
        .collect::<Vec<_>>()
}

/// Each diagnostic as `CODE: message | remedy`.
fn all(src: &str) -> Vec<String> {
    checked(src)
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

const DECLS: &str = "record Stats { hp: u8, mp: u8 }\nenum Mood { calm, angry }\nactor Foe 8x8 {\n  hp: u8 = 1\n}\npool foes: Foe[4]\nscene Level {\n  won: bool = false\n  yield\n}\nvar r: Stats = Stats(hp: 1, mp: 2)\nvar n: u8 = 0\nvar g: u8 = 0\n";

fn in_proc(body: &str) -> Vec<String> {
    all(&format!("{DECLS}proc p() {{\n{body}}}\n"))
}

/// The one diagnostic `body` draws, which must be D-UNKNOWN-NAME with
/// `message`.
fn unknown_field(src: &str, message: &str) {
    let got = all(src);
    assert_eq!(got.len(), 1, "{src}\n{got:#?}");
    assert!(
        got[0].starts_with(&format!("D-UNKNOWN-NAME: {message} | ")),
        "{src}\n{got:#?}"
    );
}

#[test]
fn an_unknown_field_of_a_record_is_named_with_its_type() {
    let p = |b: &str| format!("{DECLS}proc p() {{\n{b}}}\n");
    unknown_field(&p("  r.nosuch = 1\n"), "Stats.nosuch is not declared");
    unknown_field(&p("  g = r.nosuch\n"), "Stats.nosuch is not declared");
    unknown_field(
        &p("  r.hq = 1\n"),
        "Stats.hq is not declared; nearest: Stats.hp",
    );
    unknown_field(
        &p("  let s: Stats = r\n  g = s.mq\n"),
        "Stats.mq is not declared; nearest: Stats.mp",
    );
}

#[test]
fn an_unknown_field_of_a_number_is_named_with_its_type() {
    let p = |b: &str| format!("{DECLS}proc p() {{\n{b}}}\n");
    unknown_field(&p("  n.nosuch = 1\n"), "u8.nosuch is not declared");
    unknown_field(&p("  g = n.nosuch\n"), "u8.nosuch is not declared");
}

#[test]
fn an_unknown_field_of_a_scene_is_named_with_the_scene() {
    let p = |b: &str| format!("{DECLS}proc p() {{\n{b}}}\n");
    unknown_field(&p("  Level.nosuch = 1\n"), "Level.nosuch is not declared");
    unknown_field(
        &p("  let b: bool = Level.wan\n"),
        "Level.wan is not declared; nearest: Level.won",
    );
}

#[test]
fn an_unknown_field_of_self_is_named_with_the_kind() {
    let src = |b: &str| format!("actor Hero 8x8 {{\n  hp: u8 = 1\n  {b}\n  yield\n}}\n");
    unknown_field(
        &src("self.hq = 2"),
        "Hero.hq is not declared; nearest: Hero.hp",
    );
    unknown_field(
        &src("let x: u8 = self.nosuch"),
        "Hero.nosuch is not declared",
    );
}

#[test]
fn an_unknown_field_of_a_pool_binder_is_named_with_the_kind() {
    let p = |b: &str| format!("{DECLS}proc p() {{\n{b}}}\n");
    unknown_field(
        &p("  for k in foes {\n    k.nosuch = 1\n  }\n"),
        "Foe.nosuch is not declared",
    );
    unknown_field(
        &p("  for k in foes {\n    g = k.hq\n  }\n"),
        "Foe.hq is not declared; nearest: Foe.hp",
    );
}

#[test]
fn known_fields_and_built_in_fields_stay_legal() {
    let body = "  r.hp = 1\n  g = r.mp\n  Level.won = true\n  for k in foes {\n    k.hp = 2\n    k.pos.x = 3\n    k.visible = false\n    let a: bool = k.alive\n  }\n  camera.x = 4\n";
    assert_eq!(in_proc(body), Vec::<String>::new());
    let actor = "actor Hero 8x8 {\n  hp: u8 = 1\n  self.hp = 2\n  self.pos.y = 3\n  self.flip = true\n  self.visible = true\n  yield\n}\n";
    assert_eq!(all(actor), Vec::<String>::new());
}

#[test]
fn a_field_of_a_base_of_unknown_type_stays_silent() {
    // A local from a bare literal stepped by a value that is no integer
    // stays untyped (question 230). This used `touch(&x)`, which rulings ▸
    // Forty-eighth round 1 (question 210) now types `x` by; one with no
    // other write is its literal type since rulings ▸ Forty-sixth round 6,
    // so `x.nosuch` there is D-UNKNOWN-NAME. `held.nosuch` was here until
    // unit 3 typed the buttons (gaps3.rs).
    let body = "  var x = 0\n  x = x + 0.5\n  g = x.nosuch\n  let q = self_like()\n";
    let got = all(&format!(
        "{DECLS}proc touch(inout v: u8) {{\n  v = 1\n}}\nfn self_like() -> foes.Index {{ return 0 }}\nproc p() {{\n{body}}}\n"
    ));
    let unknown: Vec<&String> = got
        .iter()
        .filter(|d| d.starts_with("D-UNKNOWN-NAME"))
        .collect();
    assert!(unknown.is_empty(), "{got:#?}");
}

// ---- a return's value --------------------------------------------------

#[test]
fn a_return_value_of_another_type_is_a_type_mismatch() {
    let got = all("fn f() -> u8 {\n  return true\n}\n");
    assert_eq!(got.len(), 1, "{got:#?}");
    assert!(
        got[0].starts_with("D-TYPE-MISMATCH: expected u8 in return of f, found bool (true) | "),
        "{got:#?}"
    );
    let got = all("enum Mood { calm, angry }\nfn f() -> Mood {\n  return Dir.up\n}\n");
    assert_eq!(got.len(), 1, "{got:#?}");
    assert!(
        got[0].starts_with("D-TYPE-MISMATCH: expected Mood in return of f, found Dir (Dir.up)"),
        "{got:#?}"
    );
}

#[test]
fn a_return_that_fits_or_is_unknown_stays_legal() {
    let ok = [
        "fn f() -> u8 {\n  return 3\n}\n",
        "enum Mood { calm, angry }\nfn f() -> Mood {\n  return .calm\n}\n",
        "fn f(b: bool) -> u8 {\n  return b as u8\n}\n",
        "fn f() -> u16 {\n  let a: u8 = 1\n  return a\n}\n",
        // A number is never a mismatch for a number; D-NARROWING names no
        // return among its places (08).
        "fn f(x: u8) -> u8 {\n  return x * 2\n}\n",
        "table t: R (n) {\n  A: 1\n}\nrecord R { n: u8 }\nfn f() -> t.Index {\n  return 0\n}\n",
        // An integer component of a `v2` is cast: rulings ▸ Fifty-ninth
        // round 2, an integer value never goes into `px` implicitly.
        "fn f() -> v2 {\n  let a: u8 = 1\n  return ((a as px) * 16, 8)\n}\n",
        "proc f() {\n  return\n}\n",
    ];
    for src in ok {
        assert_eq!(all(src), Vec::<String>::new(), "{src}");
    }
    // Uncast, the `u8` component is refused by that ruling; today's
    // checker accepts it until the cut-over.
    let uncast = "fn f() -> v2 {\n  let a: u8 = 1\n  return (a * 16, 8)\n}\n";
    let codes: Vec<String> = all(uncast)
        .iter()
        .map(|d| d.split(':').next().unwrap_or("").to_owned())
        .collect();
    assert_eq!(codes, vec!["D-TYPE-MISMATCH".to_owned()]);
}

// ---- the remedy where `as` cannot convert (question 151) ---------------

const NO_AS: &str = "write a value of Mood, or change the declaration";
const AS: &str = "convert it (as), or change the declaration";

fn remedy_of(body: &str) -> Vec<String> {
    in_proc(body)
        .into_iter()
        .filter(|d| d.starts_with("D-TYPE-MISMATCH"))
        .map(|d| d.split(" | ").nth(1).unwrap_or("").to_owned())
        .collect()
}

#[test]
fn two_enums_get_the_remedy_that_names_the_wanted_type() {
    assert_eq!(
        remedy_of("  var m: Mood = .calm\n  let d: Dir = .up\n  m = d\n"),
        vec![NO_AS]
    );
}

#[test]
fn an_integer_where_a_record_is_wanted_names_the_record() {
    assert_eq!(
        remedy_of("  r = 3\n"),
        vec!["write a value of Stats, or change the declaration"]
    );
}

#[test]
fn a_conversion_as_can_make_keeps_the_conversion_remedy() {
    assert_eq!(remedy_of("  var m: Mood = .calm\n  m = n\n"), vec![AS]);
    assert_eq!(remedy_of("  let b: bool = true\n  n = b\n"), vec![AS]);
}

#[test]
fn a_mismatch_with_no_conversion_has_no_fix() {
    let src =
        format!("{DECLS}proc p() {{\n  var m: Mood = .calm\n  let d: Dir = .up\n  m = d\n}}\n");
    let ds = checked(&src);
    assert!(ds.iter().all(|d| d.fixes.is_empty()), "{ds:?}");
}

// ---- place facts for the effects pass ----------------------------------

#[test]
fn a_place_base_records_its_type() {
    let src = format!("{DECLS}proc p() {{\n  r.hp = 1\n  n = 2\n}}\n");
    let parses = [ldh_syntax::check("t.ldh", &src)];
    let c = ldh_check::check(&parses);
    let at = |needle: &str| {
        let off = src.find(needle).unwrap();
        c.program
            .expr_types
            .iter()
            .filter(|(k, _)| k.start == off && k.kind == ldh_syntax::NodeKind::Place)
            .map(|(_, t)| t.to_string())
            .collect::<Vec<_>>()
    };
    assert_eq!(at("r.hp = 1"), vec!["Stats"]);
    assert_eq!(at("n = 2"), vec!["u8"]);
}

#[test]
fn self_and_camera_as_place_bases_resolve_as_built_ins() {
    let src = "actor Hero 8x8 {\n  self.flip = true\n  camera.x = 1\n  yield\n}\n";
    let parses = [ldh_syntax::check("t.ldh", src)];
    let c = ldh_check::check(&parses);
    let at = |needle: &str| {
        let off = src.find(needle).unwrap();
        c.program
            .resolutions
            .iter()
            .filter(|(k, _)| k.start == off && k.kind == ldh_syntax::NodeKind::Place)
            .map(|(_, r)| r.clone())
            .collect::<Vec<_>>()
    };
    use ldh_check::Resolution;
    assert_eq!(at("self.flip"), vec![Resolution::Builtin]);
    assert_eq!(at("camera.x"), vec![Resolution::Builtin]);
}
