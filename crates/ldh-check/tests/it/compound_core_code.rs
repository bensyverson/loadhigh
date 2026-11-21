//! A compound assignment reports the core form's code at its store
//! (rulings ▸ Sixty-seventh round 2): `f += p` is what `f = f + p` is,
//! D-NARROWING, and `vel += pos` D-TYPE-MISMATCH, each with the compound
//! wording and remedy; its D-MIXED-TYPES remedy converts the right side, as
//! today's checker's does, never the place. Unary minus on a vector is
//! legal, componentwise (Sixty-seventh round 3). A `clamp` whose arguments
//! are not one type casts every argument of the `clamp` written, not of the
//! `min` or `max` it becomes. Each test holds the elaborator and today's
//! checker to one answer, with and without the cargo feature `core-typing`.

use ldh_check::core_lang::debug::elaborated;

const DECLS: &str = "var n: u8 = 0
var w: u16 = 0
var f: fx = 0
var p: px = 0
var pos: v2 = (0, 0)
var vel: vel2 = (0, 0)
";

fn in_proc(body: &str) -> String {
    format!("{DECLS}proc go() {{\n  {body}\n}}\n")
}

fn parsed(src: &str) -> ldh_syntax::Parse {
    let p = ldh_syntax::check("t.ldh", src);
    assert!(p.errors().is_empty(), "{src}\n{:?}", p.errors());
    p
}

/// `ldh check`'s diagnostics as `CODE: message | remedy`.
fn checked(src: &str) -> Vec<String> {
    ldh_check::check(&[parsed(src)])
        .diagnostics
        .iter()
        .map(|d| {
            format!(
                "{}: {} | {}",
                d.code.name(),
                d.message,
                d.remedy.clone().unwrap_or_default()
            )
        })
        .collect()
}

/// The elaborator's own diagnostics, in the same form.
fn elaborator(src: &str) -> Vec<String> {
    let probe = elaborated(&[parsed(src)]);
    assert!(probe.defects.is_empty(), "{:?}\n{src}", probe.defects);
    probe
        .diags
        .iter()
        .map(|line| {
            // `CODE [at] message | remedy fix: …`, the wording alone: ldh
            // check's form above shows no fix.
            let (code, rest) = line.split_once(" [").expect("a code");
            let (_, said) = rest.split_once("] ").expect("a span");
            let said = said.split(" fix: ").next().unwrap_or(said);
            format!("{code}: {said}")
        })
        .collect()
}

/// Both checkers give exactly `want` for `src`.
#[track_caller]
fn both(src: &str, want: &[&str]) {
    assert_eq!(elaborator(src), want, "the elaborator:\n{src}");
    assert_eq!(checked(src), want, "ldh check:\n{src}");
}

// ---- C1: the core form's code at the store --------------------------------

#[test]
fn a_px_result_into_an_fx_place_is_narrowing() {
    both(
        &in_proc("f += p"),
        &[
            "D-NARROWING: f += p gives px, and f is an fx | write f += p as fx (interpreter-checked)",
        ],
    );
}

#[test]
fn an_operation_is_parenthesized_in_the_narrowing_remedy() {
    both(
        &in_proc("f += p + p"),
        &[
            "D-NARROWING: f += p + p gives px, and f is an fx | write f += (p + p) as fx \
           (interpreter-checked)",
        ],
    );
}

#[test]
fn a_v2_result_into_a_vel2_place_is_a_type_mismatch() {
    both(
        &in_proc("vel += pos"),
        &[
            "D-TYPE-MISMATCH: vel += pos gives v2, and vel is a vel2 | add a vel2 to vel, or make \
           vel a v2",
        ],
    );
}

#[test]
fn a_vel2_scaled_by_a_px_converts_the_scalar() {
    both(
        &in_proc("vel *= p"),
        &[
            "D-TYPE-MISMATCH: vel *= p gives v2, and vel is a vel2 | write vel *= p as fx \
           (interpreter-checked)",
        ],
    );
}

// ---- C1: the compound's D-MIXED-TYPES remedy converts the right side ------

#[test]
fn a_wider_integer_value_is_cast_to_the_place_interpreter_checked() {
    both(
        &in_proc("n -= w"),
        &[
            "D-MIXED-TYPES: n -= w mixes u8 n with u16 w; two numbers that meet are one type | \
           write n -= w as u8 (interpreter-checked)",
        ],
    );
}

#[test]
fn the_operator_is_written_from_its_token() {
    both(
        &in_proc("n-=w"),
        &[
            "D-MIXED-TYPES: n-=w mixes u8 n with u16 w; two numbers that meet are one type | \
           write n -= w as u8 (interpreter-checked)",
        ],
    );
}

#[test]
fn a_fixed_point_value_into_an_integer_place_names_both_conversions() {
    both(
        &in_proc("n += f"),
        &[
            "D-MIXED-TYPES: n += f mixes u8 n with fx f; two numbers that meet are one type | \
           write n += round(f) as u8, or n += f as u8 to floor",
        ],
    );
    both(
        &in_proc("n -= f * 2"),
        &[
            "D-MIXED-TYPES: n -= f * 2 mixes u8 n with fx f * 2; two numbers that meet are one \
           type | write n -= round(f * 2) as u8, or n -= (f * 2) as u8 to floor",
        ],
    );
}

#[test]
fn a_fixed_point_literal_into_an_integer_place_writes_an_integer() {
    both(
        &in_proc("n += 0.5"),
        &[
            "D-MIXED-TYPES: n += 0.5 mixes u8 n with fx 0.5; two numbers that meet are one type | \
           write an integer: 0.5 rounds to 1",
        ],
    );
}

// ---- D2: unary minus on a vector --------------------------------------------

#[test]
fn unary_minus_on_a_vector_is_componentwise() {
    both(&in_proc("vel = -vel"), &[]);
    both(&in_proc("pos = -pos"), &[]);
    both(&in_proc("let a: v2 = -(pos + vel)"), &[]);
}

// ---- clamp: every argument of the clamp written is cast ---------------------

#[test]
fn clamp_casts_every_argument_of_the_clamp_written() {
    both(
        "fn g(lo: i8, hi: u8) -> i16 {\n  return clamp(3, lo, hi)\n}\n",
        &[
            "D-MIXED-TYPES: clamp(3, lo, hi) mixes i8 lo with u8 hi; two numbers that meet are \
           one type | write clamp(3, (lo as i16), (hi as i16))",
        ],
    );
    both(
        "fn g(v: i8, lo: u8, hi: i8) -> i16 {\n  return clamp(v, lo, hi)\n}\n",
        &[
            "D-MIXED-TYPES: clamp(v, lo, hi) mixes i8 v with u8 lo; two numbers that meet are \
           one type | write clamp((v as i16), (lo as i16), (hi as i16))",
        ],
    );
}
