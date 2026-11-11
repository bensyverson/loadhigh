//! Checker gaps, unit 2 (project/2026-11-10-checker-gap-audit.md; leaf
//! `Fu9zoe`): a name `use std.m { x }` brings in is the module's typed
//! member, a name the module lacks is refused at the `use`, and a name two
//! `use` lines bring in is D-AMBIGUOUS-NAME at each use (question 153).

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

#[test]
fn an_imported_callable_is_counted_as_the_qualified_one_is() {
    let src = "use std.platformer { step }\nproc p() {\n  step()\n}\n";
    assert_eq!(codes(src), vec!["D-ARG-COUNT"], "{:#?}", all(src));
    let qualified = "use std.platformer\nproc p() {\n  platformer.step()\n}\n";
    assert_eq!(all(src), all(qualified));
}

#[test]
fn an_imported_callable_types_its_arguments() {
    let src = "use std.platformer { cell_of }\nproc p() {\n  let c: i16 = cell_of(true)\n}\n";
    let got = all(src);
    assert_eq!(got.len(), 1, "{got:#?}");
    assert!(
        got[0].starts_with(
            "D-TYPE-MISMATCH: expected i16 in argument p of platformer.cell_of, found bool (true)"
        ),
        "{got:#?}"
    );
}

#[test]
fn an_imported_callable_has_its_result_type() {
    let src = "use std.platformer { cell_of }\nproc p() {\n  let b: bool = cell_of(3)\n}\n";
    let got = all(src);
    assert_eq!(got.len(), 1, "{got:#?}");
    assert!(
        got[0].starts_with("D-TYPE-MISMATCH: expected bool in local b, found i16 (cell_of(3))"),
        "{got:#?}"
    );
}

#[test]
fn an_imported_constant_has_its_type() {
    let src = "use std.platformer { TILE_SHIFT }\nproc p() {\n  let b: bool = TILE_SHIFT\n}\n";
    let got = all(src);
    assert_eq!(got.len(), 1, "{got:#?}");
    assert!(
        got[0].starts_with("D-TYPE-MISMATCH: expected bool in local b, found u8 (TILE_SHIFT)"),
        "{got:#?}"
    );
}

#[test]
fn an_imported_callable_used_rightly_is_clean() {
    let src = "use std.platformer { cell_of, TILE_SHIFT }\nproc p() {\n  let c: i16 = cell_of(3)\n  let s: u8 = TILE_SHIFT\n}\n";
    assert_eq!(all(src), Vec::<String>::new());
}

#[test]
fn a_name_the_module_lacks_is_refused_at_the_use() {
    // `nosuch` is two edits from `touch`, so a name near nothing.
    let src = "use std.platformer { qqqqqq }\n";
    let got = all(src);
    assert_eq!(got.len(), 1, "{got:#?}");
    assert!(
        got[0].starts_with("D-UNKNOWN-NAME: platformer.qqqqqq is not declared | "),
        "{got:#?}"
    );
    let src = "use std.platformer { stepp }\n";
    let got = all(src);
    assert_eq!(got.len(), 1, "{got:#?}");
    assert!(
        got[0].starts_with(
            "D-UNKNOWN-NAME: platformer.stepp is not declared; nearest: platformer.step | "
        ),
        "{got:#?}"
    );
}

#[test]
fn a_name_the_module_lacks_is_reported_at_the_name() {
    let src = "use std.platformer { cell_of, nosuch }\n";
    let parse = ldh_syntax::check("t.ldh", src);
    let parses = [parse];
    let ds = ldh_check::check(&parses).diagnostics;
    assert_eq!(ds.len(), 1, "{ds:?}");
    let at = src.find("nosuch").unwrap();
    assert_eq!(
        (ds[0].primary.start, ds[0].primary.end),
        (at, at + "nosuch".len()),
        "{ds:?}"
    );
}

const TWO: &str = "use std.platformer { step }\nuse std.sequencer { step }\n";

#[test]
fn a_name_two_uses_bring_is_ambiguous_at_each_use() {
    let src = format!("{TWO}proc p() {{\n  step()\n  step()\n}}\n");
    let got = all(&src);
    let want = "D-AMBIGUOUS-NAME: step: std.platformer.step and std.sequencer.step both imported | write platformer.step or sequencer.step";
    assert_eq!(got, vec![want, want], "{got:#?}");
}

#[test]
fn a_name_two_uses_bring_and_nothing_uses_is_harmless() {
    assert_eq!(all(TWO), Vec::<String>::new());
}

#[test]
fn a_qualified_use_of_an_ambiguous_name_stays_legal() {
    let src = format!("{TWO}proc p() {{\n  platformer.step()\n}}\n");
    let got = all(&src);
    assert!(
        got.iter().all(|d| !d.starts_with("D-AMBIGUOUS-NAME")),
        "{got:#?}"
    );
}

#[test]
fn one_module_imported_twice_is_not_ambiguous() {
    let src = "use std.platformer { cell_of }\nuse std.platformer { cell_of }\nproc p() {\n  let c: i16 = cell_of(3)\n}\n";
    let got = all(src);
    assert!(
        got.iter().all(|d| !d.starts_with("D-AMBIGUOUS-NAME")),
        "{got:#?}"
    );
}
