//! Reviewer probes for ea473b6 (rulings 34, 38, 47, 50, 55, part of 46).
//! Each test asserts the behavior the design requires; a failing test is a
//! finding.

fn parse_ok(src: &str) -> ldh_syntax::Parse {
    let parse = ldh_syntax::check("t.ldh", src);
    assert!(parse.errors().is_empty(), "{:?}\n{src}", parse.errors());
    parse
}

fn diags(src: &str) -> Vec<ldh_diag::Diagnostic> {
    ldh_check::check(&[parse_ok(src)])
        .diagnostics
        .into_iter()
        // D-CHECKER-GAP stays filtered for a_callee_reaching_an_unknown_std_member_is_no_false_refusal:
        // std.topdown, which ldh-std does not embed, leaves its members untyped, so fail-closed
        // refuses them (part 12 Revision 65; 03 Revision 136, the backlog). These tests ask about the
        // other codes.
        .filter(|d| d.code != ldh_diag::Code::CheckerGap)
        .collect::<Vec<_>>()
}

fn names(src: &str) -> Vec<String> {
    diags(src)
        .iter()
        .map(|d| {
            format!(
                "{} :{}:{} {}",
                d.code.name(),
                d.primary.line,
                d.primary.col,
                d.message
            )
        })
        .collect()
}

fn count(src: &str, code: &str) -> usize {
    diags(src).iter().filter(|d| d.code.name() == code).count()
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

const STATS: &str =
    "record Stats { hp: u8, mp: u8 }\nvar stats: Stats = Stats(hp: 3, mp: 1)\nvar g: u8 = 0\n";

// ---- by-value exclusivity (ruling 38) ----------------------------------------

#[test]
fn an_actor_argument_written_beside_its_field_is_reported_once() {
    // exclusivity.rs's actor rule and by_value.rs both see this call.
    let src = "record Body { y: u8 }\nproc animate(h: Hero, b: Body) {\n  h.body.y = b.y\n}\nactor Hero 8x8 {\n  body: Body = Body(y: 0)\n  animate(self, self.body)\n  wait 1\n}\n";
    assert_eq!(count(src, "D-EXCLUSIVITY"), 1, "{:#?}", names(src));
}

#[test]
fn a_labeled_argument_out_of_order_is_checked_against_its_own_parameter() {
    // by_value_args pairs arguments with parameters by position; a label
    // binds by name (args.rs ▸ param_for).
    let src = "proc hurt(o: K, n: u8) {\n  o.hp = n\n}\nactor K 8x8 {\n  hp: u8 = 3\n  rival: K? = none\n  if let o = rival {\n    hurt(n: hp, o: o)\n  }\n  wait 1\n}\npool ks: K[2]\n";
    has(src, "D-EXCLUSIVITY");
}

#[test]
fn a_labeled_by_value_argument_at_an_actor_position_is_not_skipped() {
    let src = format!(
        "{STATS}proc p(o: K, h: u8) {{\n  stats.hp = h\n}}\nactor K 8x8 {{\n  p(h: stats.hp, o: self)\n  wait 1\n}}\n"
    );
    has(&src, "D-EXCLUSIVITY");
}

#[test]
fn passing_a_global_to_a_task_that_writes_it_is_held_for_question_66() {
    // Question 66, ruled (rulings ▸ Thirty-third round 3): a task copies its
    // by-value arguments at the call, so ruling 38's refusal does not apply.
    clean(&format!(
        "{STATS}task t(h: u8) {{\n  wait 1\n  stats.hp = h\n}}\nactor K 8x8 {{\n  await t(stats.hp)\n  wait 1\n}}\n"
    ));
}

#[test]
fn a_callee_writing_its_inout_parameter_does_not_conflict_with_an_unrelated_by_value_argument() {
    clean(&format!(
        "{STATS}var other: Stats = Stats(hp: 1, mp: 1)\nproc p(inout r: Stats, h: u8) {{\n  r.hp = h\n}}\nproc q() {{\n  p(&other, stats.hp)\n}}\n"
    ));
}

#[test]
fn inout_and_by_value_of_one_place_is_reported_once() {
    let src = format!(
        "{STATS}proc p(inout r: Stats, h: u8) {{\n  r.hp = h\n}}\nproc q() {{\n  p(&stats, stats.hp)\n}}\n"
    );
    assert_eq!(count(&src, "D-EXCLUSIVITY"), 1, "{:#?}", names(&src));
}

#[test]
fn a_constant_argument_is_accepted() {
    clean(&format!(
        "{STATS}let LIMIT: u8 = 9\nproc p(h: u8) {{\n  g = h\n}}\nproc q() {{\n  p(LIMIT)\n}}\n"
    ));
}

#[test]
fn a_callee_writing_a_different_kinds_same_field_is_accepted() {
    clean(
        "proc hurt(o: A, n: u8) {\n  o.hp = n\n}\nactor A 8x8 {\n  hp: u8 = 3\n}\nactor B 8x8 {\n  hp: u8 = 3\n  for a in as_ {\n    hurt(a, hp)\n  }\n  wait 1\n}\npool as_: A[2]\npool bs: B[2]\n",
    );
}

#[test]
fn a_callee_writing_a_scene_field_conflicts_with_passing_it() {
    has(
        "proc p(h: u8) {\n  Play.hits = h\n}\nscene Play {\n  hits: u8 = 0\n  p(hits)\n  wait 1\n}\n",
        "D-EXCLUSIVITY",
    );
}

#[test]
fn a_ring_global_the_callee_pushes_is_refused_when_passed() {
    has(
        "var hist: ring<u8, 4>\nproc p(h: ring<u8, 4>) {\n  hist.push(1)\n}\nproc q() {\n  p(hist)\n}\n",
        "D-EXCLUSIVITY",
    );
}

#[test]
fn a_fn_callee_never_conflicts() {
    clean(&format!(
        "{STATS}fn f(r: Stats) -> u8 {{\n  return r.hp\n}}\nproc q() {{\n  g = f(stats)\n}}\n"
    ));
}

#[test]
fn an_element_of_a_global_array_the_callee_writes_is_refused() {
    has(
        "var xs: u8[4] = [0, 0, 0, 0]\nproc p(h: u8) {\n  xs[1] = h\n}\nproc q() {\n  p(xs[0])\n}\n",
        "D-EXCLUSIVITY",
    );
}

// ---- ring methods are writes ----------------------------------------------------

#[test]
fn a_ring_push_statement_on_a_read_only_parameter_is_reported_once() {
    let src = "proc w(h: ring<u8, 4>) {\n  h.push(1)\n}\n";
    assert_eq!(count(src, "D-PARAM-READONLY"), 1, "{:#?}", names(src));
}

#[test]
fn a_ring_pop_in_an_expression_on_a_read_only_parameter_is_reported_once() {
    let src = "proc w(h: ring<u8, 4>) -> u8 {\n  let t = h.pop() else {\n    return 0\n  }\n  return t\n}\n";
    assert_eq!(count(src, "D-PARAM-READONLY"), 1, "{:#?}", names(src));
}

#[test]
fn fn_popping_a_parameters_ring_in_an_expression_after_an_inner_shadow_is_impure() {
    // method_stmt treats an ambiguous base as an unplaced write;
    // method_expr does not.
    let src = "actor K 8x8 {\n  trail: ring<u8, 4>\n}\npool ks: K[2]\nfn w(k: K) -> u8 {\n  if true {\n    let k: u8 = 1\n    return k\n  }\n  let t = k.trail.pop() else {\n    return 0\n  }\n  return t\n}\n";
    has(src, "D-FN-IMPURE");
}

/// The inner shadow is D-SHADOWS-LOCAL since rulings ▸ Forty-first round 2
/// (this asserted no diagnostic at all before); the effect facts must still
/// find the fn pure, so that is the only diagnostic.
#[test]
fn fn_reading_a_parameters_ring_after_an_inner_shadow_is_pure() {
    let src = "actor K 8x8 {\n  trail: ring<u8, 4>\n}\npool ks: K[2]\nfn w(k: K) -> u8 {\n  if true {\n    let k: u8 = 1\n    return k\n  }\n  return k.trail.size()\n}\n";
    let got = names(src);
    assert_eq!(got.len(), 1, "{got:#?}");
    assert!(got[0].starts_with("D-SHADOWS-LOCAL"), "{got:#?}");
}

#[test]
fn a_parenthesized_read_only_ring_push_is_refused() {
    has(
        "proc w(h: ring<u8, 4>) -> u8 {\n  let t = (h).pop() else {\n    return 0\n  }\n  return t\n}\n",
        "D-PARAM-READONLY",
    );
}

#[test]
fn a_ring_in_an_array_field_of_a_read_only_record_is_refused() {
    has(
        "record R { hs: ring<u8, 4>[2] }\nproc w(r: R) {\n  r.hs[0].push(1)\n}\n",
        "D-PARAM-READONLY",
    );
}

#[test]
fn a_local_ring_shadowing_nothing_is_accepted() {
    clean("proc w() -> u8 {\n  var h: ring<u8, 4> = []\n  h.push(1)\n  return h.size()\n}\n");
}

// ---- bitwise operators (ruling 50) ------------------------------------------------

/// Two integer types meet through a written cast since the hard line
/// (rulings ▸ Fifty-second round 2).
#[test]
fn integer_bitwise_forms_stay_clean() {
    clean("fn f(a: u8, b: u16) -> u16 {\n  return (a as u16) & b\n}\n");
    clean("fn f(a: i8) -> i8 {\n  return a & -1\n}\n");
    clean("fn f(a: u8) -> u8 {\n  return (a & 0x0f) | 0xf0\n}\n");
    clean("fn f(a: u8) -> u8 {\n  return ~a\n}\n");
    clean("fn f() -> u8 {\n  return ~5 & 3\n}\n");
    clean("fn f(a: u32, b: u32) -> u32 {\n  return a ^ b\n}\n");
}

#[test]
fn shifts_on_integers_stay_clean() {
    clean("fn f(a: u8) -> u8 {\n  return a << 1\n}\n");
    clean("fn f(a: i16, n: u8) -> i16 {\n  return a >> n\n}\n");
}

#[test]
fn compound_bitwise_and_on_fx_is_a_mismatch() {
    // 04 ▸ 6: an fx operand of & is D-TYPE-MISMATCH; `x &= m` is `x & m`.
    let src = "proc f() {\n  var x: fx = 1.5\n  x &= 3\n}\n";
    has(src, "D-TYPE-MISMATCH");
}

#[test]
fn a_bool_operand_of_tilde_is_a_mismatch() {
    has(
        "fn f(a: bool) -> u8 {\n  let m = ~a\n  return 0\n}\n",
        "D-TYPE-MISMATCH",
    );
}

#[test]
fn both_operands_wrong_reports_once() {
    let src = "fn f(a: fx, b: px) -> u8 {\n  let m = a | b\n  return 0\n}\n";
    assert_eq!(count(src, "D-TYPE-MISMATCH"), 1, "{:#?}", names(src));
}

// ---- rand (ruling 46) and min/max/clamp/abs (ruling 47) ----------------------------

#[test]
fn rand_with_a_typed_bound_takes_its_type_over_the_expected_one() {
    // Rulings ▸ Twenty-ninth round 11 let an expected type win over a typed
    // bound (-5 fit i16 and the u8 widened). Since the hard line (rulings ▸
    // Fifty-second round 3, rand takes one type) the typed bound fixes it,
    // so -5 is out of a u8's range; cast to i16, it checks clean.
    let src = "proc f(len: u8) -> i16 {\n  let x: i16 = rand(-5, len)\n  return x\n}\n";
    assert_eq!(
        names(src),
        ["D-LITERAL-RANGE :2:21 -5 does not fit u8 (max 255) in an argument of rand"]
    );
    clean("proc f(len: u8) -> i16 {\n  let x: i16 = rand(-5, len as i16)\n  return x\n}\n");
}

#[test]
fn rand_with_a_typed_bound_and_no_context_is_that_type() {
    clean("proc f(len: u8) -> u8 {\n  let r = rand(0, len)\n  let z: u8 = r\n  return z\n}\n");
}

#[test]
fn min_of_u8_and_a_literal_widening_into_u16_is_clean() {
    clean("fn f(a: u8) -> u16 {\n  let x: u16 = max(a, 3)\n  return x\n}\n");
}

// ---- unknown manifest target (ruling 55) -------------------------------------------

#[test]
fn an_unknown_target_in_a_multi_line_manifest_is_at_its_value() {
    let src = "game Demo {\n  target: gbx,\n  edition: 1\n}\nvar count: u8 = 0\n";
    let ds = diags(src);
    assert_eq!(ds.len(), 1, "{:#?}", names(src));
    assert_eq!(
        (ds[0].code.name(), ds[0].primary.line, ds[0].primary.col),
        ("D-UNKNOWN-TARGET", 2, 11)
    );
}

#[test]
fn a_seed_that_wraps_to_zero_in_u16_is_refused() {
    // The stream's state is a u16 (ldh_tables::RandStream); 65536 is 0
    // there, or out of range. Either way not accepted silently. Ruled
    // (rulings ▸ Thirty-fourth round 4): a seed is 1 to 65535, so it is
    // D-LITERAL-RANGE (leaf `4xjnId`).
    let got = names("rng bag seeded 65536\n");
    assert!(!got.is_empty(), "accepted silently");
}

#[test]
fn show_rival_from_03_stays_legal() {
    // 03 ▸ Parameters names this call legal: `who` is the actor's own u8
    // field, which `a: Actor` cannot reach.
    clean(
        "proc show_rival(a: Actor, who: u8, x: u8, y: u8) {\n  a.pos = (0, 0)\n}\nactor K 8x8 {\n  who: u8 = 1\n  show_rival(self, who, 60, 255)\n  wait 1\n}\n",
    );
}

#[test]
fn a_ring_size_statement_after_an_inner_shadow_in_a_fn_is_not_impure() {
    let src = "actor K 8x8 {\n  trail: ring<u8, 4>\n}\npool ks: K[2]\nfn w(k: K) -> u8 {\n  if true {\n    let k: u8 = 1\n    return k\n  }\n  k.trail.size()\n  return 1\n}\n";
    let got = names(src);
    assert!(
        !got.iter().any(|d| d.starts_with("D-FN-IMPURE")),
        "{got:#?}"
    );
}

#[test]
fn a_protocol_write_does_not_reach_a_nonconforming_kind() {
    clean(
        "protocol Hp { hp: u8 }\nproc hurt(o: Hp, n: u8) {\n  o.hp = n\n}\nactor J: Hp 8x8 {\n  hp: u8 = 1\n}\nactor K 8x8 {\n  hp: u8 = 3\n  for j in js {\n    hurt(j, hp)\n  }\n  wait 1\n}\npool js: J[2]\npool ks: K[2]\n",
    );
}

#[test]
fn a_callee_reaching_an_unknown_std_member_is_no_false_refusal() {
    // std.topdown, which ldh-std does not embed: its members' facts are
    // unknown. (This was std.grid until ldh-std embedded it; with grid's
    // facts `place` writes `Gridded.cell`, and passing `cell` beside `self`
    // is D-EXCLUSIVITY, std_imports.rs.)
    clean(&format!(
        "{STATS}use std.topdown {{ Cell, Gridded }}\nproc p(m: Gridded, c: Cell, h: u8) {{\n  topdown.place(m, c)\n  g = h\n}}\nactor K: Gridded 8x8 {{\n  cell: Cell = Cell(x: 0, y: 0)\n  p(self, cell, stats.hp)\n  wait 1\n}}\n"
    ));
}
