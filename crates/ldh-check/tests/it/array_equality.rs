//! `==` and `!=` on two arrays or two rings (leaf `LpVVNJ`; 04 §6
//! Revision 202): a pair with no row, refused.

use super::rv101_probes::{HEAD, all, diags_files, scene};

/// 04 §6 has no row for two arrays or two rings: a pair with no row is
/// D-TYPE-MISMATCH (question 547 asks whether arrays should compare).
#[test]
fn a_two_arrays_of_numbers_are_refused() {
    let got = all(&scene(
        "var p: u8[2] = [1, 2]\nvar q: u8[2] = [1, 2]\n",
        "  b = p == q",
    ));
    assert_eq!(
        got,
        [
            "t.ldh:5:7 D-TYPE-MISMATCH: expected a value, not an array, in operand of ==, found u8[2] (p)"
        ]
    );
    let d = diags_files(&[(
        "t.ldh",
        &scene(
            "var p: u8[2] = [1, 2]\nvar q: u8[2] = [1, 2]\n",
            "  b = p == q",
        ),
    )]);
    assert_eq!(
        d[0].remedy.as_deref(),
        Some("== takes no array: compare the elements one by one, p[i] == q[i] in a for loop")
    );
}

#[test]
fn a_two_rings_are_refused() {
    let got = all(&scene(
        "var p: ring<u8, 2>\nvar q: ring<u8, 2>\n",
        "  b = p != q",
    ));
    assert_eq!(
        got,
        [
            "t.ldh:5:7 D-TYPE-MISMATCH: expected a value, not a ring, in operand of !=, found ring<u8, 2> (p)"
        ]
    );
}

/// An array of unions: the union is the error, the remedy the loop.
#[test]
fn a_two_arrays_of_unions_are_one_union_equality() {
    let got = all(&scene(
        "union M { On, Off }\nvar p: M[2] = [.On, .Off]\nvar q: M[2] = [.On, .Off]\n",
        "  b = p == q",
    ));
    assert_eq!(
        got,
        [
            "t.ldh:6:7 D-UNION-EQUALITY: p == q compares union M with ==; a union is tested with is or match"
        ]
    );
}

/// F2: an array of records holding a union: the record's wording.
#[test]
fn a_two_arrays_of_records_holding_a_union_are_one_union_equality() {
    let decls = format!(
        "{HEAD}var p: R[2] = [R(n: 1, m: .On), R(n: 1, m: .On)]\nvar q: R[2] = [R(n: 1, m: .On), R(n: 1, m: .On)]\n"
    );
    let src = scene(&decls, "  b = p == q");
    let got = all(&src);
    assert_eq!(
        got,
        [
            "t.ldh:7:7 D-UNION-EQUALITY: p == q compares record R, whose field m holds union M, with ==; a union is tested with is or match"
        ]
    );
    let d = diags_files(&[("t.ldh", &src)]);
    assert_eq!(
        d[0].remedy.as_deref(),
        Some(
            "compare the elements one by one in a for loop, and in each m with is or match, the others with =="
        )
    );
}

/// A nested array, an array of records with no union, an array through an
/// actor's chain: each is one refusal.
#[test]
fn a_other_arrays_are_refused_once() {
    for (decls, e) in [
        ("var p: u8[2][2]\n", "p == p"),
        ("record C { x: u8 }\nvar p: C[2]\n", "p != p"),
        ("var p: u8[2]\nvar q: u8[3]\n", "p == q"),
        ("var p: u8[2]\n", "p == [1, 2]"),
        ("var p: u8[2]\n", "[1, 2] != p"),
        (
            "actor K 8x8 {\n  xs: u8[2] = [1, 2]\n  loop { yield }\n}\nvar k: K? = none\n",
            "k?.xs == k?.xs",
        ),
    ] {
        let got = all(&scene(decls, &format!("  b = {e}")));
        assert!(
            got.len() == 1 && got[0].contains("D-TYPE-MISMATCH"),
            "{e} over {decls:?}: {got:#?}"
        );
    }
}

/// A condition and a test's `expect` are refused as a value is.
#[test]
fn a_arrays_compared_in_a_condition_or_an_expect_are_refused() {
    let decls = "var p: u8[2] = [1, 2]\nvar q: u8[2] = [1, 2]\n";
    for src in [
        format!("{decls}scene S {{\n  if p != q {{\n    wait 1\n  }}\n  loop {{ yield }}\n}}\n"),
        format!(
            "{decls}scene S {{\n  loop {{ yield }}\n}}\ntest T \"t\" {{\n  expect p == q\n}}\n"
        ),
    ] {
        let got = all(&src);
        assert!(
            got.len() == 1 && got[0].contains("D-TYPE-MISMATCH: expected a value, not an array"),
            "{src}\n{got:#?}"
        );
    }
}

/// Arrays of two types are the pair's fault, a union inside one or not, as
/// a union beside another type is D-TYPE-MISMATCH.
#[test]
fn a_arrays_of_two_types_one_of_unions_are_a_mismatch() {
    let decls = "union M { On, Off }\nvar p: u8[2]\nvar q: M[2]\n";
    for e in ["p == q", "q == p"] {
        let got = all(&scene(decls, &format!("  b = {e}")));
        assert!(
            got.len() == 1 && got[0].contains("D-TYPE-MISMATCH"),
            "{e}: {got:#?}"
        );
    }
}

/// An element compares as its type does, and a record with an array field
/// compares field by field (03 ▸ Records, Revision 184): neither changes.
#[test]
fn a_elements_and_records_with_array_fields_still_compare() {
    for (decls, e) in [
        ("var p: u8[2] = [1, 2]\n", "p[0] == p[1]"),
        ("record C { xs: u8[2] }\nvar p: C\n", "p == p"),
    ] {
        let got = all(&scene(decls, &format!("  b = {e}")));
        assert_eq!(got, Vec::<String>::new(), "{e}");
    }
}
