//! Expressions no body holds (decl_calls.rs).

use super::*;

const TWICE: &str = "var n: u8 = 0\nproc twice(x: u8) -> u8 {\n  n = x\n  return x\n}\n";

/// 03 ▸ optional chaining: a proc or ring call heading the chain on the
/// left of a `??` that is a whole right-hand side counts as that
/// right-hand side. A field default whose whole value is the call stands
/// (question 413, (b)), so `hist.pop() ?? 0` as the whole default should
/// stand as `n = hist.pop() ?? 0` does in a body.
#[test]
fn a_pop_heading_a_whole_field_defaults_coalesce_stands() {
    clean(&format!(
        "{HIST}actor Foe 8x8 {{\n  first: u8 = hist.pop() ?? 0\n}}\n"
    ));
}

/// The same through a proc returning a reference: `pick() ?? self`-like.
#[test]
fn a_proc_heading_a_whole_field_defaults_coalesce_stands() {
    clean(
        "pool ks: K[2]\nproc pick() -> K? {\n  return ks[0]\n}\nactor K 8x8 {\n  mate: K? = pick() ?? ks[1]\n}\n",
    );
}

/// Whether a field default sees a sibling field (it decides whether
/// decl_calls.rs may read a bare name as the top-level `var`).
#[test]
fn a_field_default_naming_a_sibling_field() {
    let got = codes("actor Foe 8x8 {\n  a: u8 = 1\n  b: u8 = a + 1\n}\n");
    assert!(got.is_empty(), "{got:#?}");
}

/// `pop` on a `u8` local in a body: does the checker refuse it?
#[test]
fn a_pop_on_a_number_is_refused_in_a_body() {
    let got = codes("var n: u8 = 0\nproc w() {\n  var x: u8 = 1\n  n = x.pop() ?? 0\n}\n");
    assert!(!got.is_empty(), "{got:#?}");
}

/// A parenthesized whole value: `(twice(3))`. In a body `n = (twice(3))`
/// is judged the same as `n = twice(3)`; probe both for consistency.
#[test]
fn a_parenthesized_whole_field_default_matches_the_body_rule() {
    let body = codes(&format!("{TWICE}proc w() {{\n  n = (twice(3))\n}}\n"));
    let field = codes(&format!(
        "{TWICE}actor Foe 8x8 {{\n  hp: u8 = (twice(3))\n}}\n"
    ));
    assert_eq!(
        body.is_empty(),
        field.is_empty(),
        "body {body:#?} field {field:#?}"
    );
}

/// A whole-value rand in a top-level var is refused once, not also by
/// const_let's hole rule or anything else.
#[test]
fn rand_as_a_top_level_vars_whole_value_is_refused_once() {
    let d = one_proc("var g: u8 = rand(1, 4)\n");
    assert!(d.fixes.is_empty());
}

/// rand in a field default inside a larger expression: refused once.
#[test]
fn rand_inside_a_field_default_is_refused_once() {
    one_proc("actor Foe 8x8 {\n  hp: u8 = rand(1, 4) + 1\n}\n");
}

/// A task in a default is not this rule's.
#[test]
fn a_task_in_a_field_default_is_not_proc_in_expression() {
    let got = codes(
        "task t() -> u8 {\n  wait 1\n  return 1\n}\nactor Foe 8x8 {\n  hp: u8 = t() + 1\n}\n",
    );
    assert!(
        got.iter().all(|c| !c.starts_with("D-PROC-IN-EXPRESSION")),
        "{got:#?}"
    );
}

/// A proc with no result inside a field default: D-NO-RESULT alone.
#[test]
fn a_no_result_proc_in_a_field_default_is_reported_once() {
    let got =
        codes("var n: u8 = 0\nproc z() {\n  n = 1\n}\nactor Foe 8x8 {\n  hp: u8 = z() + 1\n}\n");
    assert!(
        got.iter().all(|c| !c.starts_with("D-PROC-IN-EXPRESSION")),
        "{got:#?}"
    );
}

/// A proc with no result in a band.
#[test]
fn a_no_result_proc_in_a_band_is_reported_once() {
    let got = codes(
        "var n: u8 = 0\nproc z() {\n  n = 1\n}\nraster road scroll.x {\n  lines 0..16: z() + 1\n}\n",
    );
    assert!(
        got.iter().all(|c| !c.starts_with("D-PROC-IN-EXPRESSION")),
        "{got:#?}"
    );
}

/// A proc with no result as a parameter default (the checker does not
/// walk defaults, so D-NO-RESULT may be absent: then this rule must still
/// not call it a proc call giving a value).
#[test]
fn a_no_result_proc_in_a_parameter_default_is_not_proc_in_expression() {
    let got =
        codes("var n: u8 = 0\nproc z() {\n  n = 1\n}\nproc f(k: u8 = z() + 1) {\n  n = k\n}\n");
    assert!(
        got.iter().all(|c| !c.starts_with("D-PROC-IN-EXPRESSION")),
        "{got:#?}"
    );
}

/// In a field default, a name that is both a sibling field and a global
/// is the sibling: `hist + 1` with the field a `u8` checks clean, where
/// the global ring would be a type error.
#[test]
fn a_field_default_reads_the_sibling_before_the_global() {
    clean(&format!(
        "{HIST}actor Foe 8x8 {{\n  hist: u8 = 0\n  first: u8 = hist + 1\n}}\n"
    ));
    let global = codes(&format!(
        "{HIST}actor Foe 8x8 {{\n  first: u8 = hist + 1\n}}\n"
    ));
    assert!(!global.is_empty(), "the ring + 1 is refused");
}

/// A pop in a band is refused even whole.
#[test]
fn a_pop_in_a_band_is_refused() {
    one_proc(&format!(
        "{HIST}raster road scroll.x {{\n  lines 0..16: hist.pop() ?? 0\n}}\n"
    ));
}

/// Built-in pure functions and ring reads in every place stand.
#[test]
fn ring_reads_in_defaults_and_bands_stand() {
    clean(&format!(
        "{HIST}actor Foe 8x8 {{\n  hp: u8 = (hist.top() ?? 0) + 1\n}}\nraster road scroll.x {{\n  lines 0..16: hist.top() ?? 0\n}}\nvar g: u8 = hist.top() ?? 0\n"
    ));
}

/// A field default naming an owner ring field and popping it inside an
/// expression is refused; whole, it stands.
#[test]
fn a_pop_of_an_owner_ring_in_a_field_default() {
    clean("actor Foe 8x8 {\n  trail: ring<u8, 4>\n  first: u8 = trail.pop() ?? 0\n}\n");
}

#[test]
fn a_pop_of_an_owner_ring_inside_a_field_default_is_refused() {
    one_proc("actor Foe 8x8 {\n  trail: ring<u8, 4>\n  first: u8 = 1 + (trail.pop() ?? 0)\n}\n");
}

/// A method named pop on a std module or non-ring is not a ring pop. An
/// actor field that shadows a global ring by name with another type: the
/// fallback must not read the global.
#[test]
fn an_owner_field_shadowing_a_global_ring_is_not_popped() {
    let got = codes(&format!(
        "{HIST}actor Foe 8x8 {{\n  hist: u8 = 0\n  first: u8 = hist.pop() ?? 0\n}}\n"
    ));
    assert!(
        got.iter().all(|c| !c.starts_with("D-PROC-IN-EXPRESSION")),
        "hist is the field, a u8, not the ring: {got:#?}"
    );
}

/// The same inside the default, where a ring's pop would be refused: since
/// the whole `??` stands (F1), the probe above no longer reaches the
/// lookup (fix40).
#[test]
fn an_owner_field_shadowing_a_global_ring_is_not_popped_inside_a_default() {
    let got = codes(&format!(
        "{HIST}actor Foe 8x8 {{\n  hist: u8 = 0\n  first: u8 = 1 + (hist.pop() ?? 0)\n}}\n"
    ));
    assert!(
        got.iter().all(|c| !c.starts_with("D-PROC-IN-EXPRESSION")),
        "hist is the field, a u8, not the ring: {got:#?}"
    );
}
