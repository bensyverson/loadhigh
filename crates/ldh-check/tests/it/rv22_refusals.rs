//! Programs review rv22 found `ldh check` accepted and the interpreter
//! cannot run rightly (leaf `1RMWGH`; the programs are the probes in
//! crates/ldh-interp/tests/it/rv22/): `every 0`, a wait counted by a
//! signed or negative value, a literal its comparison's or cast's type
//! does not hold, a scalar before a vector under `/` or `-`, literal
//! arithmetic past 64 bits, and the checker's own depth limit. Each with
//! the nearest legal program, which stays clean.

fn parse_ok(src: &str) -> ldh_syntax::Parse {
    let parse = ldh_syntax::check("t.ldh", src);
    assert!(parse.errors().is_empty(), "{:?}", parse.errors());
    parse
}

fn full(src: &str) -> Vec<ldh_diag::Diagnostic> {
    ldh_check::check(&[parse_ok(src)]).diagnostics
}

fn codes(src: &str) -> Vec<String> {
    full(src).iter().map(|d| d.code.name().to_owned()).collect()
}

/// The one diagnostic `src` gives, which has code `code`.
#[track_caller]
fn one(src: &str, code: &str) -> ldh_diag::Diagnostic {
    let all = full(src);
    assert_eq!(all.len(), 1, "{:?}", codes(src));
    let d = all.into_iter().next().expect("one diagnostic");
    assert_eq!(d.code.name(), code, "{}", d.message);
    d
}

#[track_caller]
fn clean(src: &str) {
    assert!(codes(src).is_empty(), "{src}\n{:?}", codes(src));
}

/// A scene whose script is `body`, after the globals `vars`.
fn scene(vars: &str, body: &str) -> String {
    format!("{vars}\nscene S {{\n  {body}\n  loop {{ yield }}\n}}\nstart S\n")
}

// ---- every 0 ----------------------------------------------------------------

#[test]
fn every_zero_is_refused_as_a_wait_of_nothing() {
    let src =
        "var n: u8 = 0\nscene S {\n  every 0 {\n    n += 1\n  }\n  loop { yield }\n}\nstart S\n";
    let d = one(src, "D-WAIT-ZERO");
    assert_eq!(d.message, "every 0 waits nothing between runs");
    assert_eq!(
        d.remedy.as_deref(),
        Some("write every frame, or a count from 1")
    );
    assert_eq!((d.primary.line, d.primary.col), (3, 9));
    assert_eq!(d.item.as_deref(), Some("scene S, handler every 0"));
}

#[test]
fn every_one_and_every_frame_stay_clean() {
    for trigger in ["every 1", "every frame", "every 60"] {
        clean(&format!(
            "var n: u8 = 0\nscene S {{\n  {trigger} {{\n    n += 1\n  }}\n  loop {{ yield }}\n}}\nstart S\n"
        ));
    }
}

// ---- a wait's count ---------------------------------------------------------

#[test]
fn a_wait_counted_by_a_signed_value_is_a_mismatch() {
    let d = one(
        &scene("var m: i8 = -1", "yield\n  wait m"),
        "D-TYPE-MISMATCH",
    );
    assert_eq!(
        d.message,
        "expected an unsigned integer in count of wait, found i8 (m)"
    );
    assert!(d.fixes.is_empty());
}

#[test]
fn a_wait_counted_by_a_fixed_point_value_is_a_mismatch() {
    let d = one(&scene("var t: fx = 1.5", "wait t"), "D-TYPE-MISMATCH");
    assert_eq!(
        d.message,
        "expected an unsigned integer in count of wait, found fx (t)"
    );
}

#[test]
fn a_wait_counted_by_a_negative_constant_is_out_of_range() {
    for (count, line) in [("-1", "wait -1"), ("0 - 3", "wait 0 - 3")] {
        let d = one(&scene("", line), "D-LITERAL-RANGE");
        assert_eq!(
            d.message,
            format!("{count} does not fit a count of ticks in {line}")
        );
        assert_eq!(d.remedy.as_deref(), Some("write a count of 1 or more"));
    }
}

#[test]
fn a_wait_in_a_task_and_a_handler_is_checked_too() {
    let src = "var m: i16 = 2\ntask t() {\n  wait m\n}\nscene S {\n  on press a {\n    wait m\n  }\n  loop { yield }\n}\nstart S\n";
    assert_eq!(codes(src), ["D-TYPE-MISMATCH", "D-TYPE-MISMATCH"]);
}

#[test]
fn unsigned_waits_and_signed_conditions_stay_clean() {
    for (vars, body) in [
        ("var d: u8 = 3", "wait d"),
        ("var d: u16 = 300", "wait d"),
        ("var d: u32 = 4294967295", "wait d"),
        ("var xs: u8[4]", "wait xs.len"),
        ("", "wait 3"),
        ("", "wait 2 + 1"),
        ("var m: i8 = -1", "wait until m < 0"),
        ("var m: i8 = -1", "wait (m as u8)"),
        ("", "wait press a"),
    ] {
        clean(&scene(vars, body));
    }
}

// ---- a literal beside its comparison's or cast's type -----------------------

#[test]
fn a_literal_past_its_comparisons_type_is_out_of_range() {
    for (expr, value) in [
        ("w < 256", "256"),
        ("256 > w", "256"),
        ("w == 256", "256"),
        ("w != 300", "300"),
        ("w < -1", "-1"),
    ] {
        let src = scene(
            "var w: u8 = 7\nvar lt: bool = false",
            &format!("lt = {expr}"),
        );
        let d = one(&src, "D-LITERAL-RANGE");
        assert_eq!(
            d.message,
            format!("{value} does not fit u8 (max 255) in a comparison with w"),
            "{expr}"
        );
    }
}

#[test]
fn a_literal_past_a_fixed_point_comparison_is_out_of_range() {
    let src = scene("var f: fx = 1.0\nvar lt: bool = false", "lt = f < 200");
    let d = one(&src, "D-LITERAL-RANGE");
    assert_eq!(
        d.message,
        "200 does not fit fx (max 127.996) in a comparison with f"
    );
}

#[test]
fn comparisons_whose_literal_fits_stay_clean() {
    for (vars, expr) in [
        ("var w: u8 = 7", "w < 255"),
        ("var w: u8 = 7", "w <= 255"),
        ("var w: u8 = 7", "0 == w"),
        ("var i: i8 = 1", "i < -1"),
        ("var x: u16 = 7", "x < 300"),
        // A sum widened by its written cast: `w + 256` itself is
        // D-LITERAL-RANGE since the hard line (Fifty-second round 1).
        ("var w: u8 = 7", "(w as u16) + 256 > 300"),
        ("var f: fx = 1.0", "f < 100"),
        ("", "300 > 256"),
    ] {
        clean(&scene(
            &format!("{vars}\nvar lt: bool = false"),
            &format!("lt = {expr}"),
        ));
    }
}

#[test]
fn a_checked_cast_of_a_literal_its_type_does_not_hold_is_out_of_range() {
    for (operand, ty, max) in [
        ("(0 - 1)", "u8", "255"),
        ("300", "u8", "255"),
        ("200", "i8", "127"),
    ] {
        let src = scene(
            &format!("var c: {ty} = 0"),
            &format!("c = {operand} as {ty}"),
        );
        let d = one(&src, "D-LITERAL-RANGE");
        assert_eq!(
            d.message,
            format!("{operand} does not fit {ty} (max {max}) in a cast")
        );
        assert_eq!(
            d.remedy,
            Some(format!(
                "write as! {ty} to take the low bits, or a value the type holds"
            ))
        );
    }
}

#[test]
fn casts_that_hold_or_wrap_stay_clean() {
    for (ty, expr) in [
        ("u8", "(0 - 1) as! u8"),
        ("u8", "300 as! u8"),
        ("u8", "200 as u8"),
        ("i8", "(0 - 1) as i8"),
        ("fx", "100 as fx"),
    ] {
        clean(&scene(&format!("var c: {ty} = 0"), &format!("c = {expr}")));
    }
}

// ---- a scalar before a vector -----------------------------------------------

const VECS: &str = "var p: v2 = (4, 8)\nvar q: v2 = (0, 0)\nvar w: vel2 = (1.0, 2.0)\nvar u: vel2 = (0.0, 0.0)\nvar s: u8 = 3";

#[test]
fn a_scalar_over_a_vector_is_a_mismatch_at_the_vector() {
    for (stmt, vec, ty) in [("q = 64 / p", "p", "v2"), ("u = 0.5 / w", "w", "vel2")] {
        let d = one(&scene(VECS, stmt), "D-TYPE-MISMATCH");
        assert_eq!(
            d.message,
            format!("expected a number in operand of /, found {ty} ({vec})")
        );
        let num = stmt.split(" = ").nth(1).and_then(|r| r.split(" / ").next());
        assert_eq!(
            d.remedy,
            Some(format!(
                "divide the vector by the number, {vec} / {}; nothing divides a number by a vector",
                num.unwrap_or("")
            ))
        );
    }
}

#[test]
fn a_scalar_minus_a_vector_is_a_mismatch_at_the_scalar() {
    for (stmt, scalar, got, vec, ty) in [
        ("q = 1 - p", "1", "u8", "p", "v2"),
        ("q = s - p", "s", "u8", "p", "v2"),
        ("u = 2 - w", "2", "u8", "w", "vel2"),
    ] {
        let d = one(&scene(VECS, stmt), "D-TYPE-MISMATCH");
        assert_eq!(
            d.message,
            format!("expected {ty} in operand of -, found {got} ({scalar})")
        );
        assert_eq!(
            d.remedy,
            Some(format!(
                "write a vector on both sides of -, ({scalar}, {scalar}) - {vec}"
            ))
        );
    }
}

/// A typed integer scalar scales a vector through its cast to `px`: `s * p`
/// with `s: u8` is D-MIXED-TYPES since the hard line (rulings ▸
/// Fifty-second round 3; hard_line.rs).
#[test]
fn vector_sums_and_a_scalar_times_a_vector_stay_clean() {
    for stmt in [
        "q = 3 * p",
        "q = (s as px) * p",
        "q = p - p",
        "q = p - (1, 1)",
        "q = (1, 1) - p",
        "q = p + w",
        "u = w - w",
        "q = p / 2",
    ] {
        clean(&scene(VECS, stmt));
    }
}

// ---- literal arithmetic past 64 bits ----------------------------------------

#[test]
fn literal_arithmetic_past_64_bits_is_refused() {
    for expr in [
        "3000000000 * 3000000000 * 3000000000",
        "-(0 - 9223372036854775807 - 1)",
        "9223372036854775807 + 1",
        "(0 - 9223372036854775807 - 1) / (0 - 1)",
    ] {
        let src = scene("var big: bool = false", &format!("big = {expr} > 0"));
        let d = one(&src, "D-LITERAL-RANGE");
        assert_eq!(
            d.message,
            format!("{expr} does not fit 64 bits in literal arithmetic")
        );
        assert_eq!(
            d.remedy.as_deref(),
            Some("use smaller values: arithmetic on literals alone is exact within 64 bits")
        );
    }
}

#[test]
fn literal_arithmetic_within_64_bits_stays_clean() {
    for expr in [
        "3000000000 * 3000000000",
        "9223372036854775807",
        "0 - 9223372036854775807 - 1",
        "9223372036854775807 - 1 + 1",
    ] {
        clean(&scene(
            "var big: bool = false",
            &format!("big = {expr} > 0"),
        ));
    }
}

// ---- the checker's own depth limit ------------------------------------------

/// `n` nested calls of a fn over a local, in a `let` of proc `f`; `extra`
/// is a second statement.
fn nested(n: usize, extra: &str) -> String {
    let (open, close) = ("g(".repeat(n), ")".repeat(n));
    format!(
        "fn g(x: u8) -> u8 {{ return x }}\nvar a: u8 = 1\nproc f() {{\n  let y: u8 = 2\n  let x: u8 = {open}y{close}\n  a = x\n{extra}}}\n"
    )
}

#[test]
fn an_expression_past_the_checkers_depth_limit_is_reported() {
    let d = one(&nested(256, ""), "D-NESTING-TOO-DEEP");
    assert_eq!(d.message, "y nests deeper than 256 levels");
    assert_eq!(
        d.remedy.as_deref(),
        Some("bind an inner part to a let first, or move it into a fn")
    );
    assert_eq!(d.item.as_deref(), Some("proc f"));
    assert_eq!(d.primary.line, 5);
}

#[test]
fn the_depth_limit_is_reported_once_per_item() {
    let (open, close) = ("g(".repeat(256), ")".repeat(256));
    let src = nested(256, &format!("  a = {open}y{close}\n"));
    assert_eq!(codes(&src), ["D-NESTING-TOO-DEEP"]);
}

#[test]
fn an_expression_within_the_depth_limit_stays_clean() {
    clean(&nested(255, ""));
}
