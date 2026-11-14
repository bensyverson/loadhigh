//! Review rv35's probes of commit f2dcbc5 in ldh-interp (the hard line and
//! the overflow debug check): every integer type at its bounds, literal
//! operands beside typed ones, literal-only locals, untyped top-level
//! `let`s, the wrapping and saturating forms, min/max/clamp, ranges,
//! vectors and fixed point. The F<n> probes were `#[ignore]`d red until
//! leaf `yNevpO` fixed them; the rest pin what was checked and found sound.

use ldh_interp::RunError;
use ldh_ir::TraceRecord;

use crate::support::{input, run};

mod fixes;

const VARS: &str = "game T { target: dmg, edition: 1 }\n\
var a8: u8 = 0\nvar b8: u8 = 0\nvar s8: i8 = 0\nvar t8: i8 = 0\n\
var a16: u16 = 0\nvar b16: u16 = 0\nvar s16: i16 = 0\nvar t16: i16 = 0\n\
var a32: u32 = 0\nvar b32: u32 = 0\nvar s32: i32 = 0\nvar t32: i32 = 0\n\
var f: fx = 0.0\nvar g: fx = 0.0\nvar p: px = 0.0\nvar ok: bool = false\n\
var v: v2 = (0, 0)\nvar vel: vel2 = (0, 0)\n";

/// What a program did: refused (the checker's codes), stopped (the error),
/// or ran (`name`'s value in the last record).
#[derive(Debug, PartialEq)]
enum Out {
    Refused(Vec<String>),
    Stopped(String),
    Ran(i64),
}

fn outcome(top: &str, stmts: &str, name: &str) -> Out {
    let src = format!("{VARS}{top}\nscene S {{\n{stmts}\n  loop {{ yield }}\n}}\nstart S\n");
    let parse = ldh_syntax::check("t.ldh", &src);
    assert!(parse.errors().is_empty(), "{stmts}\n{:?}", parse.errors());
    let files = vec![parse];
    let errors: Vec<String> = crate::support::check(&files)
        .diagnostics
        .iter()
        .filter(|d| d.severity == ldh_diag::Severity::Error)
        .map(|d| d.code.name().to_string())
        .collect();
    if !errors.is_empty() {
        return Out::Refused(errors);
    }
    match run(&files, &input(1, &[])) {
        Err(e) => Out::Stopped(stopped(&e)),
        Ok(r) => {
            let last: &TraceRecord = r.last().expect("a record");
            Out::Ran(last.vars[name])
        }
    }
}

fn stopped(e: &RunError) -> String {
    format!("{e:?}")
}

// ---- deep expressions whose innermost operation overflows ----------------------

/// The largest `n` for which `make(n)` parses and checks with no error.
fn deepest_clean(make: &dyn Fn(usize) -> String) -> usize {
    let ok = |n: usize| {
        let parse = ldh_syntax::check("t.ldh", &make(n));
        parse.errors().is_empty()
            && !crate::support::check(&[parse])
                .diagnostics
                .iter()
                .any(|d| d.severity == ldh_diag::Severity::Error)
    };
    let (mut lo, mut hi) = (1, 2);
    while ok(hi) && hi < 4096 {
        (lo, hi) = (hi, hi * 2);
    }
    while hi - lo > 1 {
        let mid = (lo + hi) / 2;
        if ok(mid) {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    lo
}

/// A scene that evaluates `expr` into `x`, an `i8`; `a` is 1, `z` 0 and
/// `n` -128.
fn deep_program(expr: &str) -> String {
    format!(
        "game T {{ target: dmg, edition: 1 }}\nfn g(v: i8) -> i8 {{ return v }}\nvar a: i8 = 1\nvar z: i8 = 0\nvar n: i8 = -128\nvar x: i8 = 0\nscene S {{\n  x = {expr}\n  loop {{ yield }}\n}}\nstart S\n"
    )
}

/// The deepest clean `make(n)` must stop with the overflow debug check (or
/// meet rv22's named checker gap at the checker's own limit), never
/// overflow the stack: the error is built at the deepest frame and carried
/// up through every one.
fn deepest_overflows(make: &dyn Fn(usize) -> String) {
    let depth = deepest_clean(make);
    let files = crate::support::parse_clean("t.ldh", &make(depth));
    match run(&files, &input(1, &[])) {
        Err(RunError::Debug {
            check: ldh_interp::DebugCheck::Overflow { .. },
            ..
        }) => {}
        Err(RunError::Unsupported(u)) if u.what == "a read of this name" => {}
        other => panic!("depth {depth}: {:?}", other.map(|_| ())),
    }
}

#[test]
fn the_deepest_left_sum_overflowing_first_stops() {
    deepest_overflows(&|k| deep_program(&format!("a + 127{}", " + z".repeat(k))));
}

#[test]
fn the_deepest_right_sum_overflowing_innermost_stops() {
    deepest_overflows(&|k| deep_program(&format!("{}a + 127{}", "z + (".repeat(k), ")".repeat(k))));
}

#[test]
fn the_deepest_calls_overflowing_innermost_stop() {
    deepest_overflows(&|k| deep_program(&format!("{}a + 127{}", "g(".repeat(k), ")".repeat(k))));
}

#[test]
fn the_deepest_parens_overflowing_innermost_stop() {
    deepest_overflows(&|k| deep_program(&format!("{}a + 127{}", "(".repeat(k), ")".repeat(k))));
}

#[test]
fn the_deepest_builtins_overflowing_innermost_stop() {
    deepest_overflows(&|k| {
        deep_program(&format!("{}a + 127{}", "min(".repeat(k), ", a)".repeat(k)))
    });
}

#[test]
fn the_deepest_negations_of_a_signed_minimum_stop() {
    // An odd count of `-` around `-n`, so the innermost `-n` overflows.
    deepest_overflows(&|k| deep_program(&format!("{}(-n)", "-".repeat(2 * k))));
}

#[test]
fn the_deepest_casts_overflowing_innermost_stop() {
    deepest_overflows(&|k| {
        deep_program(&format!("{}a + 127{}", "(".repeat(k), " as i8)".repeat(k)))
    });
}

// ---- helpers for the tables below ------------------------------------------------

fn of(stmts: &str, name: &str) -> Out {
    outcome("", &format!("  {}", stmts.replace(";;", "\n  ")), name)
}

fn of_top(top: &str, stmts: &str, name: &str) -> Out {
    outcome(top, &format!("  {}", stmts.replace(";;", "\n  ")), name)
}

fn overflowed(out: &Out) -> bool {
    matches!(out, Out::Stopped(s) if s.starts_with("Debug { tick: 0, check: Overflow"))
}

// ---- F1: a compound assignment's literal is converted to the place silently ----

/// `x op= e` is exactly `x = x op e` (04 ▸ 6, compound assignment; rulings
/// ▸ Fifty-second round 4 (7)), and `x = x op e` with a literal `x`'s type
/// cannot hold is D-LITERAL-RANGE. ldh-check accepted the compound form, and
/// ldh-interp's `compound` (stmts.rs: `to_scalar(lit, x.ty(), at)`) wrapped
/// the literal into the place's type with no check: `a8 += 300` added 44,
/// `s8 += 128` subtracted 128, `a8 %= 256` stopped as a division by zero,
/// and `a32 += 4294967296` added 0. Each must draw what its plain form
/// draws; a stop is compared without its `at`, since the compound form
/// stops at its statement and the plain one at its `x op e`. (`f + 200.0`
/// checks clean, a checker gap: both forms stop on the literal.)
#[test]
fn a_compound_literal_its_place_cannot_hold_is_what_the_plain_form_is() {
    for (compound, plain, name) in [
        ("a8 = 1;;a8 += 300", "a8 = 1;;a8 = a8 + 300", "a8"),
        ("a8 = 1;;a8 += -1", "a8 = 1;;a8 = a8 + -1", "a8"),
        ("s8 = 9;;s8 += 128", "s8 = 9;;s8 = s8 + 128", "s8"),
        ("s8 = 1;;s8 *= 200", "s8 = 1;;s8 = s8 * 200", "s8"),
        ("a8 = 9;;a8 /= 300", "a8 = 9;;a8 = a8 / 300", "a8"),
        ("a8 = 9;;a8 %= 256", "a8 = 9;;a8 = a8 % 256", "a8"),
        ("a8 = 9;;a8 &= 256", "a8 = 9;;a8 = a8 & 256", "a8"),
        ("a8 = 1;;a8 +|= 300", "a8 = 1;;a8 = a8 +| 300", "a8"),
        ("a8 = 1;;a8 -%= 300", "a8 = 1;;a8 = a8 -% 300", "a8"),
        ("a16 = 9;;a16 += 70000", "a16 = 9;;a16 = a16 + 70000", "a16"),
        ("s16 = 9;;s16 -= 40000", "s16 = 9;;s16 = s16 - 40000", "s16"),
        (
            "a32 = 9;;a32 += 4294967296",
            "a32 = 9;;a32 = a32 + 4294967296",
            "a32",
        ),
        ("f = 1.0;;f += 200.0", "f = 1.0;;f = f + 200.0", "f"),
    ] {
        let (c, p) = (sans_at(of(compound, name)), sans_at(of(plain, name)));
        assert_eq!(c, p, "{compound} against {plain}");
    }
}

/// `out` with a stop's `at: "…"` removed.
fn sans_at(out: Out) -> Out {
    match out {
        Out::Stopped(s) => Out::Stopped(match s.find(", at: ") {
            Some(i) => s[..i].to_string(),
            None => s,
        }),
        o => o,
    }
}

/// The same through an untyped top-level `let`, which is its literal at
/// each use (rulings ▸ Fifty-second round 4 (8)): `a8 += N` is refused as
/// `a8 + 300` is. Into a literal-only local, a compound assignment of
/// literals is judged as its plain form: `var k = 0; k += 300` is
/// D-LITERAL-RANGE, as `k = k + 300` is, since `k` is a `u8` (rulings ▸
/// Eighty-first round 2; by 03 ▸ Inference Revision 89 both made `k` a `u16`
/// and ran).
#[test]
fn a_compound_literal_through_a_let_is_refused_and_into_a_literal_local_is_its_plain_form() {
    let out = of_top("let N = 300", "a8 += N", "a8");
    assert!(
        matches!(&out, Out::Refused(codes) if codes.iter().any(|c| c == "D-LITERAL-RANGE")),
        "{out:?}"
    );
    for (top, compound, plain) in [
        (
            "let N = 300",
            "var k = 0;;k += N;;a16 = k",
            "var k = 0;;k = k + N;;a16 = k",
        ),
        (
            "",
            "var k = 0;;k += 300;;a16 = k",
            "var k = 0;;k = k + 300;;a16 = k",
        ),
        (
            "",
            "var k = 1;;k *= 300;;a16 = k",
            "var k = 1;;k = k * 300;;a16 = k",
        ),
        (
            "",
            "var k = 0;;k +|= 300;;a16 = k",
            "var k = 0;;k = k +| 300;;a16 = k",
        ),
        (
            "",
            "var k = 0;;k -= 300;;a16 = k",
            "var k = 0;;k = k - 300;;a16 = k",
        ),
    ] {
        let (c, p) = (
            sans_at(of_top(top, compound, "a16")),
            sans_at(of_top(top, plain, "a16")),
        );
        assert_eq!(c, p, "{top} {compound} against {plain}");
    }
    assert_eq!(
        of("var k = 0;;k += 300;;a16 = k", "a16"),
        Out::Refused(vec!["D-LITERAL-RANGE".to_owned()])
    );
}

// ---- F2: unary `-` and `abs` on a literal-only local at its signed minimum -------

/// A literal-only local is its literals' type (03 ▸ Inference): `var k =
/// -128` is an `i8`, so `-k` has no `i8` result and stops (question 400, as
/// built), as `k / -1`, `k * -1` and `0 - k` already do through
/// eval.rs ▸ literal_arith. forms.rs ▸ unary_apply negates the kept literal
/// exactly (`checked_neg`), so `-k` is 128, a value the checker's `i8`
/// cannot hold: `k = -k` leaves 128 in an `i8` local, `(-k) as i16` is 128,
/// and `s8 = -k` stores -128 by the store's wrap.
#[test]
fn negating_a_literal_only_local_at_its_minimum_overflows() {
    for stmts in [
        "var k = -128;;k = -k;;s16 = k as i16",
        "var k = -128;;s16 = (-k) as i16",
        "var k = -128;;s8 = -k",
    ] {
        let out = of(stmts, if stmts.contains("s16") { "s16" } else { "s8" });
        assert!(overflowed(&out), "{stmts}: {out:?}");
    }
}

/// `abs` of a signed minimum is the AbsOverflow debug check (04 ▸ 6, `abs`);
/// builtins.rs takes `abs` of the kept literal exactly. Pre-existing (not
/// this commit's), the same root as F2.
#[test]
fn abs_of_a_literal_only_local_at_its_minimum_stops() {
    for (stmts, name) in [
        ("var k = -128;;s8 = abs(k)", "s8"),
        ("var k = -128;;s16 = abs(k) as i16", "s16"),
    ] {
        let out = of(stmts, name);
        assert!(
            matches!(&out, Out::Stopped(s) if s.contains("AbsOverflow")),
            "{stmts}: {out:?}"
        );
    }
}

// ---- F3: a wrapping operator on a vector and a scalar ------------------------------

/// `vel * 2` runs (arith.rs ▸ arith's vector-by-scalar arms); before this
/// commit `*%` was its plain operator and ran the same way. arith.rs ▸ wrap
/// now takes two vectors or two scalars only, so the accepted `vel *% 2` and
/// `2 *% vel` stop with Unsupported("operands that are not numbers").
#[test]
fn a_wrapping_product_of_a_vector_and_a_scalar_runs() {
    for stmts in [
        "vel = (1, 1);;vel = vel *% 2;;ok = vel.x == 2.0",
        "vel = (1, 1);;vel = 2 *% vel;;ok = vel.x == 2.0",
    ] {
        assert_eq!(of(stmts, "ok"), Out::Ran(1), "{stmts}");
    }
}

/// Pre-existing, the same shape for `+|`: arith.rs ▸ saturate takes no
/// vector, and `v +| v` is accepted.
#[test]
fn a_saturating_sum_of_vectors_runs_or_is_refused() {
    let out = of("v = (1, 1);;v = v +| v;;ok = v.x == 2.0", "ok");
    assert!(!matches!(out, Out::Stopped(_)), "{out:?}");
}

// ---- F4: a fixed-point literal at fx's minimum -----------------------------------

/// `-128.0` is `fx`'s minimum, and the checker accepts it in an `fx`
/// place; forms.rs ▸ unary_apply converts the unsigned literal `128.0` to
/// `fx` first, which cannot hold it, and stops with Unsupported("a
/// fixed-point literal for an integer place"). Pre-existing.
#[test]
fn fxs_minimum_written_as_a_literal_runs() {
    assert_eq!(of("f = -128.0", "f"), Out::Ran(-32768));
    assert_eq!(of("f = -1.5", "f"), Out::Ran(-384));
    assert_eq!(of("p = -128.5", "p"), Out::Ran(-32896));
    assert_eq!(of("p = -1.5", "p"), Out::Ran(-384));
    assert_eq!(of("var k = -128.0;;f = k", "f"), Out::Ran(-32768));
}

// ---- sound: what was checked and holds ----------------------------------------------

/// Every integer type at its bounds: an overflow stops, naming the ROM's
/// wrapped value; a result that fits never stops.
#[test]
fn every_integer_type_at_its_bounds() {
    for (stmts, name) in [
        ("a8 = 255;;a8 = a8 + 1", "a8"),
        ("a8 = 0;;a8 = a8 - 1", "a8"),
        ("a8 = 16;;a8 = a8 * a8", "a8"),
        ("a8 = 3;;a8 = a8 * 86", "a8"),
        ("s8 = 127;;s8 = s8 + 1", "s8"),
        ("s8 = -128;;s8 = s8 - 1", "s8"),
        ("s8 = 64;;s8 = s8 * 2", "s8"),
        ("s8 = -1;;s8 = s8 * -128", "s8"),
        ("s8 = 2;;s8 = s8 * -65", "s8"),
        ("s8 = -128;;s8 = s8 / -1", "s8"),
        ("s8 = -128;;s8 = -s8", "s8"),
        ("s8 = -128;;s8 = 0 - s8", "s8"),
        ("a16 = 65535;;a16 = a16 + 1", "a16"),
        ("a16 = 65535;;a16 += 1", "a16"),
        ("s16 = 32767;;s16 = s16 + 1", "s16"),
        ("s16 = -32768;;s16 = s16 / -1", "s16"),
        ("s16 = -32768;;s16 = -s16", "s16"),
        ("a32 = 4294967295;;a32 = a32 + 1", "a32"),
        ("a32 = 65536;;a32 = a32 * a32", "a32"),
        ("a32 = 0;;a32 = a32 - 1", "a32"),
        ("s32 = 2147483647;;s32 = s32 + 1", "s32"),
        ("s32 = -2147483648;;s32 = s32 - 1", "s32"),
        ("s32 = -2147483648;;s32 = s32 / -1", "s32"),
        ("s32 = -2147483648;;s32 = -s32", "s32"),
        ("s32 = -2147483648;;s32 = s32 * -1", "s32"),
        ("s32 = 46341;;s32 = s32 * s32", "s32"),
        ("a8 = 250;;a8 = 10 + a8", "a8"),
        ("a8 = 5;;a8 = 3 - a8", "a8"),
        ("a8 = 255;;for i in 0..=a8 { b8 = i + 1 }", "b8"),
    ] {
        let out = of(stmts, name);
        assert!(overflowed(&out), "{stmts}: {out:?}");
    }
    for (stmts, name, want) in [
        ("a8 = 255;;a8 = a8 + 0", "a8", 255),
        ("a8 = 15;;b8 = 17;;a8 = a8 * b8", "a8", 255),
        ("a8 = 3;;a8 = a8 * 85", "a8", 255),
        ("s8 = -128;;s8 = s8 + 127", "s8", -1),
        ("s8 = -64;;s8 = s8 * 2", "s8", -128),
        ("s8 = 1;;s8 = s8 * -128", "s8", -128),
        ("s8 = 2;;s8 = s8 * -64", "s8", -128),
        ("s8 = -128;;s8 = s8 % -1", "s8", 0),
        ("s8 = -127;;s8 = -s8", "s8", 127),
        ("s8 = -7;;s8 = s8 / 2", "s8", -3),
        ("a32 = 4294967295;;a32 = a32 + 0", "a32", 4294967295),
        ("s32 = -2147483647;;s32 = -s32", "s32", 2147483647),
        ("s32 = 46340;;s32 = s32 * s32", "s32", 2147395600),
        ("a8 = 250;;a8 = 5 + a8", "a8", 255),
        ("a8 = 300 - 100", "a8", 200),
        ("a8 = 255 + 1 - 1", "a8", 255),
        ("a8 = 200 * 2 / 4", "a8", 100),
        ("a8 = 200;;a16 = (a8 as u16) * 300", "a16", 60000),
        ("s8 = -1;;a8 = 200;;if s8 < a8 { ok = true }", "ok", 1),
    ] {
        assert_eq!(of(stmts, name), Out::Ran(want), "{stmts}");
    }
}

/// The overflow names the operands in their one type and the value the ROM
/// keeps.
#[test]
fn the_overflow_names_the_roms_wrapped_value() {
    for (stmts, name, want) in [
        ("s8 = 127;;s8 = s8 + 1", "s8", "a: 127, b: 1, wrapped: -128"),
        (
            "s32 = 46341;;s32 = s32 * s32",
            "s32",
            "wrapped: -2147479015",
        ),
        ("a32 = 0;;a32 = a32 - 1", "a32", "wrapped: 4294967295"),
    ] {
        let out = of(stmts, name);
        assert!(
            matches!(&out, Out::Stopped(s) if s.contains(want)),
            "{stmts}: {out:?}"
        );
    }
}

/// Literal-only locals, locals of a written type, and untyped top-level
/// `let`s: a step computes in the
/// local's type (03 ▸ Inference), a `let` adapts at each use.
#[test]
fn literal_only_locals_and_untyped_lets() {
    for (top, stmts, name) in [
        ("", "var k = 0;;k = k - 1;;a8 = k", "a8"),
        ("", "var k = 0;;k -= 1;;a8 = k", "a8"),
        ("", "var k = 200;;k = k + k;;a16 = k", "a16"),
        ("", "var k = 200;;k += 56;;a8 = k", "a8"),
        ("", "var k = 0;;if k - 1 < 0 { a8 = 1 }", "a8"),
        (
            "",
            "var k: u16 = 0;;k = k + 300;;k = k * 300;;a16 = k",
            "a16",
        ),
        ("", "var k = -128;;k = k / -1;;s8 = k", "s8"),
        ("", "var k = -128;;k = 0 - k;;s8 = k", "s8"),
        ("let N = 1", "s8 = -128;;s8 = s8 - N", "s8"),
    ] {
        let out = of_top(top, stmts, name);
        assert!(overflowed(&out), "{stmts}: {out:?}");
    }
    for (top, stmts, name, want) in [
        ("", "var k: u16 = 0;;k = k + 300;;a16 = k", "a16", 300),
        (
            "",
            "var k: u16 = 0;;k = k + 300;;k += 300;;a16 = k",
            "a16",
            600,
        ),
        ("", "var k = 200;;k += 55;;a8 = k", "a8", 255),
        ("", "var k: i16 = -1;;k = k * 129;;s16 = k", "s16", -129),
        ("", "var k = 0;;k = 1 - k;;a8 = k", "a8", 1),
        ("", "var k = 0;;k -%= 1;;a8 = k", "a8", 255),
        ("", "var k: u16 = 0;;k = k +% 300;;a16 = k", "a16", 300),
        ("", "var k = 1.5;;k = k * 2;;f = k", "f", 768),
        ("", "var k = 1.5;;k += 1;;f = k", "f", 640),
        ("let N = 200", "a16 = N + N", "a16", 400),
        ("let N = 200", "a8 = N + 55", "a8", 255),
        ("let N = 200", "a16 = N * N", "a16", 40000),
        ("let N = 0", "if N - 1 < 0 { a8 = 1 }", "a8", 1),
        ("let N = 300", "a8 = N - 100", "a8", 200),
        ("let N = 0", "s8 = -128;;s8 = s8 - N", "s8", -128),
    ] {
        assert_eq!(of_top(top, stmts, name), Out::Ran(want), "{stmts}");
    }
}

/// The wrapping and saturating forms, min/max/clamp, ranges, vectors and
/// fixed point. Fixed point's plain `+`, `-`, `*` and `/` stop on overflow
/// since question 399 was ruled (a) (rulings ▸ Seventy-third round 11):
/// those rows moved to the loop at the end; unary `-` is not among the
/// ruling's operators and still wraps.
#[test]
fn wrapping_saturating_extremes_ranges_vectors_and_fixed_point() {
    for (stmts, name, want) in [
        ("s8 = -128;;s8 = s8 -% 1", "s8", 127),
        ("s8 = -128;;t8 = -1;;s8 = s8 *% t8", "s8", -128),
        ("a32 = 4294967295;;a32 = a32 +% 1", "a32", 0),
        ("s32 = -2147483648;;s32 = s32 *% -1", "s32", -2147483648),
        ("a8 = 200;;a16 = a8 +% a8", "a16", 144),
        ("a8 = 255;;a8 = 1 +% a8", "a8", 0),
        ("s8 = 100;;s8 = s8 *% 3", "s8", 44),
        ("s8 = -128;;s8 -%= 1", "s8", 127),
        ("a8 = 250;;a8 = a8 +| 10", "a8", 255),
        ("s8 = -128;;s8 = s8 -| 1", "s8", -128),
        ("a8 = 5;;a8 = 3 -| a8", "a8", 0),
        ("s8 = 127;;s8 = s8 +| s8", "s8", 127),
        ("a32 = 4294967295;;a32 = a32 +| 1", "a32", 4294967295),
        ("s8 = min(s8, -1)", "s8", -1),
        ("s8 = -128;;s8 = max(s8, -128)", "s8", -128),
        ("a32 = max(a32, 4294967295)", "a32", 4294967295),
        ("f = 5.0;;f = clamp(f, -1.0, 1.0)", "f", 256),
        ("a8 = 255;;for i in 250..a8 { b8 = i }", "b8", 254),
        ("a8 = 255;;for i in 0..=a8 { b8 = i }", "b8", 255),
        (
            "s8 = -128;;t8 = 127;;for i in s8..=t8 { s16 = i as i16 }",
            "s16",
            127,
        ),
        ("v = (1, 1);;v = v +% v;;ok = v.x == 2.0", "ok", 1),
        ("f = 127.0;;f = f +% 1.0", "f", -32768),
        ("f = -127.0;;f = -f", "f", 32512),
        ("p = 1.0;;f = 2.0;;p = p + f", "p", 768),
        ("p = 1.0;;f = 1.0;;p += f", "p", 512),
    ] {
        assert_eq!(of(stmts, name), Out::Ran(want), "{stmts}");
    }
    for (stmts, name) in [
        ("v = (32767, 0);;v = v + (1, 0);;ok = v.x < 0.0", "ok"),
        ("v = (20000, 0);;v = v * 2;;ok = v.x < 0.0", "ok"),
        ("f = 127.0;;f = f + 1.0", "f"),
        ("f = 100.0;;f = f * 2.0", "f"),
        ("p = 32767.0;;p = p * 2.0", "p"),
        // This wrapped to -128.0 (ok = 1) until the Seventy-eighth round 3
        // checked fixed point's unary minus as its `+ - * /` are.
        ("vel = (-128, 0);;vel = -vel;;ok = vel.x < 0.0", "ok"),
    ] {
        match of(stmts, name) {
            Out::Stopped(why) => assert!(why.contains("Overflow"), "{stmts}: {why}"),
            other => panic!("{stmts}: {other:?}"),
        }
    }
}
