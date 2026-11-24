//! The neighbors of the rv4 probes (tests/rv4_probes.rs): for each fix, the
//! opposite case that must still be refused, and the forms the probe does
//! not cover.

fn parse_ok(src: &str) -> ldh_syntax::Parse {
    let parse = ldh_syntax::check("t.ldh", src);
    assert!(parse.errors().is_empty(), "{:?}\n{src}", parse.errors());
    parse
}

fn diags(src: &str) -> Vec<ldh_diag::Diagnostic> {
    ldh_check::check(&[parse_ok(src)]).diagnostics.clone()
}

fn names(src: &str) -> Vec<String> {
    diags(src)
        .iter()
        .map(|d| format!("{} :{} {}", d.code.name(), d.primary.line, d.message))
        .collect()
}

#[track_caller]
fn clean(src: &str) {
    let got = names(src);
    assert!(got.is_empty(), "want nothing, got {got:#?}\n{src}");
}

/// Exactly one diagnostic: `code` at `line`, its message holding `says`.
#[track_caller]
fn exactly(src: &str, code: &str, line: usize, says: &str) {
    let got = names(src);
    let want = format!("{code} :{line} ");
    assert!(
        got.len() == 1 && got[0].starts_with(&want) && got[0].contains(says),
        "want exactly one {code} at :{line} saying {says:?}, got {got:#?}\n{src}"
    );
}

/// Some diagnostic is `code` at `line`.
#[track_caller]
fn has(src: &str, code: &str, line: usize) {
    let got = names(src);
    let want = format!("{code} :{line} ");
    assert!(
        got.iter().any(|d| d.starts_with(&want)),
        "want {code} at :{line}, got {got:#?}\n{src}"
    );
}

const ACT: &str = "enum Mood { calm, mad }\nunion Act { Move(speed: u8, mood: Mood), Stay }\n";

// ---- F1, F2: a variant's payload by label, else by position -------------

#[test]
fn a_variant_payload_by_label_still_refuses_a_member_its_field_lacks() {
    let src = format!("{ACT}fn mk() -> Act {{\n  return .Move(mood: .fast, speed: 3)\n}}\n");
    exactly(&src, "D-UNKNOWN-NAME", 4, "Mood.fast");
}

#[test]
fn a_variant_payload_by_label_types_each_value_against_its_own_field() {
    let src = format!("{ACT}fn mk() -> Act {{\n  return .Move(speed: .calm, mood: .calm)\n}}\n");
    exactly(&src, "D-UNKNOWN-NAME", 4, "u8.calm");
}

#[test]
fn a_variant_payload_by_position_is_clean_in_order() {
    clean(&format!(
        "{ACT}fn mk() -> Act {{\n  return .Move(3, .calm)\n}}\n"
    ));
}

#[test]
fn a_variant_payload_by_position_out_of_order_is_refused() {
    // A payload is checked against its fields as a call's arguments are, so
    // the 3 bound to `mood` is a mismatch too.
    let src = format!("{ACT}fn mk() -> Act {{\n  return .Move(.calm, 3)\n}}\n");
    has(&src, "D-UNKNOWN-NAME", 4);
    has(&src, "D-TYPE-MISMATCH", 4);
}

#[test]
fn a_rand_in_a_labeled_payload_is_range_checked_against_its_own_field() {
    let src = "union Act { Move(speed: u8, far: u16), Stay }\nvar act: Act = .Stay\nproc h() {\n  act = .Move(speed: rand(0, 300), far: 1)\n}\n";
    has(src, "D-LITERAL-RANGE", 4);
}

// ---- F3: rand against an expected type -----------------------------------

#[test]
fn rand_stored_in_a_bool_names_both_types() {
    exactly(
        "proc r() {\n  let a: bool = rand(0, 1)\n  if a {\n    return\n  }\n}\n",
        "D-TYPE-MISMATCH",
        2,
        "expected bool in local a, found u8",
    );
}

#[test]
fn rand_stored_in_an_optional_enum_is_a_type_mismatch() {
    exactly(
        "var d: Dir? = none\nproc r() {\n  d = rand(0, 3)\n}\n",
        "D-TYPE-MISMATCH",
        3,
        "expected Dir? in var d, found u8",
    );
}

/// Was `rand_stored_in_an_fx_is_clean`: neither executor ran a fixed-point
/// `rand` (the interpreter stopped, unsupported), so the checker accepted
/// what nothing ran. 04 §6 ▸ `rand` (Revision 1760) refuses it, `px` and
/// `fx` alike, and the remedy keeps the draw in an integer local.
#[test]
fn rand_stored_in_an_fx_is_a_type_mismatch() {
    exactly(
        "var f: fx = 0\nproc r() {\n  f = rand(0, 3)\n}\n",
        "D-TYPE-MISMATCH",
        3,
        "expected fx in var f, found u8",
    );
}

#[test]
fn rand_passed_to_an_integer_parameter_is_still_range_checked() {
    has(
        "fn f(b: u8) -> u8 {\n  return b\n}\nvar n: u8 = 0\nproc r() {\n  n = f(rand(0, 300))\n}\n",
        "D-LITERAL-RANGE",
        6,
    );
}

#[test]
fn rand_with_no_expected_type_stays_clean() {
    clean("proc r() {\n  let dx = rand(-1, 300)\n  if dx == 0 {\n    return\n  }\n}\n");
}

// ---- F4: a compound assignment's expected type ---------------------------

#[test]
fn a_qualified_member_added_to_a_v2_is_clean() {
    clean("actor K 8x8 {\n  spot: v2 = (0, 0)\n  on tick {\n    spot += Dir.up\n  }\n}\n");
}

#[test]
fn a_bare_member_added_to_an_integer_is_still_refused() {
    let got = names("var n: u8 = 0\nproc r() {\n  n += .up\n}\n");
    assert!(
        got.len() == 1 && got[0].contains(":3 "),
        "want one diagnostic at :3, got {got:#?}"
    );
}

/// `rand` beside a `v2` is typed by its partner, and no row adds a scalar
/// to a `v2` (04 §6), so it is refused at `rand`, as `spot + rand(0, 3)`
/// is; it was accepted with no typed AST until the cut-over (leaf kVipam).
#[test]
fn rand_added_to_a_v2_is_refused_at_rand() {
    let got =
        names("actor K 8x8 {\n  spot: v2 = (0, 0)\n  on tick {\n    spot += rand(0, 3)\n  }\n}\n");
    assert_eq!(
        got,
        ["D-TYPE-MISMATCH :4 expected v2 in operand of +=, found u8 (rand(0, 3))"]
    );
}

// ---- F5: the exclusivity message names places -----------------------------

#[test]
fn the_exclusivity_message_names_a_labeled_field_place() {
    exactly(
        "record S { x: u8 }\nvar s: S = S(x: 0)\nproc q(inout a: u8, b: u8) {\n  a = b\n}\nproc r() {\n  q(a: &s.x, b: s.x)\n}\n",
        "D-EXCLUSIVITY",
        7,
        ": s.x is written by q, and s.x is passed beside it",
    );
}

// ---- F7: a local ring named like a global ---------------------------------

#[test]
fn a_fn_pushing_the_global_before_its_local_of_that_name_is_impure() {
    has(
        "var hist: ring<u8, 4>\nfn f() -> u8 {\n  hist.push(1)\n  var hist: ring<u8, 4> = []\n  hist.push(2)\n  return 1\n}\n",
        "D-FN-IMPURE",
        3,
    );
}

#[test]
fn a_fn_pushing_the_global_after_its_inner_local_ends_is_impure() {
    has(
        "var hist: ring<u8, 4>\nfn f(c: bool) -> u8 {\n  if c {\n    var hist: ring<u8, 4> = []\n    hist.push(2)\n  }\n  hist.push(1)\n  return 1\n}\n",
        "D-FN-IMPURE",
        7,
    );
}

#[test]
fn a_fn_pushing_the_global_names_the_var() {
    let got = names(
        "var hist: ring<u8, 4>\nfn f() -> u8 {\n  hist.push(1)\n  var hist: ring<u8, 4> = []\n  return 1\n}\n",
    );
    assert!(
        got.iter()
            .any(|d| d.starts_with("D-FN-IMPURE :3") && !d.contains("cannot tell")),
        "want D-FN-IMPURE at :3 naming the write, got {got:#?}"
    );
}

// ---- the D-PROC-IN-EXPRESSION remedy --------------------------------------

#[test]
fn the_hoist_remedy_shows_the_annotation_its_fix_writes() {
    let ds = diags("proc pick() -> u16 {\n  return rand(0, 300)\n}\n");
    let d = ds
        .iter()
        .find(|d| d.code.name() == "D-PROC-IN-EXPRESSION")
        .expect("D-PROC-IN-EXPRESSION");
    assert!(!d.fixes.is_empty(), "want a fix, got {d:#?}");
    let remedy = d.remedy.as_deref().unwrap_or("");
    assert!(
        remedy.starts_with("let r: u16 = rand(0, 300) on the line before (fix hoists it)"),
        "got {remedy:?}"
    );
}

#[test]
fn the_hoist_remedy_claims_no_fix_where_none_is_attached() {
    let ds = diags("var n: u8 = 0\nproc go() {\n  while rand(0, 3) == 0 {\n    n += 1\n  }\n}\n");
    let d = ds
        .iter()
        .find(|d| d.code.name() == "D-PROC-IN-EXPRESSION")
        .expect("D-PROC-IN-EXPRESSION");
    assert!(d.fixes.is_empty(), "want no fix, got {d:#?}");
    let remedy = d.remedy.as_deref().unwrap_or("");
    // `rand(0, 3)` beside `0` takes its partner's type, a `u8` (part 12 ▸
    // Typing, judge 2), which the hoisted `let` writes since the side
    // tables are the elaborator's (leaf kVipam); today's walk left it
    // untyped (`let r = rand(0, 3)`).
    assert!(
        remedy.starts_with("let r: u8 = rand(0, 3) on the line before; a proc is"),
        "got {remedy:?}"
    );
}
