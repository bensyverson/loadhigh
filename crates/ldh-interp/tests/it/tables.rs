//! Tables run as ROM arrays of their row records with named rows (03 ▸
//! Tables): a row's cells, `.member` and qualified-member cells, a cell
//! naming a top-level `let`, a parenthesized and a tuple cell; a column
//! left out takes its field's default; `t.Row` values made by a row name,
//! a pair binder and a cast; indexing by a row; `for` over a table; a row
//! standing for its record; a `match` on a row.

use std::collections::BTreeMap;

use ldh_interp::{DebugCheck, RunError};
use ldh_ir::TraceRecord;

use crate::support::{input, parse_clean, run};

const HEAD: &str = "game T { target: dmg, edition: 1 }\n";
const FOES: &str = "enum Elem { fire, ice }\n\
record Foe { hp: u8, atk: i8, el: Elem }\n\
table foes: Foe (hp, atk, el) {\n  SLIME: 12 -5 .fire\n  BAT: 3 2 .ice\n  GHOST: 7 1 Elem.fire\n}\n";

fn outcome(src: &str, ticks: u32) -> Result<Vec<TraceRecord>, RunError> {
    let files = parse_clean("t.ldh", &format!("{HEAD}{src}"));
    run(&files, &input(ticks, &[]))
}

fn vars(src: &str, ticks: u32) -> BTreeMap<String, i64> {
    let r = outcome(src, ticks).unwrap_or_else(|e| panic!("{e:?}\n{src}"));
    r.last().expect("a record").vars.clone()
}

/// A scene whose script is `stmts`, then waits.
fn scene(decls: &str, stmts: &str) -> String {
    format!("{decls}scene S {{\n{stmts}\n  loop {{ yield }}\n}}\nstart S\n")
}

/// `foes.SLIME.hp` reads a row's cell; an implicit member, a qualified
/// member and a negated number are cells as a construction's labels are.
#[test]
fn a_rows_cells_are_read_by_its_name() {
    let src = scene(
        &format!(
            "{FOES}var hp: u8 = 0\nvar atk: i8 = 0\nvar el: Elem = .fire\nvar gel: Elem = .ice\n"
        ),
        "  hp = foes.SLIME.hp + foes.BAT.hp\n  atk = foes.SLIME.atk\n  el = foes.BAT.el\n  \
gel = foes.GHOST.el",
    );
    let v = vars(&src, 1);
    assert_eq!(
        [v["hp"], v["atk"], v["el"], v["gel"]],
        [15, -5, 1, 0],
        "{v:?}"
    );
}

/// Columns in another order than the record's fields fill the fields they
/// name; a field no column names takes its default. A cell may name a
/// top-level `let`, be parenthesized, or be a tuple for a `v2` field.
#[test]
fn columns_fill_their_fields_and_a_left_out_field_takes_its_default() {
    let src = scene(
        "let BIG: u8 = 40\nrecord R { a: u8, b: u8 = 5, c: u8, p: v2 }\n\
table tb: R (c, a, p) {\n  X: 1 BIG (8, -2)\n  Y: 2 (3) (0, 4)\n}\n\
var n: u16 = 0\nvar px: px = 0.0\nvar py: px = 0.0\n",
        "  n = (tb.X.a as u16) * 1000 + (tb.X.b as u16) * 100 + (tb.Y.c as u16) * 10 + (tb.Y.a as u16)\n  \
px = tb.X.p.x\n  py = tb.X.p.y + tb.Y.p.y",
    );
    let v = vars(&src, 1);
    // 40 * 1000 + 5 * 100 + 2 * 10 + 3; the `px` values' raw bits are 256ths.
    assert_eq!(
        [v["n"], v["px"], v["py"]],
        [40523, 8 * 256, 2 * 256],
        "{v:?}"
    );
}

/// A table whose columns leave out a field with no default is D-ARG-COUNT
/// (rulings ▸ Eighty-eighth round 12, question 530), so the interpreter
/// never runs one: table.rs ▸ row_record's zero for such a field is
/// unreachable, kept beside the default it gives a field that has one.
/// Until then the field read as its zero, which this test ran.
#[test]
fn a_left_out_field_with_no_default_is_not_run() {
    let src = scene(
        "record R { a: u8, c: u8 }\ntable tb: R (a) {\n  X: 1\n}\nvar n: u8 = 7\nvar a: u8 = 0\n",
        "  n = tb.X.c\n  a = tb.X.a",
    );
    crate::support::not_run(&parse_clean("t.ldh", &src), "D-ARG-COUNT");
}

/// `for r in t` visits every row's record in order; `for (k, r) in t`
/// binds each row's index too (the table's `Index` since leaf a2iggP, 03
/// ▸ Tables, Revision 170; it bound the row until then), which casts to
/// the row a row name compares with.
#[test]
fn a_for_over_a_table_visits_its_rows_and_a_pair_binds_each_row() {
    let src = scene(
        &format!(
            "{FOES}var sum: u8 = 0\nvar order: u16 = 0\nvar ghost: u8 = 0\nvar last: foes.Row = .SLIME\n"
        ),
        "  for f in foes {\n    sum = sum + f.hp\n    order = order * 10 + (f.hp as u16 % 10)\n  }\n  \
for (k, f) in foes {\n    if k as foes.Row == foes.GHOST {\n      ghost = f.hp\n    }\n    last = k as foes.Row\n  }",
    );
    let v = vars(&src, 1);
    // 2, 3, 7 in row order; `last` is GHOST's index, 2, as the trace holds a row.
    assert_eq!(
        [v["sum"], v["order"], v["ghost"], v["last"]],
        [22, 237, 7, 2],
        "{v:?}"
    );
}

/// A `t.Row` value indexes its table: a row var, a parameter, a cast from
/// an integer and a literal subscript; `t.len` is the row count; a row
/// read as its integer is its index.
#[test]
fn a_row_value_indexes_its_table() {
    let src = scene(
        &format!(
            "{FOES}var r: foes.Row = foes.BAT\nvar a: u16 = 0\nvar b: i8 = 0\nvar ix: u8 = 0\nvar len: u8 = 0\n\
fn atk_of(k: foes.Row) -> i8 {{\n  return foes[k].atk\n}}\n"
        ),
        "  let i: u8 = 2\n  let q = i as foes.Row\n  \
a = (foes[r].hp as u16) + (foes[q].hp as u16) * 10 + (foes[0].hp as u16) * 100\n  \
b = atk_of(foes.SLIME)\n  ix = r as u8\n  len = foes.len",
    );
    let v = vars(&src, 1);
    assert_eq!(
        [v["a"], v["b"], v["ix"], v["len"], v["r"]],
        [3 + 70 + 1200, -5, 1, 3, 1],
        "{v:?}"
    );
}

/// `n as t.Row` past the rows is interpreter-checked, as an array index is
/// (03 ▸ Tables).
#[test]
fn a_cast_past_the_rows_is_the_bounds_check() {
    let src = scene(
        &format!("{FOES}var n: u8 = 3\nvar hp: u8 = 0\n"),
        "  let q = n as foes.Row\n  hp = foes[q].hp",
    );
    match outcome(&src, 1) {
        Err(RunError::Debug {
            check: DebugCheck::Bounds { index: 3, len: 3 },
            ..
        }) => {}
        other => panic!("{other:?}"),
    }
}

/// A row stands for its record where the record is expected, a copy out of
/// ROM: writing the copy leaves the table as it was. A table passes where
/// an array of its record of its length is expected (03 Revision 108).
#[test]
fn a_row_stands_for_a_copy_of_its_record_and_a_table_for_an_array() {
    let src = scene(
        &format!(
            "{FOES}var c: Foe = foes.SLIME\nvar after: u8 = 0\nvar total: u8 = 0\n\
fn sum(xs: Foe[3]) -> u8 {{\n  var t: u8 = 0\n  for x in xs {{\n    t = t + x.hp\n  }}\n  return t\n}}\n"
        ),
        "  c.hp = 99\n  after = foes.SLIME.hp\n  total = sum(foes)",
    );
    let v = vars(&src, 1);
    assert_eq!([v["c.hp"], v["after"], v["total"]], [99, 12, 22], "{v:?}");
}

/// A `match` on a row takes the arm of its row name, and `==` compares two
/// rows.
#[test]
fn a_match_on_a_row_and_row_equality() {
    let src = scene(
        &format!(
            "{FOES}var r: foes.Row = .GHOST\nvar n: u8 = 0\nvar eq: bool = false\nvar ne: bool = false\n"
        ),
        "  match r {\n    .SLIME => { n = 1 }\n    .BAT => { n = 2 }\n    .GHOST => { n = 3 }\n  }\n  \
eq = r == .GHOST\n  ne = r != foes.GHOST",
    );
    let v = vars(&src, 1);
    assert_eq!([v["n"], v["eq"], v["ne"]], [3, 1, 0], "{v:?}");
}

/// A failing `expect` shows a row as the source writes it, `foes.BAT`,
/// not its index.
#[test]
fn a_failing_expect_shows_a_row_by_its_name() {
    use ldh_interp::{Control, STEPS_PER_TICK, TestOptions, TestOutcome, run_tests};
    let src = format!(
        "{HEAD}{FOES}var r: foes.Row = .SLIME\n\
scene S {{\n  r = .BAT\n  loop {{ yield }}\n}}\nstart S\n\
test T \"x\" in S {{\n  tick 1\n  expect r == foes.GHOST\n}}\n"
    );
    let files = parse_clean("t.ldh", &src);
    let checked = crate::support::check(&files);
    let options = TestOptions {
        only: None,
        step_budget: STEPS_PER_TICK,
    };
    let reports = run_tests(&checked, &options, &mut || Control::Go)
        .unwrap()
        .reports;
    match &reports[0].outcome {
        TestOutcome::Failed(f) => {
            assert_eq!(f.message, "r == foes.GHOST is false: r is foes.BAT");
        }
        other => panic!("{other:?}"),
    }
}
