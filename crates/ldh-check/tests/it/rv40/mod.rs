//! Review rv40's probes of commit f0eb0a0 (review rv36's fixes: an `if`
//! operand judged value by value, fixed-point literal ranges, `v2` into
//! `vel2`, `Dir` sums, frames of one sprite, literal arguments, methods on
//! older than the commit) asserts what the rulings call for and fails
//! today; the rest pin what was checked and found sound.

use ldh_diag::{Code, Diagnostic};

fn checked(src: &str) -> Vec<Diagnostic> {
    let p = ldh_syntax::check("t.ldh", src);
    assert!(p.errors().is_empty(), "{src}\n{:?}", p.errors());
    ldh_check::check(&[p]).diagnostics
}

const DECLS: &str = "var f: fx = 1.5
var p: px = 2.0
var n: u8 = 0
var k: u16 = 0
var w: i16 = 0
var c: bool = false
var pos: v2 = (0, 0)
var vel: vel2 = (0, 0)
var d: Dir = .up
";

fn in_proc(body: &str) -> String {
    format!("{DECLS}proc go() {{\n{body}\n}}\n")
}

fn assert_clean(body: &str) {
    let src = in_proc(body);
    let ds = checked(&src);
    assert!(ds.is_empty(), "{src}\n{ds:#?}");
}

/// The codes `body` draws, with the text each one spans.
fn spans(body: &str) -> Vec<(Code, String)> {
    let src = in_proc(body);
    checked(&src)
        .iter()
        .map(|d| {
            let s = &d.primary;
            (d.code, src.get(s.start..s.end).unwrap_or("").to_owned())
        })
        .collect()
}

/// `body` draws exactly one D-LITERAL-RANGE, spanning `lit`.
fn assert_literal_range_at(body: &str, lit: &str) {
    let got = spans(body);
    assert_eq!(got, [(Code::LiteralRange, lit.to_owned())], "{body}");
}

fn assert_refused(body: &str, code: Code) {
    let src = in_proc(body);
    let ds = checked(&src);
    assert!(ds.iter().any(|d| d.code == code), "{src}\n{ds:#?}");
}

// ---- F1: px's least value, -32768.0, refused as an operand ----

/// `literal_scan::literal` reads `-32768.0` as the negation of `32768.0`,
/// which px does not hold (write.rs ▸ fixed_value: Huge, i64::MAX), so the
/// negated value is out of range too; as a place's value it is read whole
/// and checks clean.
#[test]
fn f1_px_least_value_beside_px_checks_clean() {
    assert_clean("  p = p + -32768.0");
    assert_clean("  p = p * -32768.0");
    assert_clean("  if p < -32768.0 { n = 1 }");
    assert_clean("  p = max(p, -32768.0)");
    assert_clean("  p += -32768.0");
}

#[test]
fn f1_px_least_value_as_a_place_value_is_clean_today() {
    assert_clean("  p = -32768.0");
}

// ---- F2: an `if` of fixed-point literals beside fx is never range-checked ----

#[test]
fn f2_an_if_of_fixed_literals_beside_fx_is_range_checked() {
    assert_literal_range_at("  f = f + (if c { 1.5 } else { 200.0 })", "200.0");
    assert_literal_range_at("  f += if c { 1.5 } else { 200.0 }", "200.0");
    assert_literal_range_at("  if f < (if c { 1.5 } else { 200.0 }) { n = 1 }", "200.0");
    assert_literal_range_at("  f = clamp(f, 0.0, if c { 1.5 } else { 200.0 })", "200.0");
}

#[test]
fn f2_the_integer_twin_is_caught() {
    assert_literal_range_at("  n = n + (if c { 1 } else { 300 })", "300");
    assert_literal_range_at("  f = f + (if c { 1 } else { 200.0 })", "200.0");
}

// ---- F3: the literal on the other side of an `if` operand ----

/// operand_ifs.rs ▸ operand_arms judges the literal against each value but
/// reports at the value (`n does not fit u8`), and never checks a
/// fixed-point literal or a comparison's literal there.
#[test]
fn f3_an_integer_literal_beside_an_if_is_reported_at_the_literal() {
    assert_literal_range_at("  w = (if c { n } else { w }) + 300", "300");
    assert_literal_range_at("  w = 300 + (if c { n } else { w })", "300");
}

#[test]
fn f3_a_fixed_literal_beside_an_if_is_range_checked() {
    assert_literal_range_at("  p = (if c { f } else { p }) + 200.0", "200.0");
}

#[test]
fn f3_a_compared_literal_beside_an_if_is_range_checked() {
    assert_literal_range_at("  if (if c { n } else { w }) < 300 { n = 1 }", "300");
    assert_literal_range_at("  if (if c { f } else { p }) < 200.0 { n = 1 }", "200.0");
}

// ---- F4: remedies for an `if` operand that, applied, do not check clean ----

fn remedy(body: &str) -> String {
    let src = in_proc(body);
    let ds = checked(&src);
    assert_eq!(ds.len(), 1, "{src}\n{ds:#?}");
    ds[0].remedy.clone().unwrap_or_default()
}

/// The remedy casts the other operand to the first refused value's type;
/// the `if`'s other value still mixes with it.
#[test]
fn f4_the_if_operand_remedy_applied_checks_clean() {
    let cases = [
        // remedy today: write (n as i16) + (if c { w } else { k })
        ("  w = n + (if c { w } else { k })", "  w = "),
        // remedy today: write (w as fx) + (if c { w } else { 1.5 })
        ("  f = w + (if c { w } else { 1.5 })", "  f = "),
        // remedy today: write clamp((n as i16), 0, if c { w } else { k })
        ("  w = clamp(n, 0, if c { w } else { k })", "  w = "),
    ];
    for (body, lhs) in cases {
        let r = remedy(body);
        let fixed = r.strip_prefix("write ").unwrap_or(&r);
        let fixed = fixed.split(" (interpreter-checked)").next().unwrap();
        let fixed = fixed.split(", or ").next().unwrap();
        let applied = format!("{lhs}{fixed}");
        let src = in_proc(&applied);
        let ds: Vec<_> = checked(&src)
            .into_iter()
            .filter(|d| d.code == Code::MixedTypes)
            .collect();
        assert!(
            ds.is_empty(),
            "{body}\nremedy {r}\napplied:\n{src}\n{ds:#?}"
        );
    }
}

/// `w += (if c { n } else { k }) as i16` converts a `u16` that an `i16`
/// may not hold, so the cast is interpreter-checked, as every other
/// narrowing remedy says.
#[test]
fn f4_a_compound_if_remedy_names_the_narrowing_value() {
    let r = remedy("  w += if c { n } else { k }");
    assert!(r.contains("interpreter-checked"), "{r}");
}

// ---- F5: two `if` operands, neither with one type ----

#[test]
fn f5_two_if_operands_are_judged() {
    assert_refused(
        "  w = (if c { w } else { k }) + (if c { n } else { w })",
        Code::MixedTypes,
    );
}

// ---- P1 (older): an `if` of integer literals reported whole ----

#[test]
fn p1_an_if_of_literals_in_a_compound_or_comparison_is_reported_at_the_literal() {
    assert_literal_range_at("  n += (if c { 1 } else { 300 })", "300");
    assert_literal_range_at("  if n == (if c { 1 } else { 300 }) { n = 1 }", "300");
}

// ---- P2 (older): an integer literal no i64 holds is untyped and unchecked ----

#[test]
fn p2_a_huge_integer_literal_beside_a_u8_is_refused() {
    assert_refused("  n = 99999999999999999999999999999999", Code::LiteralRange);
    assert_refused(
        "  n = n + 99999999999999999999999999999999",
        Code::LiteralRange,
    );
    assert_refused(
        "  if n < 99999999999999999999999999999999 { n = 1 }",
        Code::LiteralRange,
    );
}

// ---- P3 (older): a px literal-only local's step literal unchecked ----

#[test]
fn p3_a_px_local_step_literal_px_cannot_hold_is_refused() {
    assert_refused("  var q = 200.0\n  q = q + 40000.0", Code::LiteralRange);
    assert_refused("  var q = 200.0\n  q += 40000.0", Code::LiteralRange);
}

// ---- S1 (ruled): Dir under the saturating operators ----

/// `pos +| d` was neither typed nor refused (`n = pos +| d` checked
/// clean), where `pos +% d` is a v2 and `d +| 1` is refused. Ruled
/// 2026-11-12 (rulings ▸ Fifty-third round 5): it is a v2, so a `u8`
/// place refuses it.
#[test]
fn s1_a_saturating_dir_sum_is_typed_or_refused() {
    assert_refused("  n = pos +| d", Code::TypeMismatch);
}

/// Ruled (rulings ▸ Fifty-third round 5): a `Dir` under `+% -% +| -|` is
/// a unit `v2` as under `+` and `-`, so `pos +| d` is a `v2` clamped per
/// component, and `d +| 1` is refused as `d + 1` is.
#[test]
fn s1_a_dir_under_the_saturating_operators_is_a_unit_v2() {
    assert_clean("  pos = pos +| d\n  pos = pos -| d\n  pos = d +| pos\n  pos = pos +% d");
    assert_refused("  pos = d +| 1", Code::TypeMismatch);
    assert_refused("  pos = 1 -| d", Code::TypeMismatch);
    // Typed, so a place of another type refuses it.
    assert_refused("  vel = pos +| d", Code::TypeMismatch);
    assert_refused("  n = d -| pos", Code::TypeMismatch);
}

// ---- Sound: pinned ----

#[test]
fn sound_no_false_refusals() {
    for body in [
        "  p = p + f",
        "  p = max(f, p)",
        "  p = p + (if c { f } else { 1.5 })",
        "  p = (if c { f } else { p }) + p",
        "  pos = pos +| pos\n  pos = pos -% pos\n  pos = pos *% 2\n  vel = vel +% vel",
        "  pos = pos * 2\n  vel = vel * 1.5\n  pos *= f",
        "  pos = d * 2\n  pos = pos + d * 16\n  pos = pos + d\n  pos = d - d\n  pos += d",
        "  pos = vel\n  pos = pos + vel",
        "  vel = (pos.x as fx, pos.y as fx)",
        "  if w == w { n = 1 }\n  if f == p { n = 1 }",
        "  w = w + (if c { 1 } else { -5 })",
        "  w = clamp(w, if c { 1 } else { -500 }, 10)",
        "  n = min(n, if c { 255 } else { 0 })",
        "  f = f + 127.99609375\n  f = f + -128.0\n  p = p + 32767.99609375",
        "  if f < -128.0 { n = 1 }",
        "  f = f + 127.998",
        "  k += (n as u16) * 2\n  vel *= p as fx",
        "  var q = 1.5\n  q += 0.5\n  f = q",
        "  var q = 0\n  q += 300\n  k = q",
    ] {
        assert_clean(body);
    }
}

#[test]
fn sound_literal_ranges_caught_at_the_literal() {
    for (body, lit) in [
        (
            "  n = n + (if c { 1 } else { if c { 2 } else { 300 } })",
            "300",
        ),
        ("  n = n + (if c { 1 } else { -1 })", "-1"),
        ("  n = n + (if c { 0x10 } else { 0x1FF })", "0x1FF"),
        ("  n = min(n, if c { 1 } else { 300 })", "300"),
        ("  f = f + 128.0", "128.0"),
        ("  f = f + -128.00390625", "-128.00390625"),
        ("  p = p + 32768.0", "32768.0"),
        (
            "  f = f + 99999999999999999999999999999999.5",
            "99999999999999999999999999999999.5",
        ),
        ("  if f < 128.0 { n = 1 }", "128.0"),
        ("  f = 200.0 + f", "200.0"),
        ("  vel = vel * 200.0", "200.0"),
        ("  f = min(f, 200.0)", "200.0"),
        ("  var q = 1.5\n  q += 200", "200"),
        ("  var q = 1.5\n  q += 40000.0", "40000.0"),
    ] {
        assert_literal_range_at(body, lit);
    }
}

#[test]
fn sound_literal_arguments() {
    let src = "var n: u8 = 0\nproc take(a: u8, b: fx, e: i8, q: px) { n = a }\n\
               proc go() {\n  take(255, 127.99609375, -128, -32768.0)\n  \
               take(0x10, -128.0, 127, 32767.99609375)\n}\n";
    assert_eq!(checked(src), Vec::new());
    let src = "var n: u8 = 0\nvar c: bool = false\nproc take(a: u8) { n = a }\n\
               proc go() {\n  take(a: 300)\n  take(if c { 1 } else { 300 })\n}\n";
    let codes: Vec<_> = checked(src).iter().map(|d| d.code).collect();
    assert_eq!(codes, [Code::LiteralRange, Code::LiteralRange]);
}

#[test]
fn sound_v2_into_vel2_and_dir_refusals() {
    assert_refused("  vel = pos", Code::TypeMismatch);
    assert_refused("  vel = vel + d", Code::TypeMismatch);
    assert_refused("  pos = d + 1", Code::TypeMismatch);
    assert_refused("  pos = 1 - d", Code::TypeMismatch);
    assert_refused("  pos = d + n", Code::TypeMismatch);
    assert_refused("  n = pos + d", Code::TypeMismatch);
}

#[test]
fn sound_frames_of_one_sprite_compare_and_of_two_do_not() {
    let src = "sprite dot 8x8 (lit, dim) {\n  blink: [lit, dim] every 8\n}\n\
               actor Other 8x8 sprite dot {\n  yield\n}\n\
               actor Dot 8x8 sprite dot {\n  on press a {\n    if frame != dim { frame = dim }\n    \
               let x: bool = anim == blink\n    if Other.alive {\n      let y: bool = frame == Other.frame\n    }\n  }\n}\n";
    assert_eq!(checked(src), Vec::new());
    let src = "sprite dot 8x8 (lit, dim)\nsprite cat 8x8 (sit, run)\n\
               actor Dot 8x8 sprite dot {\n  on press a {\n    let x: bool = frame == cat.sit\n  }\n}\n";
    let codes: Vec<_> = checked(src).iter().map(|d| d.code).collect();
    assert_eq!(codes, [Code::TypeMismatch]);
}

#[test]
fn sound_methods_on_numbers() {
    let src = "var n: u8 = 0\nproc go(a: u8) {\n  n = a.foo()\n  for i in 0..4 {\n    n = i.bar()\n  }\n  \
               var q = 0\n  n = q.baz()\n}\n";
    let codes: Vec<_> = checked(src).iter().map(|d| d.code).collect();
    assert_eq!(codes, [Code::UnknownName; 3], "{src}");
    assert_clean("  let l = pos.len()");
}
