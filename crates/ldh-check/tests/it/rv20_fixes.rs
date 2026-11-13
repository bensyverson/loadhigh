//! Neighbors of review rv20's probes (rv20_probes.rs): the cases each fix
//! must also get right, and correct programs that must stay clean.

use ldh_diag::{Code, Diagnostic};

use super::shadow::until_cut_over;

fn checked(src: &str) -> Vec<Diagnostic> {
    let p = ldh_syntax::check("t.ldh", src);
    assert!(p.errors().is_empty(), "{src}\n{:?}", p.errors());
    ldh_check::check(&[p]).diagnostics
}

fn show(ds: &[Diagnostic]) -> Vec<String> {
    ds.iter()
        .map(|d| format!("{}: {} :{}", d.code.name(), d.message, d.primary.line))
        .collect()
}

/// Each diagnostic as `CODE: message :line`.
fn all(src: &str) -> Vec<String> {
    show(&checked(src))
}

/// No diagnostic but W-WIDENED-LOCAL, the warning a promotion these tests
/// pin draws since leaf `RZoSi3` (rulings ▸ Forty-ninth round 1;
/// round49_widening.rs tests it).
fn clean(src: &str) {
    let got: Vec<String> = all(src)
        .into_iter()
        .filter(|d| !d.starts_with("W-WIDENED-LOCAL"))
        .collect();
    assert_eq!(got, Vec::<String>::new(), "{src}");
}

const DECLS: &str = "var n: u8 = 0
var w: u16 = 0
var s: i8 = 0
var h: i16 = 0
var f: fx = 0
";

/// `body` inside `proc q() { … }`, after DECLS; the body's first line is 7.
fn in_proc(body: &str) -> String {
    format!("{DECLS}proc q() {{\n{body}}}\n")
}

/// What a `let b: bool = x` says `x` is, one per such line.
fn found(src: &str) -> Vec<String> {
    all(src)
        .into_iter()
        .filter_map(|d| {
            let rest = d.strip_prefix("D-TYPE-MISMATCH: expected bool in local ")?;
            Some(rest.split_once(", found ")?.1.to_owned())
        })
        .collect()
}

// ---- F1: a typed assignment joins the literals' range ---------------------------

#[test]
fn a_zero_local_given_an_i8_is_an_i8() {
    let src = in_proc("  var d = 0\n  d = s\n  let b: bool = d\n");
    assert_eq!(found(&src), ["i8 (d) :9"]);
}

#[test]
fn pin_a_zero_local_given_a_u16_is_a_u16() {
    let src = in_proc("  var d = 0\n  d = w\n  let b: bool = d\n");
    assert_eq!(found(&src), ["u16 (d) :9"]);
}

/// `200` does not fit an `i8`, so `200` and an `i8` need an `i16`.
#[test]
fn pin_a_local_of_200_given_an_i8_is_an_i16() {
    let src = in_proc("  var d = 200\n  d = s\n  let b: bool = d\n");
    assert_eq!(found(&src), ["i16 (d) :9"]);
}

/// A later literal write counts as the local's literal from the start.
#[test]
fn pin_a_later_literal_beyond_i8_joins_the_i8_too() {
    let src = in_proc("  var d = 0\n  d = s\n  let b: bool = d\n  d = 200\n");
    assert_eq!(found(&src), ["i16 (d) :9"]);
}

/// A second typed assignment joins every value given before it: `0`, the
/// `i8` and then the `u8` need an `i16`. A literal-only local has one type
/// at every use (part 12 ▸ Inference that stays), so a use before `d = n`
/// widens it is D-ANNOTATION-NEEDED at the declaration, and the elaborator
/// reads `d` as that one fault after it (rulings ▸ Fifty-eighth round: one
/// fault, one error); today's checker types each use as it goes until the
/// cut-over.
#[test]
fn a_second_typed_assignment_joins_the_first() {
    let src = in_proc("  var d = 0\n  d = s\n  let b: bool = d\n  d = n\n  let c: bool = d\n");
    let want = until_cut_over(vec!["i8 (d) :9", "i16 (d) :11"], vec![]);
    assert_eq!(found(&src), want);
    assert!(
        all(&src)
            .iter()
            .any(|d| d.starts_with("D-ANNOTATION-NEEDED: the type of d")),
        "{:?}",
        all(&src)
    );
}

/// The same type twice changes nothing.
#[test]
fn the_same_typed_value_twice_keeps_the_type() {
    let src = in_proc("  var d = 0\n  d = s\n  d = s\n  let b: bool = d\n");
    assert_eq!(found(&src), ["i8 (d) :10"]);
}

/// A clean program: an `i8` kept in a zero local goes back to an `i8`
/// and, cast to `fx`, multiplies with `fx` (the hard line, rulings ▸
/// Fifty-second round 1: an integer beside fixed point needs the written
/// cast).
#[test]
fn an_i8_kept_in_a_zero_local_checks_clean() {
    clean(&in_proc(
        "  var d = 0\n  d = s\n  s = d\n  f = (d as fx) * 0.5\n  var e = -1\n  e = s\n  s = e\n",
    ));
}

// ---- F2: a no-result call inside an expression is D-NO-RESULT alone -------------
//
// Rulings ▸ Forty-seventh round 1 (question 231): one diagnostic per cause
// (08 ▸ Style guide 3), so a proc with no result standing where a value is
// wanted is not D-PROC-IN-EXPRESSION too.

const CALLEES: &str =
    "proc p() {\n  n = 1\n}\nproc take(x: u8) {\n  n = x\n}\nproc r() -> u8 {\n  return 1\n}\n";

/// `body` inside `proc q()`, after DECLS and CALLEES; its first line is 16.
fn calling(body: &str) -> String {
    format!("{DECLS}{CALLEES}proc q() {{\n{body}}}\n")
}

#[test]
fn a_no_result_proc_as_an_argument_is_no_result_alone() {
    assert_eq!(
        all(&calling("  take(p())\n")),
        ["D-NO-RESULT: p() has no result, so it is no value :16"]
    );
}

#[test]
fn a_no_result_proc_as_an_operand_or_condition_is_no_result_alone() {
    let got = all(&calling("  n = 1 + p()\n  if p() == 0 { n = 2 }\n"));
    assert_eq!(
        got,
        [
            "D-NO-RESULT: p() has no result, so it is no value :16",
            "D-NO-RESULT: p() has no result, so it is no value :17",
        ]
    );
}

#[test]
fn a_no_result_proc_in_a_hole_is_no_result_alone() {
    let got = all(&calling("  text \"{p()}\" at (0, 0)\n"));
    assert_eq!(
        got,
        ["D-NO-RESULT: p() has no result, so it is no value :16"]
    );
}

/// A proc with a result inside an expression is unchanged: hoisted (a
/// pin).
#[test]
fn pin_a_proc_with_a_result_in_an_expression_is_still_hoisted() {
    let ds = checked(&calling("  take(r() + 1)\n"));
    assert_eq!(ds.len(), 1, "{:#?}", show(&ds));
    assert_eq!(ds[0].code, Code::ProcInExpression);
    assert!(!ds[0].fixes.is_empty());
}

/// D-FN-IMPURE is another cause (a fn that writes) and still reports, but
/// a fn with no result has no value to bind, so its remedy does not tell
/// the author to `let t = g()` (itself D-NO-RESULT).
#[test]
fn an_impure_no_result_fns_remedy_binds_no_value() {
    let src = format!(
        "{DECLS}fn g() {{\n  n = 1\n}}\nproc q() {{\n  take(g())\n}}\nproc take(x: u8) {{\n  n = x\n}}\n"
    );
    let ds = checked(&src);
    let impure: Vec<_> = ds.iter().filter(|d| d.code == Code::FnImpure).collect();
    assert_eq!(impure.len(), 1, "{:#?}", show(&ds));
    let remedy = impure[0].remedy.as_deref().unwrap_or_default();
    assert!(!remedy.contains("let t = g()"), "{remedy}");
    assert!(remedy.starts_with("make it a proc"), "{remedy}");
}

/// A fn with a result keeps 08's remedy (a pin).
#[test]
fn pin_an_impure_fn_with_a_result_keeps_its_remedy() {
    let src =
        format!("{DECLS}fn g() -> u8 {{\n  n = 1\n  return 1\n}}\nproc q() {{\n  n = g()\n}}\n");
    let ds = checked(&src);
    let impure: Vec<_> = ds.iter().filter(|d| d.code == Code::FnImpure).collect();
    assert_eq!(impure.len(), 1, "{:#?}", show(&ds));
    assert_eq!(
        impure[0].remedy.as_deref(),
        Some(
            "make it a proc, or return the value; a proc call must be a statement or a whole right-hand side: let t = g()"
        )
    );
}

// ---- F5: a tuple operand's remedy names the expected type -----------------------

#[test]
fn a_four_component_tuple_beside_a_vel2_names_vel2() {
    let ds = checked("proc t(v: vel2) {\n  let r = v - (1, 2, 3, 4)\n}\n");
    assert_eq!(ds.len(), 1, "{:#?}", show(&ds));
    assert_eq!(
        show(&ds),
        ["D-TYPE-MISMATCH: expected vel2 in operand of -, found a tuple ((1, 2, 3, 4)) :2"]
    );
    assert_eq!(
        ds[0].remedy.as_deref(),
        Some("write a value of vel2, or change the declaration")
    );
    assert!(ds[0].fixes.is_empty());
}

// ---- F6: a declared name as a palette color ----------------------------------------

const COLOR_REMEDY: &str = "write white, lightgray, darkgray or black, or a hex color such as #f00";

/// The one diagnostic of `src`, with its remedy.
fn one_with_remedy(src: &str) -> (String, String) {
    let ds = checked(src);
    assert_eq!(ds.len(), 1, "{:#?}", show(&ds));
    (
        show(&ds).remove(0),
        ds[0].remedy.clone().unwrap_or_default(),
    )
}

#[test]
fn a_palette_as_a_color_is_a_mismatch() {
    let got = one_with_remedy(
        "palette p (white, lightgray, darkgray, black)\npalette q (white, p, darkgray, black)\n",
    );
    assert_eq!(
        got,
        (
            "D-TYPE-MISMATCH: expected a color in palette q, found palette (p) :2".to_owned(),
            COLOR_REMEDY.to_owned()
        )
    );
}

#[test]
fn a_sprite_a_constant_a_var_and_a_proc_as_colors_are_mismatches() {
    let src = "sprite hero 8x8 (stand)\nlet K: u8 = 1\nvar v: bool = false\nproc pr() {\n  v = true\n}\npalette q (hero, K, v, pr)\n";
    let ds = checked(src);
    assert_eq!(
        show(&ds),
        [
            "D-TYPE-MISMATCH: expected a color in palette q, found sprite (hero) :7",
            "D-TYPE-MISMATCH: expected a color in palette q, found u8 (K) :7",
            "D-TYPE-MISMATCH: expected a color in palette q, found bool (v) :7",
            "D-TYPE-MISMATCH: expected a color in palette q, found proc (pr) :7",
        ]
    );
    assert!(ds.iter().all(|d| d.remedy.as_deref() == Some(COLOR_REMEDY)));
}

/// An undeclared name stays D-UNKNOWN-NAME (a pin).
#[test]
fn pin_an_undeclared_color_is_still_unknown() {
    let got = one_with_remedy("palette q (white, grey, darkgray, black)\n");
    assert!(
        got.0.starts_with("D-UNKNOWN-NAME: grey is not declared"),
        "{got:?}"
    );
    assert_eq!(got.1, COLOR_REMEDY);
}

// ---- a built-in type's name declared again goes quiet (Forty-seventh round 2) ---
//
// Rulings ▸ Forty-seventh round 2 (question 233): once a program's own
// `Dir`, `Choice` or `TileProps` is refused (D-SHADOWS-BUILTIN), that is the
// one diagnostic for the one mistake: values of the name are untyped for
// the rest of the check.

const OWN_DIR: &str = "enum Dir { north, south }
var d: Dir = .north
proc q() {
  d = Dir.south
  d = .north
  if d == .south { d = .north }
  match d {
    .north => { }
  }
}
";

#[test]
fn a_programs_own_dir_is_refused_once_and_its_uses_are_quiet() {
    assert_eq!(
        all(OWN_DIR),
        ["D-SHADOWS-BUILTIN: enum Dir shadows the built-in Dir :1"]
    );
}

#[test]
fn a_programs_own_choice_and_tileprops_are_refused_once() {
    let src = "union Choice { yes, no }\nrecord TileProps { foo: bool }\nvar c: Choice = .yes\nvar t: TileProps\nvar g: bool = false\nproc q(p: TileProps) {\n  g = t.foo\n  g = p.foo\n  c = Choice.no\n}\n";
    let got = all(src);
    assert_eq!(got.len(), 2, "{got:#?}");
    assert!(
        got.iter().all(|d| d.starts_with("D-SHADOWS-BUILTIN")),
        "{got:#?}"
    );
}

/// A built-in's own value keeps the built-in type beside a program's own
/// `Choice`: the menu's result is still checked (a pin).
#[test]
fn pin_a_menus_result_keeps_the_built_in_choice() {
    let src = "union Choice { yes, no }\ntask t() {\n  let c = await menu [\"A\"]\n  if c is .Nope { return }\n}\n";
    let got = all(src);
    assert_eq!(got.len(), 2, "{got:#?}");
    assert!(got[1].contains("Nope"), "{got:#?}");
}

/// Without a program's own `Dir`, the built-in is checked as before: an
/// unknown member, and a `match` that misses arms (a pin).
#[test]
fn pin_the_built_in_dir_is_checked_where_not_declared_again() {
    let src =
        "var d: Dir = .up\nproc q() {\n  d = Dir.north\n  match d {\n    .up => { }\n  }\n}\n";
    let codes: Vec<_> = checked(src).iter().map(|d| d.code).collect();
    assert!(codes.contains(&Code::UnknownName), "{:#?}", all(src));
    assert!(codes.contains(&Code::MatchNotExhaustive), "{:#?}", all(src));
}

// ---- F3: D-MIXED-TYPES's remedy keeps the operands' order ------------------------

/// Each D-MIXED-TYPES remedy of `body`, in order.
fn mixed_remedies(body: &str) -> Vec<String> {
    checked(&in_proc(body))
        .into_iter()
        .filter(|d| d.code == Code::MixedTypes)
        .map(|d| d.remedy.unwrap_or_default())
        .collect()
}

/// `f % n` left this list in leaf `BrXUtN`: `%` on fixed point is
/// D-TYPE-MISMATCH at `f` (number_tables.rs), so the remedy it gave,
/// `f % (n as fx)`, led to a line refused again.
#[test]
fn a_fixed_left_operand_stays_on_the_left_for_each_operator() {
    let got = mixed_remedies("  f = f * n\n  f = f + w\n  let c = f < n\n");
    assert_eq!(
        got,
        [
            "write f * (n as fx) (interpreter-checked), or use px",
            "write f + (w as fx) (interpreter-checked), or use px",
            "write f < (n as fx) (interpreter-checked), or use px",
        ]
    );
}

/// An integer on the left keeps 08's own order (a pin of the catalog's
/// wording, `write …` since the hard line).
#[test]
fn pin_an_integer_left_operand_stays_on_the_left() {
    let got = mixed_remedies("  f = n - f\n  let c = w > f\n");
    assert_eq!(
        got,
        [
            "write (n as fx) - f (interpreter-checked), or use px",
            "write (w as fx) > f (interpreter-checked), or use px",
        ]
    );
}

// ---- F4: a step keeps a literal local's type ----------------------------------

/// `k + 1` on a `u8` is a `u8`, so `k` is a `u8` at every use from its
/// declaration, before the step too.
#[test]
fn a_counter_is_typed_before_its_step() {
    let src = in_proc("  var k = 0\n  let b: bool = k\n  k = k + 1\n  let c: bool = k\n");
    assert_eq!(found(&src), ["u8 (k) :8", "u8 (k) :10"]);
}

#[test]
fn a_counter_of_300_stepped_is_a_u16() {
    let src = in_proc("  var k = 300\n  k = k + 1\n  let b: bool = k\n");
    assert_eq!(found(&src), ["u16 (k) :9"]);
}

/// Parentheses and a second operator are a step too.
#[test]
fn a_wrapping_step_keeps_the_type() {
    let src = in_proc("  var k = 0\n  k = (k + 1) % 4\n  let b: bool = k\n");
    assert_eq!(found(&src), ["u8 (k) :9"]);
}

#[test]
fn a_fixed_point_step_keeps_fx() {
    let src = in_proc("  var x = 0.5\n  x = x + 0.25\n  let b: bool = x\n");
    assert_eq!(found(&src), ["fx (x) :9"]);
}

/// Question 230 (Forty-seventh round 4), under the hard line (rulings ▸
/// Fifty-second round 1): `k - 1` on a `u8` is a `u8`, so a step down
/// keeps the local's literal type, and `k` is a `u8` at every use. (It
/// was an `i8` while `u8 - u8` was an `i16`.)
#[test]
fn question_230_a_step_down_from_zero_keeps_a_u8() {
    let src = in_proc("  var k = 0\n  let a: bool = k\n  k = k - 1\n  let b: bool = k\n");
    assert_eq!(found(&src), ["u8 (k) :8", "u8 (k) :10"]);
}

/// Every step must fit: `k + 1` and `k - 1` both fit a `u8` under the hard
/// line (Fifty-second round 1), so the local stays a `u8`.
#[test]
fn question_230_a_keeping_step_and_a_step_down_keep_a_u8() {
    let src = in_proc("  var k = 0\n  k = k + 1\n  k = k - 1\n  let b: bool = k\n");
    assert_eq!(found(&src), ["u8 (k) :10"]);
}

/// 200 is a `u8`, and `k - 1` on a `u8` is a `u8` (the hard line,
/// Fifty-second round 1; it was an `i16`).
#[test]
fn question_230_two_hundred_stepped_down_stays_a_u8() {
    let src = in_proc("  var k = 200\n  k = k - 1\n  let b: bool = k\n");
    assert_eq!(found(&src), ["u8 (k) :9"]);
}

/// The literal on the left: `0 - k` on a `u8` is a `u8` (the hard line,
/// Fifty-second round 1; it was an `i8`).
#[test]
fn question_230_a_negating_step_keeps_a_u8() {
    let src = in_proc("  var k = 1\n  k = 0 - k\n  let b: bool = k\n");
    assert_eq!(found(&src), ["u8 (k) :9"]);
}

/// A literal written later counts too: 300 rules out `u8`, and the step
/// keeps a `u16` (the hard line, Fifty-second round 1; it was an `i16`).
#[test]
fn question_230_a_later_literal_and_a_step_down_make_a_u16() {
    let src = in_proc("  var k = 100\n  k = k - 1\n  k = 300\n  let b: bool = k\n");
    assert_eq!(found(&src), ["u16 (k) :10"]);
}

/// Only a `u32` holds 4000000000, and `k - 1` on a `u32` is a `u32` under
/// the hard line (Fifty-second round 1), so the type is consistent and
/// nothing is reported (this was D-ANNOTATION-NEEDED while the step was an
/// `i32`).
#[test]
fn question_230_a_u32_counter_stepped_down_needs_no_annotation() {
    let ds = checked(&in_proc("  var k = 4000000000\n  k = k - 1\n  let j = k\n"));
    let got: Vec<String> = ds
        .iter()
        .map(|d| {
            format!(
                "{}: {} | {} :{}",
                d.code.name(),
                d.message,
                d.remedy.as_deref().unwrap_or(""),
                d.primary.line
            )
        })
        .collect();
    assert_eq!(got, Vec::<String>::new());
    let src = in_proc("  var k = 4000000000\n  k = k - 1\n  let b: bool = k\n");
    assert_eq!(found(&src), ["u32 (k) :9"]);
}

/// 70000 needs a `u32`, and `k - 1` keeps it (the hard line, Fifty-second
/// round 1; it was an `i32`).
#[test]
fn question_230_a_large_counter_stepped_down_is_a_u32() {
    let src = in_proc("  var k = 70000\n  k = k - 1\n  let b: bool = k\n");
    assert_eq!(found(&src), ["u32 (k) :9"]);
}

/// A compound assignment computes in the place's type (04 §6): `k -= 1`
/// is no step, and `k` stays `u8` (a pin of the ruling's last sentence).
#[test]
fn pin_question_230_a_compound_step_keeps_u8() {
    let src = in_proc("  var k = 0\n  k -= 1\n  let b: bool = k\n");
    assert_eq!(found(&src), ["u8 (k) :9"]);
}

/// A step is typed at the declaration, in a scope of its own, and again
/// where it stands: in a handler, the local is typed, and its shadowing of
/// a field is told once.
#[test]
fn a_stepped_local_in_a_handler_is_typed_and_its_shadowing_told_once() {
    let ds = all(
        "actor A 8x8 {\n  k: u8 = 0\n  every frame {\n    var k = 0\n    k = k + 1\n    let b: bool = k\n  }\n}\n",
    );
    assert_eq!(ds.len(), 2, "{ds:#?}");
    assert!(ds[0].starts_with("D-SHADOWS-FIELD"), "{ds:#?}");
    assert!(ds[1].contains("found u8 (k)"), "{ds:#?}");
}

/// Two locals of one name in sibling blocks: one's step does not type the
/// other (the scan's identity rule). Since the hard line (Fifty-second
/// round 1) a step down keeps a `u8` too, so the second sibling is told
/// apart by a literal only it writes: 300 makes it a `u16`.
#[test]
fn sibling_counters_are_apart() {
    let src = format!(
        "{DECLS}task q() {{\n  race {{\n    var x = 0\n    x = x + 1\n    let b: bool = x\n  }} with {{\n    var x = 0\n    x = x - 1\n    x = 300\n    let c: bool = x\n  }}\n}}\n"
    );
    assert_eq!(found(&src), ["u8 (x) :10", "u16 (x) :15"]);
}

/// A clean program: counters stepped by themselves, used as counters.
#[test]
fn pin_counters_stepped_by_themselves_check_clean() {
    clean(&in_proc(
        "  var k = 0\n  k = k + 1\n  n = k\n  w = k\n  var i = 0\n  i = (i + 1) % 4\n  n = i\n  var j = 0\n  j = j - 1\n  h = j\n",
    ));
}

/// Anything else the value reads is no step: `k = k + n` stays as any
/// typed assignment is (untyped until the walk reaches it, in today's
/// checker). Under the elaborator a literal-only local has one type at
/// every use (part 12 ▸ Inference that stays), `u8` here, and is never a
/// silent Unknown (rulings ▸ Fifty-eighth round), so `let b: bool = k` is
/// refused; today's checker stays silent until the cut-over.
#[test]
fn pin_a_value_reading_another_name_is_no_step() {
    let src = in_proc("  var k = 0\n  let b: bool = k\n  k = k + n\n");
    assert_eq!(
        found(&src),
        until_cut_over(vec![], vec!["u8 (k) :8".to_owned()])
    );
}
