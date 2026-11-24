//! D-TASK-NEVER-WAITS and D-FN-IMPURE withhold their conversion where the
//! only call stands in no body (leaf `yBwCvW`): a task's conversion to a
//! proc, and a fn's, would be refused at that call by D-PROC-IN-EXPRESSION,
//! so the remedy names the place to move the call out of and no fix is
//! offered. The same conversion is offered again once the call stands in a
//! body, which is the edit the remedy asks for.

use ldh_diag::{Code, Diagnostic};
use ldh_fix::FixOptions;

/// `src` after `ldh fix`, its applied and skipped changes.
fn fixed(src: &str) -> (String, Vec<String>, Vec<String>) {
    let r = crate::support::fix_one(src, &FixOptions::default());
    let after = crate::support::after(&r, "a.ldh").to_owned();
    let applied = r.applied.iter().map(|c| c.code.name().to_owned()).collect();
    let skipped = r
        .skipped
        .iter()
        .map(|s| s.change.code.name().to_owned())
        .collect();
    (after, applied, skipped)
}

fn diagnostics(src: &str) -> Vec<Diagnostic> {
    let sources = [ldh_check::SourceFile {
        name: "a.ldh".to_owned(),
        text: src.to_owned(),
    }];
    ldh_check::check_sources(&sources, &ldh_check::CheckOptions::default())
        .expect("the target settles")
        .diagnostics
}

fn of(diags: &[Diagnostic], code: Code) -> Vec<&Diagnostic> {
    diags.iter().filter(|d| d.code == code).collect()
}

/// A task whose only call stands in a raster band: no `task` → `proc` fix
/// is offered (it would be refused at the call), and the remedy asks to
/// move the call out of the band.
#[test]
fn a_band_only_task_offers_no_conversion() {
    let src = "game P { target: dmg, edition: 1 }\n\
               task arrive() -> u8 {\n  return 3\n}\n\
               raster wave scroll.y {\n  lines 0..8: arrive() as u8\n}\n\
               scene S {\n  raster wave\n  wait 1\n}\n\
               start S\n";
    let diags = diagnostics(src);
    let theirs = of(&diags, Code::TaskNeverWaits);
    assert_eq!(theirs.len(), 1, "{diags:#?}");
    let d = theirs[0];
    assert!(d.fixes.is_empty(), "a conversion is offered: {d:#?}");
    let remedy = d.remedy.as_deref().expect("a remedy");
    assert!(
        remedy.contains("raster band"),
        "the remedy does not name the call's place: {remedy}"
    );
    // And `ldh fix` attempts nothing, so nothing is skipped either.
    let (after, applied, skipped) = fixed(src);
    assert_eq!(after, src, "a fix changed the source");
    assert!(applied.is_empty(), "{applied:?}");
    assert!(
        skipped.is_empty(),
        "a conversion was attempted: {skipped:?}"
    );
}

/// The move the remedy asks for makes the conversion followable: with the
/// call in a scene's body, `ldh fix` makes the task a proc and drops the
/// `await` that stood before it.
#[test]
fn a_task_called_in_a_body_is_converted() {
    let src = "game P { target: dmg, edition: 1 }\n\
               task arrive() -> u8 {\n  return 3\n}\n\
               scene S {\n  let x = await arrive()\n  wait 1\n}\n\
               start S\n";
    let (after, applied, _) = fixed(src);
    assert_eq!(applied, vec!["D-TASK-NEVER-WAITS".to_owned()], "{after}");
    assert!(after.contains("proc arrive"), "{after}");
    assert!(!after.contains("await arrive"), "{after}");
}

/// A fn whose only call starts a top-level `var`: the same withholding,
/// and the message says the conversion is not fixable there.
#[test]
fn a_global_only_impure_fn_offers_no_conversion() {
    let src = "game P { target: dmg, edition: 1 }\n\
               var msg: u8 = 0\n\
               var hp: u8 = score()\n\
               fn score() -> u8 {\n  msg = 1\n  return 2\n}\n\
               scene S {\n  wait 1\n}\n\
               start S\n";
    let diags = diagnostics(src);
    let theirs = of(&diags, Code::FnImpure);
    assert_eq!(theirs.len(), 1, "{diags:#?}");
    let d = theirs[0];
    assert!(d.fixes.is_empty(), "a conversion is offered: {d:#?}");
    assert!(
        d.message.contains("not fixable"),
        "the message does not say why: {}",
        d.message
    );
    let remedy = d.remedy.as_deref().expect("a remedy");
    assert!(
        remedy.contains("top-level `var`"),
        "the remedy does not name the call's place: {remedy}"
    );
    let (after, applied, skipped) = fixed(src);
    assert_eq!(after, src, "a fix changed the source");
    assert!(applied.is_empty(), "{applied:?}");
    assert!(
        skipped.is_empty(),
        "a conversion was attempted: {skipped:?}"
    );
}

/// With the call in a body statement, the fn is made a proc.
#[test]
fn a_fn_called_in_a_body_is_converted() {
    let src = "game P { target: dmg, edition: 1 }\n\
               var msg: u8 = 0\n\
               fn score() -> u8 {\n  msg = 1\n  return 2\n}\n\
               scene S {\n  let hp = score()\n  wait 1\n}\n\
               start S\n";
    let (after, applied, _) = fixed(src);
    assert_eq!(applied, vec!["D-FN-IMPURE".to_owned()], "{after}");
    assert!(after.contains("proc score"), "{after}");
}

/// Every place no body holds names itself in the remedy, so an author knows
/// what to restructure: a test statement, a scene's map index and a legend
/// spawn's argument alike.
#[test]
fn each_place_no_body_holds_names_itself() {
    let test = "game P { target: dmg, edition: 1 }\n\
                var msg: u8 = 0\n\
                fn score() -> u8 {\n  msg = 1\n  return 2\n}\n\
                test T \"a score\" {\n  expect score() == 2\n}\n\
                scene S {\n  wait 1\n}\n\
                start S\n";
    let diags = diagnostics(test);
    let theirs = of(&diags, Code::FnImpure);
    assert_eq!(theirs.len(), 1, "{diags:#?}");
    let d = theirs[0];
    assert!(d.fixes.is_empty(), "{d:#?}");
    assert!(
        d.remedy.as_deref().is_some_and(|r| r.contains("test")),
        "remedy: {:?}",
        d.remedy
    );

    let map = "game P { target: dmg, edition: 1 }\n\
               var msg: u8 = 0\n\
               tiles ts (e)\n\
               map m1 cell 8 legend { '.': e } \"\"\"\n...\n\"\"\"\n\
               let LEVELS = [m1]\n\
               fn ix() -> u8 {\n  msg = 1\n  return 0\n}\n\
               scene S {\n  map LEVELS[ix()]\n  wait 1\n}\n\
               start S\n";
    let diags = diagnostics(map);
    let theirs = of(&diags, Code::FnImpure);
    assert_eq!(theirs.len(), 1, "{diags:#?}");
    let d = theirs[0];
    assert!(d.fixes.is_empty(), "{d:#?}");
    assert!(
        d.remedy.as_deref().is_some_and(|r| r.contains("map index")),
        "remedy: {:?}",
        d.remedy
    );
}
