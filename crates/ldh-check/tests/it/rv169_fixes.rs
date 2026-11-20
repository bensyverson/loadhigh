//! Leaf pe76cB's fixes of review rv169 F2 and F3 (F1's tests are in
//! default_spawns.rs ▸ Implied defaults): an empty table's `Row` has no
//! value (question 856 (a)), and an ordering refuses an index beside a row
//! or another collection's index as an equality does (question 785 (a)).

use super::rv101_probes::diags_files;

fn shown(src: &str) -> Vec<String> {
    diags_files(&[("t.ldh", src)])
        .iter()
        .map(|d| format!("{} {}: {}", d.primary.line, d.code.name(), d.message))
        .collect()
}

// ---- F2: an empty table's Row ---------------------------------------------------

/// Lines 1 to 4: a table with no rows.
const EMPTY: &str =
    "game T { target: dmg, edition: 1 }\nrecord R { a: u8 }\ntable tb: R (a) {\n}\n";

const NO_ROW: &str = "D-INDEX-OF-EMPTY: tb.Row has no value: table tb has no rows";

/// `tb.Row` is refused wherever written, as `tb.Index` is: a `var`'s, an
/// array's element, a ring's, a field's, a parameter's, a cast's and a
/// payload's.
#[test]
fn an_empty_tables_row_is_refused_where_written() {
    let src = format!(
        "{EMPTY}var g: tb.Row\nvar h: tb.Row[2]\nvar r: ring<tb.Row, 2>\nrecord P {{ i: tb.Row }}\nproc p(i: tb.Row) {{\n  let n: u8 = 0\n  let k = n as tb.Row\n}}\nevent bump(j: tb.Row)\n"
    );
    let want: Vec<String> = [5, 6, 7, 8, 9, 11, 13]
        .iter()
        .map(|l| format!("{l} {NO_ROW}"))
        .collect();
    assert_eq!(shown(&src), want, "{src}");
}

/// An actor's field of the type.
#[test]
fn an_empty_tables_row_in_an_actor_field_is_refused() {
    let src = format!("{EMPTY}actor K 8x8 {{\n  r: tb.Row\n  loop {{ yield }}\n}}\n");
    assert_eq!(shown(&src), [format!("6 {NO_ROW}")], "{src}");
}

/// A table of one row has a `Row`, and a pair binder over the empty
/// table, whose type no one writes, is not refused.
#[test]
fn a_row_of_a_table_with_rows_and_a_binder_stay_clean() {
    let one = "game T { target: dmg, edition: 1 }\nrecord R { a: u8 }\ntable tb: R (a) {\n  X: 1\n}\nvar g: tb.Row\nvar h: tb.Row[2]\n";
    assert_eq!(shown(one), Vec::<String>::new(), "{one}");
    let binder = format!(
        "{EMPTY}var n: u8 = 0\nproc p() {{\n  for (k, r) in tb {{\n    n = r.a\n  }}\n}}\n"
    );
    assert_eq!(shown(&binder), Vec::<String>::new(), "{binder}");
}

// ---- F3: orderings of two collections' indexes ---------------------------------

const TABLES: &str = "record R { a: u8 }\ntable tb: R (a) {\n  X: 1\n  Y: 2\n}\ntable other: R (a) {\n  P: 1\n  Q: 2\n}\nvar arr: u8[2] = [0, 0]\nvar brr: u8[2] = [0, 0]\nvar ai: arr.Index = 0\nvar bi: brr.Index = 0\nvar oi: other.Index = 0\nvar ti: tb.Index = 0\nvar tj: tb.Index = 1\nvar tr: tb.Row = tb.X\nvar g: u8 = 0\n";

fn compared(cond: &str) -> Vec<String> {
    shown(&format!(
        "{TABLES}proc p() {{\n  if {cond} {{\n    g = 1\n  }}\n}}\n"
    ))
}

/// Every ordering refuses what `==` refuses: an index beside another
/// collection's index or beside a row, and two tables' rows (question
/// 408's pair), once, as D-TYPE-MISMATCH.
#[test]
fn every_ordering_refuses_what_equality_refuses() {
    for op in ["<", "<=", ">", ">="] {
        for (l, r) in [
            ("ti", "oi"),
            ("ai", "bi"),
            ("ti", "tb.Y"),
            ("tb.X", "ti"),
            ("ai", "tb.X"),
            ("tb.X", "oi"),
            ("tb.X", "other.P"),
        ] {
            let cond = format!("{l} {op} {r}");
            let got = compared(&cond);
            assert_eq!(got.len(), 1, "{cond}: {got:#?}");
            assert!(got[0].contains("D-TYPE-MISMATCH"), "{cond}: {got:#?}");
        }
    }
}

/// An ordering of an index beside a number, a literal or its own
/// collection's index, of two rows of one table, and of either cast to
/// its integer, stays clean.
#[test]
fn an_ordering_of_one_collections_values_or_numbers_stays_clean() {
    for cond in [
        "ti < g",
        "ti >= 1",
        "ti < tj",
        "ai <= g",
        "g > ai",
        "tr < tb.Y",
        "tb.X >= tr",
        "ti as u8 < oi as u8",
    ] {
        assert_eq!(compared(cond), Vec::<String>::new(), "{cond}");
    }
}

/// `min`, `max` and `clamp` read an index or a row as its integer, as `+`
/// does, and give a number, never a place of either collection's type, so
/// they stay clean (the same as `ti + oi`).
#[test]
fn min_max_and_clamp_of_two_collections_stay_numbers() {
    for e in [
        "min(ti, oi)",
        "max(ai, bi)",
        "clamp(ti, oi, 1)",
        "min(ti, tb.X)",
    ] {
        let src = format!("{TABLES}proc p() {{\n  g = {e}\n}}\n");
        assert_eq!(shown(&src), Vec::<String>::new(), "{e}");
    }
}
