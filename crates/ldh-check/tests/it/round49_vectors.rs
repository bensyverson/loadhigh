//! Leaf `RZoSi3`, rulings ▸ Forty-ninth round 21 (question 302): a vector
//! with a scalar is typed by 04 §6's row. `v2 * s`, `s * v2` and `v2 / s`
//! are a `v2`, the same for `vel2`, each component by the scalar row with
//! `s`; `Dir * s` is a `v2` whose components take `s`'s row with a `px`.
//! Under the hard line (rulings ▸ Fifty-second round 3) an integer `s`
//! beside the vector's component is D-MIXED-TYPES, so a literal, an `fx`,
//! a `px` or a written cast scales one. A scalar before a vector
//! under `/` or `-` stays D-TYPE-MISMATCH (rv22_refusals.rs).

fn parse_ok(src: &str) -> ldh_syntax::Parse {
    let parse = ldh_syntax::check("t.ldh", src);
    assert!(parse.errors().is_empty(), "{src}\n{:?}", parse.errors());
    parse
}

/// Each diagnostic as `CODE message`.
fn report(src: &str) -> Vec<String> {
    ldh_check::check(&[parse_ok(src)])
        .diagnostics
        .iter()
        .map(|d| format!("{} {}", d.code.name(), d.message))
        .collect()
}

/// A proc taking `p: v2`, `v: vel2`, `d: Dir`, `s: u8`, `i: i8`, `w: u16`,
/// `f: fx` and `x: px`, whose body is `body`.
fn proc_body(body: &str) -> String {
    format!("proc t(p: v2, v: vel2, d: Dir, s: u8, i: i8, w: u16, f: fx, x: px) {{\n  {body}\n}}\n")
}

#[track_caller]
fn clean(body: &str) {
    let src = proc_body(body);
    assert_eq!(report(&src), Vec::<String>::new(), "{src}");
}

/// The type `e` is given, read from the mismatch against a `bool`.
#[track_caller]
fn type_of(e: &str) -> String {
    let src = proc_body(&format!("let b: bool = {e}"));
    let got = report(&src);
    assert_eq!(got.len(), 1, "{src}\n{got:#?}");
    let msg = &got[0];
    assert!(msg.starts_with("D-TYPE-MISMATCH"), "{msg}");
    let found = msg.split("found ").nth(1).expect("a found type");
    found.split(' ').next().unwrap_or("").to_owned()
}

#[test]
fn a_v2_times_or_over_a_scalar_is_a_v2() {
    for e in [
        "p * 2",
        "2 * p",
        "p / 2",
        "p * f",
        "p * x",
        "p * 1.5",
        "p / 0.5",
        "p * (s as px)",
        "(s as px) * p",
        "p / (s as px)",
        "p * (i as px)",
    ] {
        assert_eq!(type_of(e), "v2", "{e}");
    }
}

#[test]
fn a_vel2_times_or_over_a_scalar_is_a_vel2() {
    for e in [
        "v * 2",
        "2 * v",
        "v / 2",
        "v * f",
        "v * 0.5",
        "v * (i as fx)",
        "(i as fx) * v",
        "v / (i as fx)",
    ] {
        assert_eq!(type_of(e), "vel2", "{e}");
    }
}

/// Question 402 (a): `Dir` is a unit `v2`, so an integer scales it only
/// through its cast to `px`.
#[test]
fn a_dir_times_a_scalar_is_a_v2() {
    for e in [
        "d * 16",
        "16 * d",
        "d * f",
        "d * x",
        "d * (s as px)",
        "(w as px) * d",
    ] {
        assert_eq!(type_of(e), "v2", "{e}");
    }
}

/// The corpus's idiom: a position moved by a direction scaled.
#[test]
fn a_position_plus_a_scaled_direction_is_a_v2() {
    assert_eq!(type_of("p + d * 16"), "v2");
    clean("let q: v2 = p + d * 16");
    clean("var q: v2 = p\n  q = q + d * (s as px)");
    clean("let q: vel2 = v * 2 + v / 4");
}

/// The hard line (rulings ▸ Fifty-second round 3): an integer scaling a
/// vector meets the vector's component, an `fx` or a `px`, and is
/// D-MIXED-TYPES at every width; question 302's per-row error (a `u8`
/// beside `fx`, a `u16` beside `px`) is now every integer's.
#[test]
fn an_integer_scaling_a_vector_is_mixed() {
    for (body, want) in [
        ("let q: vel2 = v * s", "v * s mixes vel2 v with u8 s"),
        ("let q: vel2 = v * i", "v * i mixes vel2 v with i8 i"),
        ("let q: v2 = p / w", "p / w mixes v2 p with u16 w"),
        ("let q: v2 = w * p", "w * p mixes u16 w with v2 p"),
        ("let q: v2 = p * s", "p * s mixes v2 p with u8 s"),
        ("let q: v2 = d * s", "d * s mixes Dir d with u8 s"),
    ] {
        let want = format!("D-MIXED-TYPES {want}; two numbers that meet are one type");
        assert_eq!(report(&proc_body(body)), [want], "{body}");
    }
}

/// The remedy keeps the vector where it stands and casts the integer.
#[test]
fn a_mixed_vector_keeps_its_operands_in_place() {
    let src = proc_body("let q: vel2 = v * s");
    let d = ldh_check::check(&[parse_ok(&src)]).diagnostics;
    assert_eq!(d.len(), 1);
    assert_eq!(
        d[0].remedy.as_deref(),
        // No `, or use px` beside a vel2, whose px scalar would make a v2
        // (review rv34, leaf `saTHJQ`).
        Some("write v * (s as fx) (interpreter-checked)")
    );
}

/// Nothing divides a number by a vector, and `-` takes a vector on both
/// sides (question 291): typing the scalar row leaves these refused.
#[test]
fn a_scalar_before_a_vector_under_div_or_sub_stays_refused() {
    let got = report(&proc_body("let q: v2 = 64 / p"));
    assert_eq!(got.len(), 1, "{got:#?}");
    assert!(got[0].starts_with("D-TYPE-MISMATCH"), "{got:#?}");
    let got = report(&proc_body("let q: v2 = 1 - p"));
    assert_eq!(got.len(), 1, "{got:#?}");
    assert!(got[0].starts_with("D-TYPE-MISMATCH"), "{got:#?}");
}
