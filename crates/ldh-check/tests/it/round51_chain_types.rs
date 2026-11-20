//! Leaf `5MZetN`, rulings ▸ Fifty-first round 11 to 16 and the
//! optional-chaining design (project/2026-11-11-optional-chaining-design.md):
//! a pool subscript is `Kind?` (P4), a chain's type (P2), D-OPTIONAL-RESULT
//! (P3), D-NEVER-NONE on `?.` and `??` (P5), `??`'s type, procs under `??`
//! (P6), compound writes (P7), comparing optionals (P8), no narrowing
//! through a chain (P9), D-OPTIONAL-UNCHECKED's chain remedies (P10) and a
//! write through a chain as a write (P12).

/// Ball has a field of each optional shape; bs is its pool (lines 1 to 17).
const DECLS: &str = "actor Ball 8x8 {
  vx: i8 = 0
  hp: u8 = 3
  target: Foe? = none
  facing: Dir? = none
  heading: Dir = .up
  hist: ring<u8, 4>
}
actor Foe 8x8 {
  hp: u8 = 1
}
pool bs: Ball[4]
var g: u8 = 0
var flag: bool = false
scene Main {
  yield
}
";

const DECL_LINES: u32 = 17;

fn diags(body: &str) -> Vec<ldh_diag::Diagnostic> {
    let src = format!("{DECLS}{body}");
    let parse = ldh_syntax::check("t.ldh", &src);
    assert!(parse.errors().is_empty(), "{src}\n{:?}", parse.errors());
    ldh_check::check(&[parse]).diagnostics
}

/// Each diagnostic as `CODE :line:col message | remedy`, its line counted
/// within `body`.
fn all(body: &str) -> Vec<String> {
    diags(body)
        .iter()
        .map(|d| {
            format!(
                "{} :{}:{} {} | {}",
                d.code.name(),
                d.primary.line - DECL_LINES,
                d.primary.col,
                d.message,
                d.remedy.as_deref().unwrap_or("")
            )
        })
        .collect()
}

/// Each diagnostic as `CODE :line`, its line counted within `body`.
fn codes(body: &str) -> Vec<String> {
    diags(body)
        .iter()
        .map(|d| format!("{} :{}", d.code.name(), d.primary.line - DECL_LINES))
        .collect()
}

fn clean(body: &str) {
    assert_eq!(all(body), Vec::<String>::new(), "{body}");
}

/// `body` with every fix of every diagnostic applied, latest first.
fn fixed(body: &str) -> String {
    let src = format!("{DECLS}{body}");
    let mut edits: Vec<_> = diags(body).into_iter().flat_map(|d| d.fixes).collect();
    edits.sort_by_key(|e| std::cmp::Reverse(e.span.start));
    let mut out = src;
    for e in edits {
        assert_eq!(&out[e.span.start..e.span.end], e.old);
        out.replace_range(e.span.start..e.span.end, &e.replacement);
    }
    out[DECLS.len()..].to_owned()
}

// ---- P4: a pool subscript is Kind? -------------------------------------------

#[test]
fn a_write_through_a_pool_subscript_is_unchecked_and_offers_the_chain() {
    assert_eq!(
        all("proc p() {\n  bs[0].hp = 1\n}\n"),
        [
            "D-OPTIONAL-UNCHECKED :2:3 bs[0] may be none here (its type is Ball?) | chain it, skipped when none: bs[0]?.hp = 1, or unwrap it: if let b = bs[0] { … }"
        ]
    );
}

#[test]
fn a_read_through_a_pool_subscript_offers_a_default() {
    assert_eq!(
        all("proc p() {\n  g = bs[1].hp\n}\n"),
        [
            "D-OPTIONAL-UNCHECKED :2:7 bs[1] may be none here (its type is Ball?) | unwrap it: if let b = bs[1] { … }, or give a default: bs[1]?.hp ?? 0"
        ]
    );
}

#[test]
fn a_pool_subscript_never_narrows() {
    assert_eq!(
        codes("proc p() {\n  if bs[0] != none {\n    bs[0].hp = 1\n  }\n}\n"),
        ["D-OPTIONAL-UNCHECKED :3"]
    );
}

/// The last test was a `match bs[2]` with a `none =>` arm, refused since
/// rulings ▸ Sixty-first round 1; `!= none` tests it now.
#[test]
fn a_pool_subscript_binds_and_tests_as_an_optional() {
    clean(
        "proc p() {
  let b = bs[0]
  if let c = b {
    c.hp = 1
  }
  if let d = bs[1] {
    d.hp = 2
  }
  flag = bs[2] != none
}
test t \"one\" {
  expect bs[0] != none
}
",
    );
}

#[test]
fn a_constant_index_past_a_pools_capacity_is_out_of_range() {
    assert_eq!(
        codes("proc p() {\n  bs[4]?.hp = 1\n  g = bs[9]?.hp ?? 0\n  bs[3]?.hp = 1\n}\n"),
        ["D-LITERAL-RANGE :2", "D-LITERAL-RANGE :3"]
    );
}

#[test]
fn a_loop_over_a_pool_binds_live_members() {
    clean("proc p() {\n  for b in bs {\n    b.hp = 1\n  }\n}\n");
}

// ---- P2: a chain's type ----------------------------------------------------------

#[test]
fn a_chain_ending_in_a_reference_is_a_storable_optional_reference() {
    clean(
        "proc p(b: Ball?) {
  let t = b?.target
  if let u = t {
    u.hp = 1
  }
  var w: Foe? = bs[0]?.target
  t?.hp = 2
}
",
    );
    assert_eq!(
        codes("proc p(b: Ball?) {\n  let t = b?.target\n  t.hp = 1\n}\n"),
        ["D-OPTIONAL-UNCHECKED :3"]
    );
}

#[test]
fn a_chain_ending_in_a_direction_is_a_storable_dir_optional() {
    clean("proc p(b: Ball?) {\n  var d: Dir? = b?.facing\n  var e: Dir? = b?.heading\n}\n");
}

#[test]
fn a_chain_goes_on_through_fields_subscripts_and_ring_calls() {
    clean(
        "proc p(b: Ball?) {
  if let y = bs[0]?.pos.y {
    g = 1
  }
  bs[0]?.hist.push(3)
  b?.target?.hp = 1
  if let h = b?.target?.hp {
    g = h
  }
}
",
    );
}

#[test]
fn a_dot_after_an_optional_link_mid_chain_is_unchecked() {
    assert_eq!(
        codes("proc p(b: Ball?) {\n  b?.target.hp = 1\n  g = b?.target.hp ?? 0\n}\n"),
        ["D-OPTIONAL-UNCHECKED :2", "D-OPTIONAL-UNCHECKED :3"]
    );
}

// ---- P3: D-OPTIONAL-RESULT ------------------------------------------------------

#[test]
fn a_chained_value_stored_in_a_local_is_refused_with_its_remedy() {
    assert_eq!(
        all("proc p(b: Ball?) {\n  var y: u8 = b?.hp\n}\n"),
        [
            "D-OPTIONAL-RESULT :2:15 b?.hp may be none, so it cannot be stored in y | give a default: b?.hp ?? 0, or unwrap it: if let hp = b?.hp { … }"
        ]
    );
    assert_eq!(
        all("proc p() {\n  let y = bs[0]?.pos.y\n}\n"),
        [
            "D-OPTIONAL-RESULT :2:11 bs[0]?.pos.y may be none, so it cannot be stored in y | give a default: bs[0]?.pos.y ?? 0, or unwrap it: if let y = bs[0]?.pos.y { … }"
        ]
    );
}

#[test]
fn a_chained_value_stored_in_a_global_or_field_is_refused() {
    assert_eq!(
        all("proc p(b: Ball?, c: Ball) {\n  g = b?.hp\n  c.hp = b?.hp\n}\n"),
        [
            "D-OPTIONAL-RESULT :2:7 b?.hp may be none, so it cannot be stored in g | give a default: b?.hp ?? 0, or unwrap it: if let hp = b?.hp { … }",
            "D-OPTIONAL-RESULT :3:10 b?.hp may be none, so it cannot be stored in c.hp | give a default: b?.hp ?? 0, or unwrap it: if let hp = b?.hp { … }"
        ]
    );
}

#[test]
fn a_chained_value_passed_or_returned_is_refused() {
    let got = all(
        "proc f(n: u8) {\n  g = n\n}\nfn h(b: Ball?) -> u8 {\n  return b?.hp\n}\nproc p(b: Ball?) {\n  f(b?.hp)\n}\n",
    );
    assert_eq!(
        got,
        [
            "D-OPTIONAL-RESULT :5:10 b?.hp may be none, so it cannot be returned | give a default: b?.hp ?? 0, or unwrap it: if let hp = b?.hp { … }",
            "D-OPTIONAL-RESULT :8:5 b?.hp may be none, so it cannot be passed to f | give a default: b?.hp ?? 0, or unwrap it: if let hp = b?.hp { … }"
        ]
    );
}

#[test]
fn a_chained_value_ordered_or_in_arithmetic_is_refused_once() {
    let got = all(
        "proc p(b: Ball?) {\n  if b?.hp < 3 {\n    g = 1\n  }\n  g = b?.hp + 1\n  g = 2 * b?.hp\n  g = b?.hp & 1\n}\n",
    );
    let messages: Vec<&str> = got
        .iter()
        .map(|s| s.split(" | ").next().unwrap_or(""))
        .collect();
    assert_eq!(
        messages,
        [
            "D-OPTIONAL-RESULT :2:6 b?.hp may be none, so it cannot be compared with <",
            "D-OPTIONAL-RESULT :5:7 b?.hp may be none, so it cannot be added",
            "D-OPTIONAL-RESULT :6:11 b?.hp may be none, so it cannot be multiplied",
            "D-OPTIONAL-RESULT :7:7 b?.hp may be none, so it cannot be combined with &"
        ]
    );
}

/// A `match b?.hp` with a `none =>` arm stood here until rulings ▸
/// Sixty-first round 1 refused the arm; a `match` of the chained value
/// without one is rv31_probes ▸ rv31_the_ruled_consumers_….
#[test]
fn the_consumers_of_a_chained_value_are_clean() {
    clean(
        "proc p(b: Ball?, c: Ball?) {
  if let h = b?.hp {
    g = h
  }
  guard let k = b?.hp else {
    return
  }
  let m = b?.hp else {
    return
  }
  g = b?.hp ?? 0
  if b?.hp == 3 {
    g = k + m
  }
  if b?.hp != none {
    g = 2
  }
  flag = b?.hp == c?.hp
}
",
    );
}

#[test]
fn the_optional_result_is_not_fixable() {
    let d = diags("proc p(b: Ball?) {\n  g = b?.hp\n}\n");
    assert_eq!(d.len(), 1);
    assert!(d[0].fixes.is_empty(), "{:?}", d[0].fixes);
}

// ---- P5: ?. and ?? on what cannot be none --------------------------------------

#[test]
fn a_chain_on_a_reference_that_is_not_optional_is_never_none() {
    assert_eq!(
        all("proc p(b: Ball) {\n  g = b?.hp\n}\n"),
        [
            "D-NEVER-NONE :2:8 b cannot be none here (its type is Ball), so ?. never skips | write b.hp"
        ]
    );
    assert_eq!(
        fixed("proc p(b: Ball) {\n  g = b?.hp\n}\n"),
        "proc p(b: Ball) {\n  g = b.hp\n}\n"
    );
}

#[test]
fn a_chain_on_a_narrowed_name_is_never_none() {
    let body = "proc p(b: Ball?) {\n  guard let b else {\n    return\n  }\n  b?.hp = 1\n}\n";
    assert_eq!(
        all(body),
        [
            "D-NEVER-NONE :5:4 b cannot be none here (already checked), so ?. never skips | write b.hp"
        ]
    );
    assert!(fixed(body).contains("  b.hp = 1\n"), "{}", fixed(body));
}

#[test]
fn a_default_that_is_never_used_is_never_none() {
    assert_eq!(
        all("proc p(b: Ball) {\n  g = b.hp ?? 0\n}\n"),
        [
            "D-NEVER-NONE :2:12 b.hp cannot be none here (its type is u8), so ?? 0 is never used | drop ?? 0"
        ]
    );
    assert_eq!(
        fixed("proc p(b: Ball) {\n  g = b.hp ?? 0\n}\n"),
        "proc p(b: Ball) {\n  g = b.hp\n}\n"
    );
}

#[test]
fn one_fix_run_settles_a_chain_and_its_default() {
    assert_eq!(
        codes("proc p(b: Ball) {\n  g = b?.hp ?? 0\n}\n"),
        ["D-NEVER-NONE :2", "D-NEVER-NONE :2"]
    );
    assert_eq!(
        fixed("proc p(b: Ball) {\n  g = b?.hp ?? 0\n}\n"),
        "proc p(b: Ball) {\n  g = b.hp\n}\n"
    );
    let narrowed = "proc p(b: Ball?) {\n  if let b {\n    g = b?.hp ?? 0\n  }\n}\n";
    assert_eq!(codes(narrowed), ["D-NEVER-NONE :3", "D-NEVER-NONE :3"]);
    assert!(
        fixed(narrowed).contains("    g = b.hp\n"),
        "{}",
        fixed(narrowed)
    );
}

#[test]
fn a_chain_after_a_link_that_is_not_optional_is_never_none() {
    assert_eq!(
        all("proc p(b: Ball?) {\n  if let y = b?.pos?.y {\n    g = 1\n  }\n}\n"),
        [
            "D-NEVER-NONE :2:20 b?.pos cannot be none here (its type is v2), so ?. never skips | write b?.pos.y"
        ]
    );
}

// ---- ??: its type ------------------------------------------------------------------

#[test]
fn a_default_gives_the_value_type_or_an_optional_when_it_is_optional() {
    clean(
        "proc p(b: Ball?, c: Ball?, f: Foe) {\n  var y: u8 = b?.hp ?? 0\n  var t: Foe = b?.target ?? f\n  var z: u8 = b?.hp ?? c?.hp ?? 0\n}\n",
    );
    assert_eq!(
        codes(
            "proc p(b: Ball?, c: Ball?) {\n  var y: u8 = b?.hp ?? c?.hp\n  let t = b?.target ?? c?.target\n  t.hp = 1\n}\n"
        ),
        ["D-OPTIONAL-RESULT :2", "D-OPTIONAL-UNCHECKED :4"]
    );
}

#[test]
fn a_default_of_a_reference_must_be_of_the_same_kind() {
    assert_eq!(
        codes("proc p(b: Ball?, c: Ball) {\n  var t: Foe = b?.target ?? c\n}\n"),
        ["D-TYPE-MISMATCH :2"]
    );
}

#[test]
fn a_default_literal_is_held_to_the_value_type() {
    assert_eq!(
        codes("proc p(b: Ball?) {\n  g = b?.hp ?? 300\n}\n"),
        ["D-LITERAL-RANGE :2"]
    );
}

// ---- P6: procs and ring calls under ?? -------------------------------------------

#[test]
fn a_proc_on_the_left_of_a_default_is_a_whole_right_hand_side() {
    clean(
        "proc pick() -> Foe? {\n  return none\n}\nproc p(b: Ball?) {\n  g = pick()?.hp ?? 0\n  let t = pick() ?? b?.target\n  g = b?.hist.pop() ?? 0\n}\n",
    );
}

#[test]
fn a_proc_on_the_right_of_a_default_is_refused_with_no_fix() {
    let d =
        diags("proc near() -> u8 {\n  return 1\n}\nproc p(b: Ball?) {\n  g = b?.hp ?? near()\n}\n");
    assert_eq!(d.len(), 1, "{d:?}");
    assert_eq!(d[0].code.name(), "D-PROC-IN-EXPRESSION");
    assert!(d[0].fixes.is_empty(), "{:?}", d[0].fixes);
    clean("fn near() -> u8 {\n  return 1\n}\nproc p(b: Ball?) {\n  g = b?.hp ?? near()\n}\n");
}

// ---- P7, P8, P9 ----------------------------------------------------------------------

#[test]
fn a_compound_write_through_a_chain_is_allowed() {
    clean("proc p(b: Ball?) {\n  b?.hp -= 1\n  bs[0]?.hp += 1\n  b?.pos.x +|= 2\n}\n");
}

#[test]
fn two_optionals_compare_and_a_chain_tests_presence() {
    clean(
        "proc p(b: Ball?, c: Ball?) {\n  if b?.hp == c?.hp {\n    g = 1\n  }\n  if b?.target == none {\n    g = 2\n  }\n  flag = bs[0]?.target != none\n}\n",
    );
}

#[test]
fn binding_a_chains_value_does_not_narrow_its_base() {
    assert_eq!(
        codes("proc p(b: Ball?) {\n  if let y = b?.hp {\n    b.vx = 1\n  }\n}\n"),
        ["D-OPTIONAL-UNCHECKED :3"]
    );
}

// ---- P10: D-OPTIONAL-UNCHECKED's chain remedies --------------------------------

#[test]
fn an_unchecked_write_offers_the_chain_then_unwrapping() {
    assert_eq!(
        all("proc p(b: Ball?) {\n  b.hp = 1\n}\n"),
        [
            "D-OPTIONAL-UNCHECKED :2:3 b may be none here (its type is Ball?) | chain it, skipped when none: b?.hp = 1, or unwrap it: if let b { … }"
        ]
    );
}

#[test]
fn an_unchecked_read_offers_unwrapping_then_a_default() {
    assert_eq!(
        all("proc p(b: Ball?) {\n  g = b.hp\n}\n"),
        [
            "D-OPTIONAL-UNCHECKED :2:7 b may be none here (its type is Ball?) | unwrap it: if let b { … }, or give a default: b?.hp ?? 0"
        ]
    );
}

#[test]
fn where_a_spawn_bound_the_name_its_remedy_stays_first() {
    assert_eq!(
        all("proc p() {\n  let b = spawn Ball() in bs\n  b.hp = 1\n}\n"),
        [
            "D-OPTIONAL-UNCHECKED :3:3 b may be none here (spawn in bs can fail) | unwrap it: if let b { … }, or guard let b else { … }, or use spawn … else { }, or chain it, skipped when none: b?.hp = 1"
        ]
    );
}

#[test]
fn the_chain_remedy_is_never_an_automatic_fix() {
    let d = diags("proc p(b: Ball?) {\n  b.hp = 1\n}\n");
    assert!(d[0].fixes.is_empty(), "{:?}", d[0].fixes);
}

// ---- P12: a write through a chain is a write ----------------------------------

#[test]
fn a_write_through_a_chain_makes_a_fn_impure() {
    assert_eq!(
        codes("fn f(b: Ball?) -> u8 {\n  b?.hp = 1\n  return 0\n}\n"),
        ["D-FN-IMPURE :2"]
    );
    assert_eq!(
        codes("fn f(b: Ball?) -> u8 {\n  b?.hist.push(1)\n  return 0\n}\n"),
        ["D-FN-IMPURE :2"]
    );
}

#[test]
fn a_read_through_a_chain_is_a_read_of_the_field() {
    let src = format!("{DECLS}proc r(b: Ball?) {{\n  g = b?.hp ?? 0\n}}\n");
    let parses = [ldh_syntax::check("t.ldh", &src)];
    let checked = ldh_check::check(&parses);
    let r = checked.program.effects.callable("r").unwrap();
    let hp = ldh_check::Target::Field {
        owner: "Ball".into(),
        field: "hp".into(),
    };
    assert!(r.reads().any(|t| t == &hp), "{r:?}");
}
