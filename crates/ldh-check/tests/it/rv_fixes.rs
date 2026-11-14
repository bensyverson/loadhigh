//! Tests for the fixes of the rv1 and rv2 reviews (leaf nUvcOq) beyond the
//! reviewers' own probes: a labeled argument binds its own parameter at
//! every site that pairs arguments with parameters (args.rs ▸ param_for),
//! an ambiguous base that may name a module is not an unplaced write, and
//! the compound bitwise assignments are typed as their operators are.

fn parse_ok(src: &str) -> ldh_syntax::Parse {
    let parse = ldh_syntax::check("t.ldh", src);
    assert!(parse.errors().is_empty(), "{:?}\n{src}", parse.errors());
    parse
}

fn names(src: &str) -> Vec<String> {
    ldh_check::check(&[parse_ok(src)])
        .diagnostics
        .iter()
        // D-CHECKER-GAP stays filtered for an_enum_arm_on_an_unknown_value_absorbs: std.topdown,
        // which ldh-std does not embed, leaves its members untyped, so fail-closed refuses them
        // (part 12 Revision 65; 03 Revision 136, the backlog). These tests ask about the other codes.
        .filter(|d| d.code != ldh_diag::Code::CheckerGap)
        .map(|d| format!("{} :{} {}", d.code.name(), d.primary.line, d.message))
        .collect()
}

#[track_caller]
fn clean(src: &str) {
    let got = names(src);
    assert!(got.is_empty(), "want nothing, got {got:#?}\n{src}");
}

#[track_caller]
fn has(src: &str, code: &str) {
    let got = names(src);
    assert!(
        got.iter().any(|d| d.starts_with(code)),
        "want {code}, got {got:#?}\n{src}"
    );
}

#[track_caller]
fn lacks(src: &str, code: &str) {
    let got = names(src);
    assert!(
        !got.iter().any(|d| d.starts_with(code)),
        "want no {code}, got {got:#?}\n{src}"
    );
}

const GLOBALS: &str = "var g: u8 = 0\nvar h: u8 = 0\nvar x: u8 = 0\n";

// ---- exclusivity.rs: an `inout` argument passed by label ----------------------

#[test]
fn an_inout_argument_by_label_out_of_order_overlapping_another_is_refused() {
    has(
        &format!(
            "{GLOBALS}proc p(a: u8, b: u8, inout c: u8) {{\n  c = a + b\n}}\nproc q() {{\n  p(c: &g, a: g, b: h)\n}}\n"
        ),
        "D-EXCLUSIVITY",
    );
}

#[test]
fn a_by_value_argument_at_an_inout_position_by_label_is_not_an_inout() {
    // By position `c: g` would sit at `a`, an inout, and overlap `b: g`.
    clean(&format!(
        "{GLOBALS}proc p(inout a: u8, b: u8, c: u8) {{\n  a = b + c\n}}\nproc q() {{\n  p(c: g, b: g, a: &x)\n}}\n"
    ));
}

#[test]
fn a_parameter_passed_by_label_to_a_callee_that_writes_it_is_written() {
    // mid writes k through w's `o`, which k binds by label, so passing
    // self beside one of its fields is refused.
    has(
        "proc w(n: u8, o: K) {\n  o.hp = n\n}\nproc mid(k: K, v: u8) {\n  w(o: k, n: v)\n}\nactor K 8x8 {\n  hp: u8 = 3\n  who: u8 = 1\n  mid(self, who)\n  wait 1\n}\npool ks: K[2]\n",
        "D-EXCLUSIVITY",
    );
}

// ---- local_calls.rs: an argument to an `inout` parameter -----------------------

#[test]
fn a_by_value_argument_by_label_at_an_inout_position_keeps_the_facts_complete() {
    let src = format!(
        "{GLOBALS}proc p(a: u8, inout b: u8) {{\n  b = a\n}}\nproc q() {{\n  p(b: &g, a: 1)\n}}\n"
    );
    let parses = [parse_ok(&src)];
    let checked = ldh_check::check(&parses);
    assert!(checked.diagnostics.is_empty(), "{:#?}", checked.diagnostics);
    let q = checked.program.effects.callable("q").expect("q's facts");
    assert!(q.complete, "{q:?}");
    assert!(
        q.writes_target(&ldh_check::Target::Global("g".to_owned())),
        "{q:?}"
    );
}

// ---- local_methods.rs: an ambiguous base ----------------------------------------

#[test]
fn a_module_member_call_whose_name_is_bound_elsewhere_in_a_fn_is_not_impure() {
    lacks(
        "use std.grid\nfn w(m: u8) -> u8 {\n  if true {\n    let grid: u8 = 1\n    return grid\n  }\n  grid.place(m, m)\n  return 1\n}\n",
        "D-FN-IMPURE",
    );
}

#[test]
fn a_ring_top_statement_after_an_inner_shadow_in_a_fn_is_not_impure() {
    lacks(
        "actor K 8x8 {\n  trail: ring<u8, 4>\n}\npool ks: K[2]\nfn w(k: K) -> u8 {\n  if true {\n    let k: u8 = 1\n    return k\n  }\n  k.trail.top()\n  return 1\n}\n",
        "D-FN-IMPURE",
    );
}

#[test]
fn a_ring_push_statement_after_an_inner_shadow_in_a_fn_stays_impure() {
    has(
        "actor K 8x8 {\n  trail: ring<u8, 4>\n}\npool ks: K[2]\nfn w(k: K) -> u8 {\n  if true {\n    let k: u8 = 1\n    return k\n  }\n  k.trail.push(1)\n  return 1\n}\n",
        "D-FN-IMPURE",
    );
}

// ---- write.rs: compound bitwise assignment ---------------------------------------

#[test]
fn compound_bitwise_assignments_on_non_integers_are_mismatches() {
    has(
        "proc f() {\n  var b: bool = true\n  b |= true\n}\n",
        "D-TYPE-MISMATCH",
    );
    has(
        "proc f(m: px) {\n  var x: u8 = 1\n  x ^= m\n}\n",
        "D-TYPE-MISMATCH",
    );
}

/// `x |= m` is `x = x | m` (the hard line, rulings ▸ Fifty-second round
/// 2): a `u8` into a `u16` place meets it through a written cast.
#[test]
fn compound_bitwise_assignments_on_integers_stay_clean() {
    clean("proc f(m: u8) {\n  var x: u8 = 1\n  x &= m\n  x |= 0x0f\n  x ^= 3\n}\n");
    clean("proc f(m: u8) {\n  var x: u16 = 1\n  x |= m as u16\n}\n");
}

#[test]
fn other_compound_assignments_on_fx_stay_untyped() {
    clean("proc f() {\n  var x: fx = 1.5\n  x += 1\n  x -= 0.5\n}\n");
}

// ---- write.rs: a compound assignment's expected type (rv3 B1) --------------------

#[test]
fn a_wide_literal_added_to_a_u16_stays_clean() {
    clean("var score: u16 = 0\nproc p() {\n  score += 300\n}\n");
}

#[test]
fn rand_or_with_a_wide_bound_into_a_u16_takes_its_type() {
    clean("var score: u16 = 0\nproc p() {\n  score |= rand(0, 300)\n}\n");
}

// ---- hoist.rs: the hoisted `let` keeps a context-typed call's type (rv3 B2) ------

fn fix_text(src: &str) -> String {
    let parses = [parse_ok(src)];
    let mut edits: Vec<_> = ldh_check::check(&parses)
        .diagnostics
        .into_iter()
        .flat_map(|d| d.fixes)
        .collect();
    edits.sort_by_key(|e| std::cmp::Reverse(e.span.start));
    let mut out = src.to_owned();
    for e in edits {
        out.replace_range(e.span.start..e.span.end, &e.replacement);
    }
    out
}

#[test]
fn hoisting_rand_out_of_a_return_keeps_the_return_type() {
    let out = fix_text("proc roll() -> u16 {\n  return rand(0, 300)\n}\n");
    assert!(
        out.contains("  let r: u16 = rand(0, 300)\n  return r\n"),
        "{out}"
    );
}

#[test]
fn hoisting_a_declared_proc_writes_no_annotation() {
    let out = fix_text(
        "var g: u8 = 0\nproc pb() -> u8 {\n  g = 1\n  return 2\n}\nproc q() {\n  let y = 1 + pb()\n  g = y\n}\n",
    );
    assert!(out.contains("  let p = pb()\n"), "{out}");
}

// ---- patterns.rs: an enum's pattern on a type with no members (rv3 A2) -----------

const MOOD: &str = "enum Mood { calm, angry }\n";

#[test]
fn an_if_let_of_an_enum_member_on_an_integer_is_a_mismatch() {
    has(
        &format!("{MOOD}proc p(n: u8) {{\n  if let Mood.calm = n {{\n  }}\n}}\n"),
        "D-TYPE-MISMATCH",
    );
}

#[test]
fn a_member_arm_on_an_integer_names_nothing() {
    has(
        "proc p(n: u8) {\n  match n {\n    .up => {}\n    _ => {}\n  }\n}\n",
        "D-UNKNOWN-NAME",
    );
}

#[test]
fn an_enum_arm_on_an_unknown_value_absorbs() {
    clean(&format!(
        "{MOOD}use std.topdown {{ step }}\nproc p() {{\n  match step(1) {{\n    Mood.calm => {{}}\n    .up => {{}}\n    _ => {{}}\n  }}\n}}\n"
    ));
}
