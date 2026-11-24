//! D-TASK-NEVER-WAITS withholds its `task` → `proc` conversion where the
//! task's call is a record's or a union payload's whole field default that
//! a start outside every trail reaches (leaf `6na0mV`, after review rv251):
//! a top-level `var`'s start, a scene's map index, a legend spawn's
//! argument or a raster band. A proc a default reaches there is
//! D-PROC-IN-EXPRESSION (decl_calls.rs; question 558 (b)), so the
//! conversion was offered and `ldh fix` skipped it ("would introduce
//! D-PROC-IN-EXPRESSION"). The remedy names the move, and with the move
//! made the conversion applies. Where only a body constructs the record,
//! the default's whole call may stand as a proc's (question 413) and the
//! conversion stays.

use ldh_diag::{Code, Diagnostic};

use crate::support::{fix_one, fixed_clean};

const HEAD: &str = "game P { target: dmg, edition: 1 }\ntask t() -> u8 {\n  return 3\n}\n";

const RECORD: &str = "record R {\n  a: u8 = t()\n}\n";

const UNION: &str = "union U {\n  A(a: u8 = t()),\n  B\n}\n";

const MAPS: &str = "tiles ts (empty)\nmap l1 cell 8 legend { '.': empty } \"\"\"\n.\n\"\"\"\nmap l2 cell 8 legend { '.': empty } \"\"\"\n.\n\"\"\"\nlet LEVELS = [l1, l2]\n";

const SCENE: &str = "scene S {\n  wait 1\n}\nstart S\n";

const MOVE: &str =
    "move the call out of the default, then declare it proc and call it without await";

fn diagnostics(src: &str) -> Vec<Diagnostic> {
    let sources = [ldh_check::SourceFile {
        name: "a.ldh".to_owned(),
        text: src.to_owned(),
    }];
    ldh_check::check_sources(&sources, &ldh_check::CheckOptions::default())
        .expect("the target settles")
        .diagnostics
}

/// The one D-TASK-NEVER-WAITS of `rest` after the task, asserting that it
/// offers no conversion, that its message ends with `clause`, that its
/// remedy is the move, and that `ldh fix` attempts nothing.
#[track_caller]
fn withheld(rest: &str, clause: &str) {
    let src = format!("{HEAD}{rest}");
    let diags = diagnostics(&src);
    let theirs: Vec<&Diagnostic> = diags
        .iter()
        .filter(|d| d.code == Code::TaskNeverWaits)
        .collect();
    assert_eq!(theirs.len(), 1, "{src}\n{diags:#?}");
    let d = theirs[0];
    assert!(d.fixes.is_empty(), "a conversion is offered: {d:#?}");
    assert_eq!(
        d.message,
        format!("task t never reaches a wait on any path; not fixable: t() is called {clause}"),
        "{src}"
    );
    assert_eq!(d.remedy.as_deref(), Some(MOVE), "{src}");
    let report = fix_one(&src, &ldh_fix::FixOptions::default());
    assert!(report.applied.is_empty(), "{:?}", report.applied);
    assert!(
        report.skipped.is_empty(),
        "a conversion was attempted: {:?}",
        report.skipped
    );
}

#[test]
fn a_records_whole_default_a_vars_initializer_reaches_offers_no_conversion() {
    withheld(
        &format!("{RECORD}var g: R = R()\n{SCENE}"),
        "in the default of R.a, which var g's start runs",
    );
}

/// With no initializer a `var` starts at its type's defaults, "as if
/// written `R()`".
#[test]
fn a_records_whole_default_a_vars_type_reaches_offers_no_conversion() {
    withheld(
        &format!("{RECORD}var g: R\n{SCENE}"),
        "in the default of R.a, which var g's start runs",
    );
}

#[test]
fn a_payloads_whole_default_a_vars_start_reaches_offers_no_conversion() {
    withheld(
        &format!("{UNION}var g: U = .A()\n{SCENE}"),
        "in the default of U.A.a, which var g's start runs",
    );
}

#[test]
fn a_records_whole_default_a_map_index_reaches_offers_no_conversion() {
    withheld(
        &format!(
            "{RECORD}{MAPS}scene S {{\n  map LEVELS[R().a - 3]\n  loop {{ yield }}\n}}\nstart S\n"
        ),
        "in the default of R.a, which scene S's map index runs",
    );
}

#[test]
fn a_records_whole_default_a_legend_argument_reaches_offers_no_conversion() {
    withheld(
        &format!(
            "{RECORD}tiles ts (empty)\nactor K 8x8 {{\n  x: u8 = 0\n  loop {{ yield }}\n}}\n\
             map lvl cell 8 legend {{ '.': empty, 'k': empty spawn K(x: R().a) }} \"\"\"\n.k\n\"\"\"\n\
             scene S {{\n  map lvl\n  loop {{ yield }}\n}}\nstart S\n"
        ),
        "in the default of R.a, which a legend spawn's argument in map lvl runs",
    );
}

#[test]
fn a_records_whole_default_a_band_reaches_offers_no_conversion() {
    withheld(
        &format!("{RECORD}raster road scroll.x {{\n  lines 0..16: R().a + 1\n}}\n{SCENE}"),
        "in the default of R.a, which a band of raster road runs",
    );
}

/// A body reaching the same default too withholds nothing more: one place
/// where a proc cannot stand is enough.
#[test]
fn a_start_beside_a_bodys_construction_still_withholds_the_conversion() {
    withheld(
        &format!("{RECORD}var g: R = R()\nscene S {{\n  let r = R()\n  wait 1\n}}\nstart S\n"),
        "in the default of R.a, which var g's start runs",
    );
}

/// The remedy followed: the default made a constant and the call moved to
/// a script, the conversion applies and the game checks clean.
#[test]
fn the_move_made_the_conversion_applies() {
    fixed_clean(
        Code::TaskNeverWaits,
        &format!(
            "{HEAD}record R {{\n  a: u8 = 0\n}}\nvar g: R = R()\n\
             scene S {{\n  g.a = await t()\n  wait 1\n}}\nstart S\n"
        ),
    );
}

/// What must still convert, to a clean game: a bare statement, a whole
/// assignment, a record's whole default only a body constructs (question
/// 413), an actor's whole field default a legend's spawn sets, and a
/// record default reached through a parameter's default a body leaves out.
#[test]
fn a_default_no_start_reaches_keeps_its_conversion() {
    for rest in [
        "var n: u8 = 0\nscene S {\n  await t()\n  n = await t()\n  wait 1\n}\nstart S\n".to_owned(),
        format!("{RECORD}scene S {{\n  let r = R()\n  wait 1\n}}\nstart S\n"),
        format!("{UNION}scene S {{\n  let u: U = .A()\n  wait 1\n}}\nstart S\n"),
        "tiles ts (empty)\nactor K 8x8 {\n  x: u8 = t()\n  loop { yield }\n}\n\
         map lvl cell 8 legend { '.': empty, 'k': empty spawn K() } \"\"\"\n.k\n\"\"\"\n\
         scene S {\n  map lvl\n  loop { yield }\n}\nstart S\n"
            .to_owned(),
        format!(
            "{RECORD}var n: u8 = 0\nproc p(r: R = R()) {{\n  n = r.a\n}}\n\
             scene S {{\n  p()\n  wait 1\n}}\nstart S\n"
        ),
    ] {
        fixed_clean(Code::TaskNeverWaits, &format!("{HEAD}{rest}"));
    }
}
