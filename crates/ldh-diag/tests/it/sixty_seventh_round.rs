//! Rulings ▸ Sixty-seventh round 2: a compound assignment reports the core
//! form's code at its store, with the compound wording. `f += p` (a `px`
//! into an `fx` place) is D-NARROWING and `vel += pos` (a `v2` into a
//! `vel2` place) D-TYPE-MISMATCH, each in the second wording D-MIXED-TYPES
//! carried before, which D-MIXED-TYPES no longer has.

use ldh_diag::{Code, Diagnostic, Span};

fn at() -> Span {
    Span {
        file: "a.ldh".to_string(),
        start: 0,
        end: 1,
        line: 1,
        col: 1,
    }
}

fn args<'a>(expr: &'a str, got: &'a str, place: &'a str, want: &'a str) -> [(&'a str, &'a str); 5] {
    let article = if want.starts_with(['a', 'e', 'i', 'o', 'f']) {
        "an"
    } else {
        "a"
    };
    [
        ("expr", expr),
        ("got", got),
        ("place", place),
        ("article", article),
        ("want", want),
    ]
}

#[test]
fn narrowing_has_the_compound_wording() {
    // The remedy's holes are filled too, though the site writes its own.
    let mut a = args("f += p", "px", "f", "fx").to_vec();
    a.extend([("to", "fx"), ("clamp", "clamp(f + p, -128, 127.99609375)")]);
    let d = Diagnostic::from_catalog_also(Code::Narrowing, at(), &a).unwrap();
    assert_eq!(d.message, "f += p gives px, and f is an fx");
}

#[test]
fn type_mismatch_has_the_compound_wording() {
    let d = Diagnostic::from_catalog_also(
        Code::TypeMismatch,
        at(),
        &args("vel += pos", "v2", "vel", "vel2"),
    )
    .unwrap();
    assert_eq!(d.message, "vel += pos gives v2, and vel is a vel2");
}

#[test]
fn mixed_types_no_longer_has_a_second_wording() {
    assert_eq!(Code::MixedTypes.also_template(), None);
}
