//! `==` and `!=` on two arrays or two rings (leaf `LpVVNJ`; 04 §6
//! Revision 202): two rings are a pair with no row, refused, and arrays
//! holding a union are D-UNION-EQUALITY. Two arrays of one type compare
//! element by element since the Eighty-eighth round 16 (question 547; 04
//! §6 Revision 204; round88_rules.rs), so the tests that refused them are
//! gone and one says they compare.

use super::rv101_probes::{HEAD, all, diags_files, scene};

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

/// A condition and a test's `expect` compare two arrays as a value does
/// (rulings ▸ Eighty-eighth round 16; until then each was refused).
#[test]
fn a_arrays_compared_in_a_condition_or_an_expect_compare() {
    let decls = "var p: u8[2] = [1, 2]\nvar q: u8[2] = [1, 2]\n";
    for src in [
        format!("{decls}scene S {{\n  if p != q {{\n    wait 1\n  }}\n  loop {{ yield }}\n}}\n"),
        format!(
            "{decls}scene S {{\n  loop {{ yield }}\n}}\ntest T \"t\" {{\n  expect p == q\n}}\n"
        ),
    ] {
        assert_eq!(all(&src), Vec::<String>::new(), "{src}");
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

/// A chain's optional array of unions, or of records holding one, beside
/// `none` is its presence test, which compares no union (08 ▸
/// D-UNION-EQUALITY: "An optional union compared with none is not this
/// code"); it was D-UNION-EQUALITY.
#[test]
fn a_chains_optional_array_of_unions_beside_none_is_clean() {
    let decls = "union M { On, Off }\nrecord R { m: M }\nactor K 8x8 {\n  ms: M[2] = [.On, .Off]\n  rs: R[1] = [R(m: .On)]\n  loop { yield }\n}\npool ks: K[2]\n";
    let got = all(&scene(
        decls,
        "  b = ks[0]?.ms != none\n  b = ks[0]?.rs == none",
    ));
    assert_eq!(got, Vec::<String>::new());
}
