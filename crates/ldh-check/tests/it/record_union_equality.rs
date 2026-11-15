//! `==` and `!=` on a record that holds a union, in a field, a nested
//! record's field or an array field's elements: D-UNION-EQUALITY's second
//! wording (review rv99 F1). 03 ▸ Records compares two records only when
//! every field is comparable, and a union is compared with `is` and
//! `match` (rulings ▸ Twelfth round 2, Fortieth round 2), so the
//! comparison is refused, as `==` on the union itself is.

use ldh_diag::Diagnostic;

fn checked(src: &str) -> Vec<Diagnostic> {
    let parse = ldh_syntax::check("t.ldh", src);
    assert!(parse.errors().is_empty(), "{src}\n{:?}", parse.errors());
    ldh_check::check(&[parse]).diagnostics
}

/// Each diagnostic as `CODE line:col: message | remedy`.
fn all(src: &str) -> Vec<String> {
    checked(src)
        .iter()
        .map(|d| {
            format!(
                "{} {}:{}: {} | {}",
                d.code.name(),
                d.primary.line,
                d.primary.col,
                d.message,
                d.remedy.as_deref().unwrap_or("")
            )
        })
        .collect()
}

const HEAD: &str = "union M { On, Off }\nrecord R { m: M, n: u8 }\n";

fn scene(decls: &str, stmts: &str) -> String {
    format!("{decls}var b: bool = false\nscene S {{\n{stmts}\n  loop {{ yield }}\n}}\n")
}

#[test]
fn a_union_field_is_refused() {
    let src = scene(
        &format!("{HEAD}var p: R = R(m: .On, n: 1)\nvar q: R = R(m: .On, n: 1)\n"),
        "  b = p == q",
    );
    assert_eq!(
        all(&src),
        [
            "D-UNION-EQUALITY 7:7: p == q compares record R, whose field m holds union M, with ==; a union is tested with is or match | compare the fields one by one: m with is or match, the others with =="
        ]
    );
}

#[test]
fn a_nested_records_union_field_is_refused_with_not_equal() {
    let decls = "union M { On, Off }\nrecord In { k: u8, m: M }\nrecord R { n: u8, i: In }\n\
var p: R = R(n: 1, i: In(k: 0, m: .On))\nvar q: R = R(n: 1, i: In(k: 0, m: .Off))\n";
    let src = scene(decls, "  b = p != q");
    assert_eq!(
        all(&src),
        [
            "D-UNION-EQUALITY 8:7: p != q compares record R, whose field i.m holds union M, with !=; a union is tested with is or match | compare the fields one by one: i.m with is or match, the others with !="
        ]
    );
}

#[test]
fn an_array_fields_union_elements_are_refused() {
    let decls = "union M { On, Off }\nrecord W { n: u8, ms: M[2] }\n\
var p: W = W(n: 1, ms: [.On, .Off])\nvar q: W = W(n: 1, ms: [.On, .On])\n";
    let src = scene(decls, "  b = p == q");
    assert_eq!(
        all(&src),
        [
            "D-UNION-EQUALITY 7:7: p == q compares record W, whose field ms holds union M, with ==; a union is tested with is or match | compare the fields one by one: ms with is or match, the others with =="
        ]
    );
}

/// The first field in declaration order that holds one is named.
#[test]
fn the_first_union_field_is_named() {
    let decls = "union M { On, Off }\nunion N { Up, Down(by: u8) }\nrecord R { a: u8, n: N, m: M }\n\
var p: R = R(a: 1, n: .Up, m: .On)\n";
    let src = scene(decls, "  b = p == p");
    let got = all(&src);
    assert_eq!(got.len(), 1, "{got:#?}");
    assert!(got[0].contains("whose field n holds union N"), "{got:#?}");
}

/// In a condition, an `expect` and inside a larger expression.
#[test]
fn it_is_refused_wherever_the_comparison_stands() {
    let decls = format!("{HEAD}var p: R = R(m: .On, n: 1)\nvar q: R = R(m: .On, n: 1)\n");
    let src = format!(
        "{}test T \"t\" {{\n  expect p == q\n}}\n",
        scene(
            &decls,
            "  if p != q {\n    b = true\n  }\n  b = b && p == q"
        )
    );
    let got: Vec<String> = checked(&src)
        .iter()
        .map(|d| format!("{} {}", d.code.name(), d.primary.line))
        .collect();
    assert_eq!(
        got,
        [
            "D-UNION-EQUALITY 7",
            "D-UNION-EQUALITY 10",
            "D-UNION-EQUALITY 14"
        ],
        "{src}"
    );
}

/// A record read through a chain is optional, and refused all the same.
#[test]
fn a_chained_record_is_refused() {
    let decls = format!(
        "{HEAD}actor K 8x8 {{\n  r: R = R(m: .On, n: 1)\n  loop {{ yield }}\n}}\npool ks: K[2]\nvar p: R = R(m: .On, n: 1)\n"
    );
    let src = scene(&decls, "  b = ks[0]?.r == p");
    let codes: Vec<String> = checked(&src)
        .iter()
        .map(|d| d.code.name().to_owned())
        .collect();
    assert_eq!(codes, ["D-UNION-EQUALITY"], "{:#?}", all(&src));
}

/// Reported beside an unrelated error, not merged away.
#[test]
fn it_is_reported_beside_another_error() {
    let src = scene(
        &format!("{HEAD}var p: R = R(m: .On, n: 1)\n"),
        "  b = p == p\n  nope = 1",
    );
    let codes: Vec<String> = checked(&src)
        .iter()
        .map(|d| d.code.name().to_owned())
        .collect();
    assert!(
        codes.contains(&"D-UNION-EQUALITY".to_owned()),
        "{:#?}",
        all(&src)
    );
    assert!(codes.len() >= 2, "{:#?}", all(&src));
}

/// Records with no union anywhere still compare: an enum, an actor
/// reference, an array of numbers, a nested record, a table's row.
#[test]
fn a_record_with_no_union_compares_clean() {
    let decls = "enum E { a, b }\nactor K 8x8 {\n  loop { yield }\n}\n\
record In { e: E, xs: u8[2] }\nrecord R { k: K?, i: In, n: u8 }\nrecord Row { e: E, n: u8 }\n\
table t: Row (e, n) {\n  P: .a 1\n  Q: .b 2\n}\n\
var p: R = R(k: none, i: In(e: .a, xs: [1, 2]), n: 1)\nvar w: Row = Row(e: .a, n: 1)\n";
    let src = scene(decls, "  b = p == p\n  b = w != w\n  b = t.P == t.Q");
    assert_eq!(all(&src), Vec::<String>::new());
}

/// Two records of different types are the judge's D-TYPE-MISMATCH, not
/// this code, as two unions of different types are (08 Revision 40).
#[test]
fn records_of_two_types_are_a_type_mismatch() {
    let decls =
        format!("{HEAD}record T {{ m: M }}\nvar p: R = R(m: .On, n: 1)\nvar q: T = T(m: .On)\n");
    let src = scene(&decls, "  b = p == q");
    let codes: Vec<String> = checked(&src)
        .iter()
        .map(|d| d.code.name().to_owned())
        .collect();
    assert_eq!(codes, ["D-TYPE-MISMATCH"], "{:#?}", all(&src));
}

/// Rows of a table whose record holds a union compare as rows, by which
/// row (03 ▸ Tables), and are no record comparison.
#[test]
fn rows_of_a_record_holding_a_union_compare_as_rows() {
    let decls = format!("{HEAD}table t: R (m, n) {{\n  P: .On 1\n  Q: .Off 2\n}}\n");
    let src = scene(&decls, "  b = t.P == t.Q");
    assert_eq!(all(&src), Vec::<String>::new());
}
