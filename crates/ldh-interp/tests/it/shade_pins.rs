//! The `shade` item on the interpreter ([question 993](../../../../project/design/11-answered-questions.md);
//! project/2026-11-21-dmg-shade-table.md ▸ 1): the front end accepts a
//! program that pins colors — the typed AST carries each pin as
//! `AssetData::ShadePin`, and no checker gap stops it — and the pins have
//! no run-time effect until the host reads them (the palette bytes still
//! come from ldh-assets, work 3). The strongest form of that: a program's
//! trace is the same with the pins as without them.

use ldh_ir::TraceRecord;

use crate::support::{input, parse_clean, run};

const PINS: &str = "shade #346856 darkgray\nshade #f80 lightgray\n";

const GAME: &str = "game G { target: dmg, edition: 1 }\n";

const BODY: &str = "palette normal (white, lightgray, darkgray, black)\nscene Play {\n  bg.pal = normal\n  loop {\n    wait 1\n  }\n}\nstart Play\n";

fn records(src: &str, ticks: u32) -> Vec<TraceRecord> {
    let files = parse_clean("t.ldh", src);
    run(&files, &input(ticks, &[])).unwrap_or_else(|e| panic!("{e:?}"))
}

#[test]
fn a_program_with_pins_checks_clean_and_builds_a_model() {
    let files = parse_clean("t.ldh", &format!("{GAME}{PINS}{BODY}"));
    let checked = crate::support::check(&files);
    assert!(
        checked
            .diagnostics
            .iter()
            .all(|d| d.severity != ldh_diag::Severity::Error),
        "{:#?}",
        checked.diagnostics
    );
    assert!(checked.runnable().is_some(), "no typed AST");
}

#[test]
fn pins_change_nothing_the_program_runs_the_same_without_them() {
    let with = records(&format!("{GAME}{PINS}{BODY}"), 6);
    let without = records(&format!("{GAME}{BODY}"), 6);
    assert_eq!(with, without);
}
