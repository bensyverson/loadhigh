//! The fixes for review rv14 beyond its probes (leaf `zhP8OR`): a union
//! compared with a value of another type is D-TYPE-MISMATCH before it is
//! D-UNION-EQUALITY (M2), two variants compared get no `is` test of a
//! variant (L1), and a bare name that spells a variant names it (L2).

use ldh_diag::Diagnostic;

fn checked(src: &str) -> Vec<Diagnostic> {
    let parse = ldh_syntax::check("t.ldh", src);
    assert!(parse.errors().is_empty(), "{src}\n{:?}", parse.errors());
    let parses = [parse];
    ldh_check::check(&parses).diagnostics
}

/// Each diagnostic as `CODE: message | remedy`.
fn all(src: &str) -> Vec<String> {
    checked(src)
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

const UNIONS: &str =
    "enum Mood { calm, angry }\nunion Act { Idle, Move(by: i8) }\nunion Two { One, Pair(n: u8) }\n";

fn compare(cmp: &str) -> Vec<String> {
    all(&format!(
        "{UNIONS}proc p(m: Mood, a: Act, t: Two) {{\n  if {cmp} {{ }}\n}}\n"
    ))
}

#[test]
fn a_union_compared_with_another_type_is_a_type_mismatch() {
    let cases = [
        (
            "Act.Idle == m",
            "expected Mood in a comparison with m, found Act (Act.Idle)",
        ),
        (
            "m == Act.Idle",
            "expected Mood in a comparison with m, found Act (Act.Idle)",
        ),
        (
            "Act.Move(by: 1) == t",
            "expected Two in a comparison with t, found Act (Act.Move(by: 1))",
        ),
        (
            "t == Act.Idle",
            "expected Two in a comparison with t, found Act (Act.Idle)",
        ),
        (
            "a != t",
            "expected Act in a comparison with a, found Two (t)",
        ),
    ];
    for (cmp, message) in cases {
        let got = compare(cmp);
        assert_eq!(got.len(), 1, "{cmp}: {got:#?}");
        assert!(
            got[0].starts_with(&format!("D-TYPE-MISMATCH: {message} | ")),
            "{cmp}: {got:#?}"
        );
    }
}

#[test]
fn two_variants_compared_are_told_to_test_a_value() {
    for cmp in ["Act.Idle == Act.Move", "Act.Move != Act.Idle"] {
        let got = compare(cmp);
        assert_eq!(got.len(), 1, "{cmp}: {got:#?}");
        assert!(
            got[0].ends_with("| test a value of Act with is, or match on it"),
            "{cmp}: {got:#?}"
        );
    }
}

#[test]
fn a_bare_name_spelling_a_variant_names_it_in_the_remedy() {
    // `Idle` alone is D-BARE-MEMBER as well, with its own fix.
    let got = compare("a == Idle");
    let eq: Vec<&String> = got
        .iter()
        .filter(|d| d.starts_with("D-UNION-EQUALITY"))
        .collect();
    assert_eq!(eq.len(), 1, "{got:#?}");
    assert!(
        eq[0].contains("write a is .Idle, or match on a"),
        "{got:#?}"
    );
}
