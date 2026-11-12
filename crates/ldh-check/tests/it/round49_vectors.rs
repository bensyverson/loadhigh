//! Leaf `RZoSi3`, rulings ▸ Forty-ninth round 21 (question 302): a vector
//! with a scalar is typed by 04 §6's row. `v2 * s`, `s * v2` and `v2 / s`
//! are a `v2`, the same for `vel2`, each component by the scalar row with
//! `s` (D-MIXED-WIDTH where that row is an error); `Dir * s` is a `v2`
//! whose components take `s`'s row with an `i8`. A scalar before a vector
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
        "p * 2", "2 * p", "p / 2", "p * s", "s * p", "p / s", "p * i", "p * f", "p * x", "p * 1.5",
        "p / 0.5",
    ] {
        assert_eq!(type_of(e), "v2", "{e}");
    }
}

#[test]
fn a_vel2_times_or_over_a_scalar_is_a_vel2() {
    for e in [
        "v * 2", "2 * v", "v / 2", "v * i", "i * v", "v / i", "v * f", "v * 0.5",
    ] {
        assert_eq!(type_of(e), "vel2", "{e}");
    }
}

#[test]
fn a_dir_times_a_scalar_is_a_v2() {
    for e in [
        "d * 16", "16 * d", "d * s", "s * d", "d * w", "d * f", "d * x",
    ] {
        assert_eq!(type_of(e), "v2", "{e}");
    }
}

/// The corpus's idiom: a position moved by a direction scaled.
#[test]
fn a_position_plus_a_scaled_direction_is_a_v2() {
    assert_eq!(type_of("p + d * 16"), "v2");
    clean("let q: v2 = p + d * 16");
    clean("var q: v2 = p\n  q = q + d * s");
    clean("let q: vel2 = v * 2 + v / 4");
}

/// A component's row is an error where an integer too wide for the
/// component's fixed point meets it: `fx` holds ±127.996, so a `u8` scales
/// no `vel2`, and `px` holds ±32,767.996, so a `u16` scales no `v2`.
#[test]
fn a_component_whose_row_is_an_error_is_mixed_width() {
    assert_eq!(
        report(&proc_body("let q: vel2 = v * s")),
        ["D-MIXED-WIDTH u8 s with fx v: fx holds ±127.996"]
    );
    assert_eq!(
        report(&proc_body("let q: v2 = p / w")),
        ["D-MIXED-WIDTH u16 w with px p: px holds ±32,767.996"]
    );
    assert_eq!(
        report(&proc_body("let q: v2 = w * p")),
        ["D-MIXED-WIDTH u16 w with px p: px holds ±32,767.996"]
    );
}

/// The remedy keeps the vector where it stands and casts the integer.
#[test]
fn a_mixed_width_vector_keeps_its_operands_in_place() {
    let src = proc_body("let q: vel2 = v * s");
    let d = ldh_check::check(&[parse_ok(&src)]).diagnostics;
    assert_eq!(d.len(), 1);
    assert_eq!(
        d[0].remedy.as_deref(),
        Some("v * (s as fx) (interpreter-checked), or use px")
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
