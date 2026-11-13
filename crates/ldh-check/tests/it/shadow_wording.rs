//! Today's wording, which the elaborator takes in shadow mode (shadow
//! differences ▸ Families C2 and C3, project/2026-11-12-shadow-differences.md;
//! rulings ▸ Fifty-fourth round 1: an origin supplies the span and the
//! wording, never the rule). Each test holds with and without the cargo
//! feature `core-typing`.
//!
//! C2: the Core drops a parenthesized operand's parentheses, but a message
//! names the operand as written, a remedy keeps its grouping, and a fix
//! replaces the parentheses with it.

use ldh_diag::Diagnostic;

fn checked(src: &str) -> Vec<Diagnostic> {
    let p = ldh_syntax::check("t.ldh", src);
    assert!(p.errors().is_empty(), "{src}\n{:?}", p.errors());
    ldh_check::check(&[p]).diagnostics
}

const DECLS: &str = "var n: u8 = 0
var m: u8 = 0
var w: u16 = 0
var c: u8 = 0
";

fn in_proc(body: &str) -> String {
    format!("{DECLS}proc go() {{\n{body}}}\n")
}

/// Each diagnostic of `body` in a proc as `CODE: message | remedy`.
fn all(body: &str) -> Vec<String> {
    checked(&in_proc(body))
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

/// `src` with every fix applied.
fn fixed(src: &str) -> String {
    let mut edits: Vec<(usize, usize, String)> = checked(src)
        .iter()
        .flat_map(|d| d.fixes.iter())
        .map(|e| (e.span.start, e.span.end, e.replacement.clone()))
        .collect();
    edits.sort_by_key(|e| std::cmp::Reverse(e.0));
    let mut out = src.to_owned();
    for (s, e, r) in edits {
        out.replace_range(s..e, &r);
    }
    out
}

// ---- C2: a parenthesized operand ------------------------------------------

#[test]
fn a_mixed_operand_is_named_with_its_parentheses() {
    assert_eq!(
        all("  let a = (n + m) + w\n"),
        [
            "D-MIXED-TYPES: (n + m) + w mixes u8 (n + m) with u16 w; two numbers that meet are \
          one type | write ((n as u16) + (m as u16)) + w"
        ]
    );
}

#[test]
fn doubled_parentheses_are_kept_around_the_cast_leaves() {
    assert_eq!(
        all("  let a = w + ((n + 1))\n"),
        [
            "D-MIXED-TYPES: w + ((n + 1)) mixes u16 w with u8 ((n + 1)); two numbers that meet \
          are one type | write w + (((n as u16) + 1))"
        ]
    );
}

#[test]
fn a_parenthesized_wrap_is_cast_whole_as_written() {
    assert_eq!(
        all("  let a = (n +% 1) + w\n"),
        [
            "D-MIXED-TYPES: (n +% 1) + w mixes u8 (n +% 1) with u16 w; two numbers that meet are \
          one type | write ((n +% 1) as u16) + w"
        ]
    );
}

#[test]
fn a_parenthesized_name_is_cast_whole_as_written() {
    assert_eq!(
        all("  let a = (n) + w\n"),
        [
            "D-MIXED-TYPES: (n) + w mixes u8 (n) with u16 w; two numbers that meet are one type \
          | write ((n) as u16) + w"
        ]
    );
}

#[test]
fn a_call_argument_keeps_only_its_own_parentheses() {
    // The call's parentheses are not the operand's: `max(n, w)` names `n`.
    assert_eq!(
        all("  let a = max(n, w)\n"),
        [
            "D-MIXED-TYPES: max(n, w) mixes u8 n with u16 w; two numbers that meet are one type \
          | write max((n as u16), w)"
        ]
    );
}

#[test]
fn a_parenthesized_literal_cast_out_of_range_is_named_as_written() {
    let out = all("  c = (0 - 1) as u8\n");
    assert_eq!(out.len(), 1, "{out:?}");
    assert!(
        out[0].starts_with("D-LITERAL-RANGE: (0 - 1) does not fit u8 (max 255) in a cast |"),
        "{out:?}"
    );
}

#[test]
fn negating_a_parenthesized_unsigned_sum_is_fixed_whole() {
    let src = in_proc("  let k: i16 = -(n + m)\n");
    let out = fixed(&src);
    assert!(out.contains("-((n + m) as i16)"), "{out}");
    assert_eq!(checked(&out), Vec::<Diagnostic>::new(), "{out}");
}

// ---- C3: other wordings ---------------------------------------------------

const UNIONS: &str =
    "enum Mood { calm, angry }\nunion Act { Idle, Move(by: i8) }\nunion Two { One, Pair(n: u8) }\n";

const TABLES: &str = "record Foe { hp: u8, atk: u8 }
table foe_kinds: Foe (hp, atk) {
  SLIME: 12 5
  BAT: 9 6
}
record Pick { kind: foe_kinds.Row }
";

/// Each diagnostic of a whole program as `CODE :line:col message | remedy`.
fn whole(src: &str) -> Vec<String> {
    checked(src)
        .iter()
        .map(|d| {
            format!(
                "{} :{}:{} {} | {}",
                d.code.name(),
                d.primary.line,
                d.primary.col,
                d.message,
                d.remedy.clone().unwrap_or_default()
            )
        })
        .collect()
}

const CONVERT: &str = "convert it (as), or change the declaration";

#[test]
fn a_parenthesized_union_subject_is_compared_as_written() {
    let src = format!("{UNIONS}proc p(a: Act) {{\n  if (a) == Two.One {{ }}\n}}\n");
    assert_eq!(
        whole(&src),
        [format!(
            "D-TYPE-MISMATCH :5:13 expected Act in a comparison with (a), found Two (Two.One) | \
             {CONVERT}"
        )]
    );
}

#[test]
fn a_union_beside_an_enum_reports_the_union_as_written() {
    let src = format!("{UNIONS}proc p(m: Mood, a: Act) {{\n  if m != (a) {{ }}\n}}\n");
    assert_eq!(
        whole(&src),
        [format!(
            "D-TYPE-MISMATCH :5:11 expected Mood in a comparison with m, found Act ((a)) | \
             {CONVERT}"
        )]
    );
}

#[test]
fn a_let_row_locals_rom_write_names_the_copy() {
    let src = format!("{TABLES}proc a() {{\n  let r = foe_kinds.BAT\n  r.atk = 3\n}}\n");
    assert_eq!(
        whole(&src),
        [
            "D-ROM-WRITE :9:3 r.atk is in ROM | write var r: Foe where r is declared, so it holds \
          a copy of the row"
        ]
    );
}

#[test]
fn a_row_parameter_or_a_row_field_keeps_the_catalogs_remedy() {
    let param = format!("{TABLES}proc a(r: foe_kinds.Row) {{\n  r.atk = 3\n}}\n");
    assert_eq!(
        whole(&param),
        ["D-ROM-WRITE :8:3 r.atk is in ROM | copy the row into a record first"]
    );
    let field =
        format!("{TABLES}proc a() {{\n  var p = Pick(kind: foe_kinds.BAT)\n  p.kind.hp = 3\n}}\n");
    assert_eq!(
        whole(&field),
        ["D-ROM-WRITE :9:3 p.kind.hp is in ROM | copy the row into a record first"]
    );
}

const LENGTH: &str = "use an array of the expected length, or change the declaration";

#[test]
fn an_inner_rule_of_another_length_is_refused_on_the_whole_rule() {
    assert_eq!(
        whole("let G: u8[2][2] = [for j in 0..2: [for i in 0..3: 0]]\n"),
        [format!(
            "D-TYPE-MISMATCH :1:19 expected u8[2][2] in let G, found u8[2][3] ([for j in 0..2: \
             [for i in 0..3: 0]]) | {LENGTH}"
        )]
    );
}

#[test]
fn a_rule_nested_three_deep_names_its_own_type() {
    assert_eq!(
        whole("let G: u8[2][2][2] = [for k in 0..2: [for j in 0..2: [for i in 0..3: 0]]]\n"),
        [format!(
            "D-TYPE-MISMATCH :1:22 expected u8[2][2][2] in let G, found u8[2][2][3] ([for k in \
             0..2: [for j in 0..2: [for i in 0..3: 0]]]) | {LENGTH}"
        )]
    );
}

/// The message only: the remedy differs (today's casts every argument of
/// the `clamp`, the elaborator writes the `min` or `max` it became), which
/// is left to its own leaf.
fn message(src: &str) -> Vec<String> {
    whole(src)
        .into_iter()
        .map(|d| d.split(" | ").next().unwrap_or_default().to_owned())
        .collect()
}

#[test]
fn clamp_names_its_first_typed_argument() {
    assert_eq!(
        message("fn f(lo: i8, hi: u8) -> i16 {\n  return clamp(3, lo, hi)\n}\n"),
        [
            "D-MIXED-TYPES :2:10 clamp(3, lo, hi) mixes i8 lo with u8 hi; two numbers that meet \
          are one type"
        ]
    );
    assert_eq!(
        message("fn f(v: i8, lo: u8, hi: i8) -> i16 {\n  return clamp(v, lo, hi)\n}\n"),
        [
            "D-MIXED-TYPES :2:10 clamp(v, lo, hi) mixes i8 v with u8 lo; two numbers that meet \
          are one type"
        ]
    );
}
