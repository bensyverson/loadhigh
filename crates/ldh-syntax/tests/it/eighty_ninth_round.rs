//! Rulings ▸ Eighty-ninth round 1 (question 570 (c)), syntax side: a top
//! HUD's second window segment is declared on the `hud` setting, `hud top 1
//! overlay 9` for one row or `hud top 1 overlay 9..11` for rows 9 and 10,
//! the end left out as a band's `lines A..B` leaves it (02 ▸ Revision 89).
//! `overlay` is contextual: a keyword only after a `hud` setting's row
//! count, an ordinary name everywhere else. The clause parses after either
//! edge and more than once, so that ldh-check can refuse a bottom HUD's
//! overlay and a second one by name (D-HUD-OVERLAY).

use ldh_diag::{Code, Diagnostic};
use ldh_syntax::{check, parse};

fn errors(src: &str) -> Vec<Diagnostic> {
    check("t.ldh", src).errors().to_vec()
}

#[track_caller]
fn assert_parses(src: &str) {
    let errs = errors(src);
    let described: Vec<String> = errs
        .iter()
        .map(|d| format!("{}:{}: {}", d.primary.line, d.primary.col, d.message))
        .collect();
    assert!(errs.is_empty(), "{src:?}: {described:?}");
}

#[track_caller]
fn assert_error_at(src: &str, code: Code, at: (u32, u32)) {
    let errs = errors(src);
    assert_eq!(errs.len(), 1, "{src:?}: {errs:#?}");
    let d = &errs[0];
    assert_eq!(d.code, code, "{src:?}: {d:#?}");
    assert_eq!((d.primary.line, d.primary.col), at, "{src:?}: {d:#?}");
}

fn scene(member: &str) -> String {
    format!("scene Play {{\n  {member}\n}}\n")
}

/// The overlays of the first item's first `hud` setting, each as (first
/// row, end) as written.
fn overlays(src: &str) -> Vec<(Option<String>, Option<String>)> {
    let p = parse("t.ldh", src);
    assert!(p.errors().is_empty(), "{:?}", p.errors());
    let file = p.file();
    let item = file.items().next().unwrap();
    let hud = item.hud_settings().next().expect("a hud setting");
    hud.overlays()
        .map(|o| (o.first().map(str::to_owned), o.end().map(str::to_owned)))
        .collect()
}

#[test]
fn a_top_hud_may_declare_one_overlay_row() {
    assert_parses(&scene("hud top 1 overlay 9"));
}

#[test]
fn a_top_hud_may_declare_a_range_of_overlay_rows() {
    assert_parses(&scene("hud top 1 overlay 9..11"));
}

#[test]
fn the_view_gives_the_edge_the_row_count_and_the_overlay() {
    let p = parse("t.ldh", &scene("hud top 2 overlay 9..11"));
    let file = p.file();
    let item = file.items().next().unwrap();
    let hud = item.hud_settings().next().unwrap();
    assert_eq!(hud.edge().map(|w| w.text), Some("top"));
    assert_eq!(hud.rows(), Some("2"));
    assert_eq!(
        overlays(&scene("hud top 2 overlay 9..11")),
        vec![(Some("9".into()), Some("11".into()))]
    );
}

#[test]
fn one_row_has_no_end() {
    assert_eq!(
        overlays(&scene("hud top 1 overlay 9")),
        vec![(Some("9".into()), None)]
    );
}

#[test]
fn a_hud_without_an_overlay_has_none() {
    assert_eq!(overlays(&scene("hud top 1")), vec![]);
}

#[test]
fn a_second_overlay_and_a_bottom_huds_parse_for_the_checker_to_refuse() {
    assert_eq!(overlays(&scene("hud top 1 overlay 9 overlay 12")).len(), 2);
    assert_eq!(overlays(&scene("hud bottom 2 overlay 9")).len(), 1);
}

#[test]
fn an_overlay_with_no_row_is_a_syntax_error() {
    assert_error_at(&scene("hud top 1 overlay"), Code::Syntax, (2, 20));
}

/// `..` ends no line (02 ▸ Lexical rules), so the error is at the `}`.
#[test]
fn a_range_with_no_end_is_a_syntax_error() {
    assert_error_at(&scene("hud top 1 overlay 9.."), Code::Syntax, (3, 1));
}

#[test]
fn overlay_is_an_ordinary_name_elsewhere() {
    assert_parses("proc f() {\n  let overlay = 3\n  text \"x\" at (0, overlay)\n}\n");
    assert_parses(&scene("overlay: u8 = 0"));
}
