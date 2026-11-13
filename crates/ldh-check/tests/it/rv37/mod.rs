//! Review rv37's probes of commit 22bef4f (question 213: a fixed-point value
//! in an integer place; question 368 (a): an operator on a pair with no
//! asserts the behavior the rulings call for and fails today; the rest pin
//! what was checked and found sound.

use ldh_diag::{Code, Diagnostic};

use crate::shadow::until_cut_over;

fn checked(src: &str) -> Vec<Diagnostic> {
    let p = ldh_syntax::check("t.ldh", src);
    assert!(p.errors().is_empty(), "{src}\n{:?}", p.errors());
    ldh_check::check(&[p]).diagnostics
}

const DECLS: &str = "var f: fx = 1.5
var p: px = 2.0
var n: u8 = 0
var w: i16 = 0
var b: bool = false
var t: text = \"a\"
enum Mood { calm, mad }
var m: Mood = Mood.calm
var pos: v2 = (0, 0)
var vel: vel2 = (0, 0)
var d: Dir = .up
";

fn in_proc(body: &str) -> String {
    format!("{DECLS}proc go() {{\n{body}}}\n")
}

/// Whether `src` has a D-TYPE-MISMATCH (or, for a compound or a meeting
/// of two operands, a D-MIXED-TYPES): either refuses the fixed-point value.
fn refused(src: &str) -> bool {
    checked(src)
        .iter()
        .any(|d| matches!(d.code, Code::TypeMismatch | Code::MixedTypes))
}

fn assert_refused(src: &str) {
    assert!(refused(src), "checked clean, should be refused:\n{src}");
}

fn assert_clean(src: &str) {
    let ds = checked(src);
    assert!(ds.is_empty(), "{src}\n{ds:#?}");
}

// ---- F1: an untyped top-level `let` of a fixed-point literal is Unknown ----

#[test]
fn f1_an_untyped_fixed_let_assigned_to_a_u8() {
    assert_refused(&format!(
        "{DECLS}let HALF = 1.5\nproc go() {{\n  n = HALF\n}}\n"
    ));
}

#[test]
fn f1_an_untyped_fixed_let_as_an_argument_default_and_return() {
    assert_refused(&format!(
        "{DECLS}let HALF = 1.5\nproc take(a: u8) {{ n = a }}\nproc go() {{\n  take(HALF)\n}}\n"
    ));
    assert_refused(&format!(
        "{DECLS}let HALF = 1.5\nrecord R {{ x: u8 = HALF }}\n"
    ));
    assert_refused(&format!(
        "{DECLS}let HALF = 1.5\nfn give() -> u8 {{ return HALF }}\n"
    ));
    assert_refused(&format!(
        "{DECLS}let HALF = 1.5\nproc go() {{\n  n += HALF\n}}\n"
    ));
}

// ---- F2: an array literal's elements ----

#[test]
fn f2_a_fixed_element_of_an_integer_array_literal() {
    assert_refused(&in_proc("  let a: u8[2] = [f, 0]\n  n = a[0]\n"));
    assert_refused(&in_proc("  let a: u8[2] = [1.5, 0]\n  n = a[0]\n"));
    assert_refused(&format!("{DECLS}var a: u8[2] = [1.5, 0]\n"));
}

// ---- F3: a ring's push and its results ----

#[test]
fn f3_a_fixed_value_pushed_onto_an_integer_ring() {
    assert_refused(&format!(
        "{DECLS}var h: ring<u8, 4>\nproc go() {{\n  h.push(f)\n}}\n"
    ));
    assert_refused(&format!(
        "{DECLS}var h: ring<u8, 4>\nproc go() {{\n  h.push(1.5)\n}}\n"
    ));
}

#[test]
fn f3_a_fixed_ring_result_into_a_u8() {
    assert_refused(&format!(
        "{DECLS}var h: ring<fx, 4>\nproc go() {{\n  let v = h.pop() else {{ return }}\n  n = v\n}}\n"
    ));
}

// ---- F4: a callable parameter's default ----

#[test]
fn f4_a_fixed_default_of_an_integer_parameter() {
    assert_refused(&format!(
        "{DECLS}proc take(a: u8 = 1.5) {{ n = a }}\nproc go() {{ take() }}\n"
    ));
    assert_refused(&format!(
        "{DECLS}proc take(a: u8 = f) {{ n = a }}\nproc go() {{ take() }}\n"
    ));
}

/// A record field's default, which shares the grammar's `param`, is checked.
#[test]
fn a_fixed_record_field_default_is_refused() {
    assert_refused(&format!("{DECLS}record R {{ x: u8 = 1.5 }}\n"));
}

// ---- F5: a range bound ----

#[test]
fn f5_a_fixed_range_bound() {
    assert_refused(&in_proc("  for i in 0..f {\n    n = i\n  }\n"));
    assert_refused(&in_proc("  for i in 0..2.5 {\n    n = i\n  }\n"));
    assert_refused(&in_proc("  for i in 0.0..f {\n    n = 0\n  }\n"));
}

// ---- F6: an index ----

#[test]
fn f6_a_fixed_index() {
    assert_refused(&in_proc("  let a: u8[2] = [0, 0]\n  n = a[f]\n"));
    assert_refused(&in_proc("  let a: u8[2] = [0, 0]\n  n = a[1.5]\n"));
}

// ---- F7: shifts escape both rules ----

#[test]
fn f7_a_fixed_shift_count() {
    assert_refused(&in_proc("  n = n << f\n"));
    assert_refused(&in_proc("  n <<= f\n"));
    assert_refused(&in_proc("  n <<= 1.5\n"));
}

#[test]
fn f7_a_shift_on_a_pair_with_no_row() {
    assert_refused(&in_proc("  n = n << b\n"));
    assert_refused(&in_proc("  n = n >> t\n"));
    // Refused at the operand, not converted whole: `(b << 1) as u8` was a fix.
    let ds = checked(&in_proc("  n = b << 1\n"));
    assert_eq!(ds.len(), 1, "{ds:#?}");
    assert!(
        ds[0].fixes.is_empty() && ds[0].message.contains("operand of <<"),
        "{ds:#?}"
    );
}

/// rv37 F7 listed `f = f << 1` among the pairs with no row, but 04 §6
/// gives a shift of a fixed-point value its raw bits (`fx` 16, `px` 24),
/// so it stays legal (leaf `L9qshO`).
#[test]
fn a_shift_of_a_fixed_point_value_shifts_its_raw_bits() {
    assert_clean(&in_proc("  f = f << 1\n"));
}

// ---- F8: a fixed-point name in a table cell ----

#[test]
fn f8_a_fixed_name_or_parenthesized_literal_in_an_integer_column() {
    let r = "record R { n: u8 }\n";
    assert_refused(&format!(
        "let H: fx = 1.5\ntable t: R (n) {{\n  A: H\n}}\n{r}"
    ));
    assert_refused(&format!("table t: R (n) {{\n  A: (1.5)\n}}\n{r}"));
}

// ---- F9: `==` and `!=` are not judged at all ----

#[test]
fn f9_an_equality_with_no_row() {
    assert_refused(&in_proc("  let r: bool = b == 1\n  n = 0\n"));
    assert_refused(&in_proc("  let r: bool = m == 1\n  n = 0\n"));
    assert_refused(&in_proc("  let r: bool = t == 1\n  n = 0\n"));
    assert_refused(&in_proc("  let r: bool = b != f\n  n = 0\n"));
}

// ---- F10: a literal's remedy names an integer its type does not hold ----

/// The remedy's integer, written in, checks clean.
#[test]
fn f10_the_literal_remedy_names_an_integer_the_type_holds() {
    for (lit, ty) in [("255.5", "u8"), ("-0.5", "u8"), ("127.5", "i8")] {
        let src = in_proc(&format!("  let k: {ty} = {lit}\n  n = 0\n"));
        let ds = checked(&src);
        let remedy = ds[0].remedy.clone().unwrap_or_default();
        let int = remedy.rsplit(' ').next().unwrap();
        let fixed = in_proc(&format!("  let k: {ty} = {int}\n  n = 0\n"));
        assert_clean(&fixed);
    }
}

// ---- F11: `wait` of a fixed-point count gets the generic remedy ----

#[test]
fn f11_wait_of_a_fixed_count_names_rounding() {
    let src = format!("{DECLS}task go() {{\n  wait f\n}}\n");
    let ds = checked(&src);
    let d = ds
        .iter()
        .find(|d| d.code == Code::TypeMismatch)
        .expect("refused");
    assert!(
        d.remedy.as_deref().is_some_and(|r| r.contains("round(")),
        "{d:#?}"
    );
}

// ---- sound: suggestions apply cleanly, spans and bytes agree ----

/// Each suggestion, applied by its span, checks clean.
#[test]
fn every_suggestion_applied_checks_clean() {
    let bodies = [
        "  n = f\n",
        "  n = -f\n",
        "  n = (f)\n",
        "  w = p\n",
        "  n = q.x\n",
        "  n = sin(n)\n",
        "  n = clamp(f, 0.0, 2.0)\n",
        "  n = if b { f } else { f }\n",
        "  n = (f +\n    f)\n",
        "  let k: u8 = if t == \"\u{e9}\u{e9}\u{304c}\" { f } else { f }\n  n = k\n",
        "  n = f * 2.0\n",
    ];
    for body in bodies {
        let src = format!("{DECLS}var q: v2 = (0, 0)\nproc go() {{\n{body}}}\n");
        let ds = checked(&src);
        // An `if` straight into a place has the place's type pushed into
        // each value (part 12 ▸ Typing, An `if` expression; rulings ▸
        // Fifty-fourth round 10), so each `f` is its own report under the
        // elaborator; today's checker reports the `if` once until the
        // cut-over.
        let arms = body.contains(" else { f }");
        let want = if arms { until_cut_over(1, 2) } else { 1 };
        assert_eq!(ds.len(), want, "{src}\n{ds:#?}");
        let mut edits = Vec::new();
        for d in &ds {
            assert_eq!(d.suggestions.len(), 1, "{src}\n{ds:#?}");
            assert!(d.fixes.is_empty());
            let e = &d.suggestions[0];
            assert_eq!(&src[e.span.start..e.span.end], e.old);
            edits.push(e);
        }
        // Applied from the last, so each span still holds.
        edits.sort_by_key(|e| std::cmp::Reverse(e.span.start));
        let mut applied = src.clone();
        for e in edits {
            applied.replace_range(e.span.start..e.span.end, &e.replacement);
        }
        assert_clean(&applied);
    }
}

/// CRLF line ends: the suggestion's span still covers its old text.
#[test]
fn a_suggestion_over_crlf_lines_covers_its_text() {
    let src = format!("{DECLS}proc go() {{\r\n  n = (f +\r\n    f)\r\n}}\r\n");
    let ds = checked(&src);
    assert_eq!(ds.len(), 1, "{ds:#?}");
    let e = &ds[0].suggestions[0];
    assert_eq!(&src[e.span.start..e.span.end], e.old);
    assert_eq!(e.span.line, 13);
}

// ---- sound: the operator rule leaves the allowed pairs alone ----

#[test]
fn allowed_pairs_check_clean() {
    for (e, ty) in [
        ("f + p", "px"),
        ("f < p", "bool"),
        ("pos +| pos", "v2"),
        ("pos -% pos", "v2"),
        ("pos *% 2", "v2"),
        ("pos +% vel", "v2"),
        ("pos -| vel", "v2"),
        ("pos == pos", "bool"),
        ("d * 2", "v2"),
        ("2 * d", "v2"),
        ("d / 2", "v2"),
        ("d * f", "v2"),
        ("1.5 * d", "v2"),
        ("pos + d", "v2"),
        ("vel - d", "v2"),
    ] {
        assert_clean(&in_proc(&format!("  let r: {ty} = {e}\n  n = 0\n")));
    }
    assert_clean(&in_proc("  pos +|= pos\n"));
    assert_clean(&in_proc("  pos +%= vel\n"));
    assert_clean(&in_proc("  pos *%= 2\n"));
    assert_clean(&in_proc("  p += f\n"));
}

/// One report per refused pair, at the operand that is no number.
#[test]
fn refused_pairs_report_once() {
    for (e, ty, col) in [
        ("b * 2", "u8", 15),
        ("2 * b", "u8", 19),
        ("m < m", "bool", 17),
        ("pos % pos", "v2", 15),
        ("(b * 2) + 1", "u8", 16),
        ("pos *% pos", "v2", 22),
    ] {
        let src = in_proc(&format!("  let r: {ty} = {e}\n  n = 0\n"));
        let ds = checked(&src);
        assert_eq!(ds.len(), 1, "{src}\n{ds:#?}");
        assert_eq!(ds[0].code, Code::TypeMismatch);
        assert_eq!(ds[0].primary.col, col, "{src}\n{ds:#?}");
    }
}
