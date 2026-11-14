//! Rulings ▸ Twenty-ninth round, where ldh-check meets them: a table cell
//! written `.member` is typed by its column's field in the row record (1,
//! open question 40), and a refutable pattern in a `let` with no `else` is
//! D-LET-REFUTABLE (8, open question 39).

use ldh_diag::{Code, Diagnostic};

// `Dir` is the built-in: a program's own is refused (question 181); the
// comment keeps every line where it was.
const DECLS: &str =
    "union Action { Fight(target: u8), Fire, Heal(target: u8), Run }\n// Dir is built in\n";

/// Syntax errors and the checker's diagnostics.
fn both(src: &str) -> (Vec<Diagnostic>, Vec<Diagnostic>) {
    let parse = ldh_syntax::check("t.ldh", src);
    let syntax = parse.errors().to_vec();
    let parses = [parse];
    let checked = ldh_check::check(&parses)
        .diagnostics
        .into_iter()
        .collect::<Vec<_>>();
    (syntax, checked)
}

fn names(ds: &[Diagnostic]) -> Vec<String> {
    ds.iter()
        .map(|d| format!("{}: {}", d.code.name(), d.message))
        .collect()
}

#[track_caller]
fn clean(src: &str) {
    let (s, c) = both(src);
    assert!(
        s.is_empty() && c.is_empty(),
        "{src}\n{:?}\n{:?}",
        names(&s),
        names(&c)
    );
}

/// The checker's one diagnostic on `src`, which must parse.
#[track_caller]
fn only(src: &str) -> Diagnostic {
    let (s, c) = both(src);
    assert!(s.is_empty(), "{src}\n{:?}", names(&s));
    assert_eq!(c.len(), 1, "{src}\n{:?}", names(&c));
    c.into_iter().next().unwrap()
}

// ---- `.member` in a table cell (ruling 1) ----------------------------------

fn foes(rows: &str) -> String {
    format!(
        "{DECLS}record Foe {{ hp: u8, facing: Dir }}\ntable foes: Foe (hp, facing) {{\n{rows}}}\n"
    )
}

#[test]
fn a_member_cell_of_its_columns_type_checks_clean() {
    clean(&foes("  SLIME: 12 .left\n  BAT: 3 (.up)\n"));
}

#[test]
fn a_member_its_columns_type_lacks_is_unknown_name() {
    let d = only(&foes("  SLIME: 12 .sideways\n"));
    assert_eq!(d.code, Code::UnknownName);
    assert!(d.message.starts_with("Dir.sideways"), "{}", d.message);
}

#[test]
fn a_member_in_a_column_with_no_members_is_unknown_name() {
    let d = only(&foes("  SLIME: .left .left\n"));
    assert_eq!(d.code, Code::UnknownName);
    assert!(d.message.starts_with("u8.left"), "{}", d.message);
}

#[test]
fn columns_follow_the_header_not_the_records_field_order() {
    let src = format!(
        "{DECLS}record Foe {{ hp: u8, facing: Dir }}\ntable foes: Foe (facing, hp) {{\n  SLIME: .left 12\n}}\n"
    );
    clean(&src);
}

/// A cell past the last column says nothing of its type, but the row is of
/// another count than the columns: D-TYPE-MISMATCH (question 432; this
/// checked clean, the row then a checker gap).
#[test]
fn a_cell_past_the_last_column_says_nothing_of_its_type() {
    let src = foes("  SLIME: 12 .left .up\n");
    let (syntax, checked) = both(&src);
    assert!(syntax.is_empty(), "{syntax:?}");
    let messages: Vec<&str> = checked.iter().map(|d| d.message.as_str()).collect();
    assert_eq!(
        messages,
        ["expected 2 cells in row SLIME of table foes, found 3 cells (SLIME: 12 .left .up)"]
    );
}

/// Found applying ruling 1: the table's row type was read as its first
/// column's name (`hp`), so a row was Unknown and `foes[0].hp` unchecked.
#[test]
fn a_tables_rows_are_its_row_record() {
    let src = format!(
        "{}proc p() {{\n  let q: bool = foes[0].hp\n}}\n",
        foes("  SLIME: 12 .left\n")
    );
    let d = only(&src);
    assert_eq!(d.code, Code::TypeMismatch);
    assert!(d.message.contains("found u8"), "{}", d.message);
}

// ---- D-LET-REFUTABLE (ruling 8) --------------------------------------------

fn body(stmts: &str) -> String {
    format!(
        "{DECLS}fn turn(d: Dir) -> Dir {{\n  return d\n}}\nproc p(d: Dir, a: Action, n: u8) {{\n{stmts}}}\n"
    )
}

#[test]
fn a_member_pattern_in_a_let_without_else_is_let_refutable() {
    let d = only(&body("  let .right = turn(d)\n"));
    assert_eq!(d.code, Code::LetRefutable);
    assert_eq!(
        d.message,
        "let .right = turn(d) may not match; a let pattern without else must match every value"
    );
    assert_eq!(d.remedy.as_deref(), Some("add else { … }, or use if let"));
    assert!(d.fixes.is_empty());
    assert_eq!((d.primary.line, d.primary.col), (7, 7));
}

#[test]
fn a_variant_pattern_in_a_let_without_else_is_let_refutable() {
    let d = only(&body("  let .Heal(t) = a\n"));
    assert_eq!(d.code, Code::LetRefutable);
}

#[test]
fn a_qualified_variant_pattern_in_a_let_without_else_is_let_refutable() {
    let d = only(&body("  let Action.Heal(t) = a\n"));
    assert_eq!(d.code, Code::LetRefutable);
}

#[test]
fn a_literal_pattern_in_a_let_without_else_is_let_refutable() {
    let d = only(&body("  let 3 = n\n"));
    assert_eq!(d.code, Code::LetRefutable);
}

#[test]
fn a_tuple_holding_a_refutable_pattern_is_let_refutable() {
    let d = only(&body("  let (x, .up) = (n, d)\n"));
    assert_eq!(d.code, Code::LetRefutable);
}

#[test]
fn a_name_a_wildcard_or_a_tuple_of_those_needs_no_else() {
    clean(&body(
        "  let x = n\n  let _ = n\n  let (y, _) = (n, d)\n  let z: u8 = x + y\n",
    ));
}

#[test]
fn a_refutable_pattern_with_else_is_allowed() {
    clean(&body(
        "  let .Heal(t) = a else { return }\n  let u: u8 = t\n",
    ));
}
