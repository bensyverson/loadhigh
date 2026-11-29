//! A map grid's faults are the author's, reported where they are (leaf
//! fZS6vu): a row of another width (D-MAP-ROW-WIDTH), a character the
//! legend does not name (D-MAP-CELL-CHARACTER), and a `{c*n}` run no map
//! grammar reads (D-SYNTAX). Each was D-CHECKER-GAP at the map's name,
//! which named the map and not the mistake.

use ldh_diag::Code;

const ASSETS: &str = "tiles ts (empty, wall)
";

fn check(src: &str) -> ldh_check::Checked<'static> {
    let parse = ldh_syntax::check("t.ldh", src);
    assert!(parse.errors().is_empty(), "{:?}", parse.errors());
    let files: &'static [ldh_syntax::Parse] = Box::leak(Box::new([parse]));
    ldh_check::check(files)
}

/// The one diagnostic of `code` `src` gives.
#[track_caller]
fn one(src: &str, code: Code) -> ldh_diag::Diagnostic {
    let checked = check(src);
    let d: Vec<_> = checked
        .diagnostics
        .iter()
        .filter(|d| d.code == code)
        .cloned()
        .collect();
    assert_eq!(d.len(), 1, "{:?}", checked.diagnostics);
    d.into_iter().next().unwrap()
}

/// The map has no data and no checker defect: the error refuses it.
#[track_caller]
fn refused_without_a_defect(src: &str) {
    let p = super::core_elab_stmts::probe(src);
    assert!(p.program.is_none(), "{p:?}");
    assert!(p.defects.is_empty(), "{p:?}");
}

fn map(grid: &str) -> String {
    format!(
        "{ASSETS}map level cell 8 ram legend {{ '.': empty, '#': wall }} \"\"\"\n{grid}\"\"\"\n"
    )
}

#[test]
fn a_row_of_another_width_is_reported_at_that_row_with_both_widths() {
    let src = map("..\n.\n");
    let d = one(&src, Code::MapRowWidth);
    assert_eq!(
        d.message,
        "map level row 2 is 1 cell wide, and the map's width is 2 cells"
    );
    // At the short row itself.
    assert_eq!(d.primary.start, src.find("\n.\n\"\"\"").unwrap() + 1);
    refused_without_a_defect(&src);
}

#[test]
fn a_row_wider_than_the_map_is_reported_too() {
    let src = map("..\n...\n");
    let d = one(&src, Code::MapRowWidth);
    assert_eq!(
        d.message,
        "map level row 2 is 3 cells wide, and the map's width is 2 cells"
    );
    refused_without_a_defect(&src);
}

#[test]
fn a_blank_first_row_is_reported_as_the_narrow_row() {
    let src = map("\n..\n");
    let d = one(&src, Code::MapRowWidth);
    assert_eq!(
        d.message,
        "map level row 1 is 0 cells wide, and the map's width is 2 cells"
    );
    refused_without_a_defect(&src);
}

#[test]
fn a_cell_the_legend_lacks_names_its_character_row_and_column() {
    let src = map("..\n.x\n");
    let d = one(&src, Code::MapCellCharacter);
    assert_eq!(
        d.message,
        "map level row 2 column 2 is x, which the legend does not name"
    );
    assert_eq!(d.primary.start, src.find("\n.x\n").unwrap() + 2);
    refused_without_a_defect(&src);
}

#[test]
fn a_repeated_cell_the_legend_lacks_is_named_once_at_its_run() {
    let src = map("{x*3}\n");
    let d = one(&src, Code::MapCellCharacter);
    assert_eq!(
        d.message,
        "map level row 1 column 1 is x, which the legend does not name"
    );
    assert_eq!(d.primary.start, src.find("{x*3}").unwrap() + 1);
    refused_without_a_defect(&src);
}

#[test]
fn a_multi_character_repeat_is_syntax_at_the_repeat() {
    let src = map("{##*20}\n");
    let d = one(&src, Code::Syntax);
    assert_eq!(
        d.message,
        "unexpected {##*20}; expected a repeat of one character: a repeat takes one character"
    );
    assert_eq!(d.primary.start, src.find("{##*20}").unwrap());
    refused_without_a_defect(&src);
}

#[test]
fn a_repeat_no_map_grammar_reads_is_syntax_at_the_run() {
    let src = map("{.*x}\n");
    let d = one(&src, Code::Syntax);
    assert_eq!(
        d.message,
        "unexpected {.*x}; expected a repeat, {c*n}, of one character"
    );
    assert_eq!(d.primary.start, src.find("{.*x}").unwrap());
    refused_without_a_defect(&src);
}

#[test]
fn a_single_character_repeat_still_expands() {
    let src = map("{#*4}\n####\n");
    let checked = check(&src);
    assert!(
        checked
            .diagnostics
            .iter()
            .all(|d| d.severity != ldh_diag::Severity::Error),
        "{:?}",
        checked.diagnostics
    );
    let t = super::core_elab_stmts::typed(&src);
    assert_eq!(t.matches("row 0: wall*4").count(), 1, "{t}");
    assert_eq!(t.matches("row 1: wall*4").count(), 1, "{t}");
}

#[test]
fn twenty_literal_rows_of_a_map_are_clean() {
    let grid = "#####\n".repeat(20);
    let src = map(&grid);
    let checked = check(&src);
    assert!(
        checked
            .diagnostics
            .iter()
            .all(|d| d.severity != ldh_diag::Severity::Error),
        "{:?}",
        checked.diagnostics
    );
    let p = super::core_elab_stmts::probe(&src);
    assert!(p.defects.is_empty(), "{p:?}");
    let t = super::core_elab_stmts::typed(&src);
    assert_eq!(t.matches("    row ").count(), 20, "{t}");
}
