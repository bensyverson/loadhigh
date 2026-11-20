//! Leaf `U2NIKF` built flow typing of optional references as TypeScript's
//! (question 223 option (a), rulings ▸ Forty-eighth round 7 and 23);
//! rulings ▸ Seventy-sixth round 1 (leaf `HiNeS6`) withdrew every
//! narrowing by a test: only `if let` and `guard let` unwrap. What this
//! file holds now: no comparison, `while`, `wait until`, handler's `when`,
//! `||`, assignment or initializer narrows, and each draws
//! D-OPTIONAL-UNCHECKED; a `guard let` unwraps the rest of its block,
//! early exits by `break`, `continue` and `goto` included; the walk's
//! joins, loop tops and waits still end an unwrapping (a wait only of a
//! kind some `kill` can kill: question 282, leaf `RZoSi3`); a field or a
//! `var` is never narrowed; a write is a read.

/// A single kind Ball, a pooled kind Shot and a scene Main (lines 1 to
/// 11); a body's lines are counted from the line after.
const DECLS: &str = "actor Ball 8x8 {
  vx: i8 = 0
}
actor Shot 8x8 {
  vx: i8 = 0
}
pool shots: Shot[4]
var flag: bool = false
scene Main {
  yield
}
";

const DECL_LINES: u32 = 11;

/// Each diagnostic as `CODE :line name (reason) | remedy`, its line counted
/// within `body`.
fn report(body: &str) -> Vec<String> {
    let src = format!("{DECLS}{body}");
    let parse = ldh_syntax::check("t.ldh", &src);
    assert!(parse.errors().is_empty(), "{src}\n{:?}", parse.errors());
    let parses = [parse];
    ldh_check::check(&parses)
        .diagnostics
        .iter()
        .map(|d| {
            format!(
                "{} :{} {} | {}",
                d.code.name(),
                d.primary.line - DECL_LINES,
                d.message,
                d.remedy.as_deref().unwrap_or("")
            )
        })
        .collect()
}

/// The D-OPTIONAL-UNCHECKED lines of `body`, as `:line name`, asserting
/// it draws no other diagnostic.
fn unchecked(body: &str) -> Vec<String> {
    unchecked_of(report(body), body)
}

/// [`unchecked`] of `body`, which assigns or lends a name a `guard let`
/// unwrapped: a `let` (rulings ▸ Seventy-eighth round 1), so both checkers
/// refuse the write as D-LET-REASSIGNED, and the write ends no unwrapping.
fn unchecked_after_a_write(body: &str) -> Vec<String> {
    let (lets, rest): (Vec<String>, Vec<String>) = report(body)
        .into_iter()
        .partition(|d| d.starts_with("D-LET-REASSIGNED"));
    assert!(!lets.is_empty(), "{body}");
    unchecked_of(rest, body)
}

fn unchecked_of(all: Vec<String>, body: &str) -> Vec<String> {
    let mut out = Vec::new();
    for d in &all {
        let Some(rest) = d.strip_prefix("D-OPTIONAL-UNCHECKED ") else {
            panic!("another diagnostic: {all:#?}\n{body}");
        };
        let (at, msg) = rest.split_once(' ').expect("a line and a message");
        let name = msg.split(' ').next().unwrap_or("");
        out.push(format!("{at} {name}"));
    }
    out
}

fn clean(body: &str) {
    assert_eq!(report(body), Vec::<String>::new(), "{body}");
}

// ---- (1) early exits --------------------------------------------------------
//
// Rulings ▸ Seventy-sixth round 1: an early exit on `b == none` narrows
// nothing; `guard let b else { … }` is the form, and it unwraps what
// follows to the end of the block.

#[test]
fn an_early_return_on_none_no_longer_narrows_and_offers_guard_let() {
    assert_eq!(
        report("proc p(b: Ball?) {\n  if b == none { return }\n  b.vx = 1\n}\n"),
        [
            "D-OPTIONAL-UNCHECKED :3 b may be none here (its type is Ball?) | chain it, skipped when none: b?.vx = 1, or unwrap it: guard let b else { return }"
        ]
    );
    assert_eq!(
        unchecked(
            "proc p(b: Ball?) {\n  if none == b {\n    flag = true\n    return\n  }\n  b.vx = 1\n}\n"
        ),
        [":6 b"]
    );
}

#[test]
fn a_guard_let_unwraps_the_rest_of_the_block() {
    clean("proc p(b: Ball?) {\n  guard let b else { return }\n  b.vx = 1\n}\n");
    clean(
        "proc p(b: Ball?) {\n  guard let b else {\n    flag = true\n    return\n  }\n  b.vx = 1\n}\n",
    );
}

#[test]
fn a_guard_let_leaving_by_break_or_continue_unwraps_the_rest_of_the_loop_body() {
    clean(
        "proc p(b: Ball?) {\n  repeat 3 {\n    guard let b else { break }\n    b.vx = 1\n  }\n}\n",
    );
    clean(
        "proc p(b: Ball?) {\n  for s in shots {\n    guard let b else { continue }\n    s.vx = b.vx\n  }\n}\n",
    );
    assert_eq!(
        unchecked(
            "proc p(b: Ball?) {\n  repeat 3 {\n    if b == none { break }\n    b.vx = 1\n  }\n}\n"
        ),
        [":4 b"]
    );
}

#[test]
fn a_guard_let_leaving_by_goto_unwraps_the_rest_of_the_block() {
    clean(
        "scene Two {\n  let b = spawn Ball(pos: (8, 8))\n  guard let b else { goto Main }\n  b.vx = 2\n  yield\n}\n",
    );
    assert_eq!(
        report(
            "scene Two {\n  let b = spawn Ball(pos: (8, 8))\n  if b == none { goto Main }\n  b.vx = 2\n  yield\n}\n"
        ),
        [
            "D-OPTIONAL-UNCHECKED :4 b may be none here (spawn of Ball can fail) | unwrap it: guard let b else { goto Main }, or use spawn … else { }, or chain it, skipped when none: b?.vx = 2"
        ]
    );
}

#[test]
fn a_test_whose_branch_does_not_leave_narrows_nothing_after() {
    assert_eq!(
        unchecked("proc p(b: Ball?) {\n  if b == none { flag = true }\n  b.vx = 1\n}\n"),
        [":3 b"]
    );
}

#[test]
fn leaving_when_the_reference_exists_leaves_it_none_after() {
    assert_eq!(
        unchecked("proc p(b: Ball?) {\n  if b != none { return }\n  b.vx = 1\n}\n"),
        [":3 b"]
    );
}

#[test]
fn a_negated_test_no_longer_narrows() {
    assert_eq!(
        unchecked("proc p(b: Ball?) {\n  if !(b != none) { return }\n  b.vx = 1\n}\n"),
        [":3 b"]
    );
}

// ---- (2) an else that leaves -----------------------------------------------

#[test]
fn an_else_that_leaves_no_longer_narrows_what_follows() {
    assert_eq!(
        unchecked(
            "proc p(b: Ball?) {\n  if b != none {\n    flag = true\n  } else {\n    return\n  }\n  b.vx = 1\n}\n"
        ),
        [":7 b"]
    );
}

#[test]
fn an_if_let_whose_else_leaves_unwraps_nothing_after() {
    // `if let b` unwraps within its block only; `guard let` is the form
    // that unwraps what follows.
    assert_eq!(
        unchecked(
            "proc p(b: Ball?) {\n  if let b {\n    flag = true\n  } else {\n    return\n  }\n  b.vx = 1\n}\n"
        ),
        [":7 b"]
    );
}

#[test]
fn an_else_if_path_that_falls_through_keeps_it_unnarrowed() {
    assert_eq!(
        unchecked(
            "proc p(b: Ball?, c: Ball?) {\n  if let b {\n    b.vx = 1\n  } else if let c {\n    c.vx = 1\n  } else {\n    return\n  }\n  b.vx = 1\n}\n"
        ),
        [":9 b"]
    );
}

#[test]
fn an_else_that_falls_through_narrows_nothing_after() {
    assert_eq!(
        unchecked(
            "proc p(b: Ball?) {\n  if let b {\n    b.vx = 1\n  } else {\n    flag = true\n  }\n  b.vx = 2\n}\n"
        ),
        [":7 b"]
    );
}

// ---- (3) while, wait until, a handler's when --------------------------------

#[test]
fn a_while_test_no_longer_narrows_its_body() {
    assert_eq!(
        unchecked(
            "proc p(b: Ball?, c: Ball?) {\n  var d: Ball? = b\n  while d != none max 4 {\n    d.vx = 1\n    d = c\n  }\n}\n"
        ),
        [":4 d"]
    );
}

#[test]
fn a_while_that_exits_when_none_is_ruled_out_no_longer_narrows_after() {
    assert_eq!(
        unchecked("task t(b: Ball?) {\n  while b == none {\n    wait 1\n  }\n  b.vx = 1\n}\n"),
        [":5 b"]
    );
}

#[test]
fn an_unwrapping_from_before_a_loop_holds_in_a_body_that_keeps_it() {
    clean(
        "proc p(b: Ball?) {\n  guard let b else { return }\n  repeat 3 {\n    b.vx = 1\n  }\n  b.vx = 2\n}\n",
    );
}

/// The body's assignment ends the unwrapping, so the second iteration
/// enters with `d` unwrapped no more.
/// An unwrapped name assigned late in a loop's body is refused there
/// (rulings ▸ Seventy-eighth round 1), and the loop's top keeps it
/// unwrapped: one mistake, one error. A `var` assigned so still ends a
/// narrowing at the top ([`an_assignment_of_a_var_late_in_a_loop_body_unnarrows_its_top`]).
#[test]
fn an_unwrapped_name_assigned_late_in_a_loop_body_is_refused_alone() {
    assert_eq!(
        unchecked_after_a_write(
            "proc p(b: Ball?, c: Ball?) {\n  var d: Ball? = b\n  guard let d else { return }\n  repeat 3 {\n    d.vx = 1\n    d = c\n  }\n}\n"
        ),
        Vec::<String>::new()
    );
}

/// `d` is a plain `Ball`, the narrowed value's type (review rv67a F8),
/// so the optional `c` assigned to it is refused; until the cut-over (leaf
/// kVipam) `d` was a `Ball?` whose narrowing the assignment ended at the
/// loop's top (`:5 d`).
#[test]
fn an_assignment_of_a_var_late_in_a_loop_body_unnarrows_its_top() {
    assert_eq!(
        unchecked(
            "proc p(b: Ball?, c: Ball?) {\n  if let b {\n    var d = b\n    repeat 3 {\n      d.vx = 1\n      d = c\n    }\n  }\n}\n"
        ),
        [":6 c"]
    );
}

/// `kb` makes Ball a kind a wait can kill (question 282).
#[test]
fn a_wait_late_in_a_loop_body_unnarrows_its_top() {
    assert_eq!(
        unchecked(
            "task t(b: Ball?) {\n  guard let b else { return }\n  loop {\n    b.vx = 1\n    wait 1\n  }\n}\nproc kb(b: Ball) { kill b }\n"
        ),
        [":4 b"]
    );
}

#[test]
fn wait_until_no_longer_narrows_what_follows() {
    assert_eq!(
        unchecked("task t(b: Ball?) {\n  wait until b != none\n  b.vx = 1\n}\n"),
        [":3 b"]
    );
}

#[test]
fn a_handlers_when_no_longer_narrows_its_body() {
    assert_eq!(
        unchecked(
            "actor Seeker 8x8 {\n  on Found(b) when b != none {\n    b.vx = 1\n  }\n  yield\n}\nproc e(x: Ball?) {\n  emit Found(x)\n}\nevent Found(b: Ball?)\n"
        ),
        [":3 b"]
    );
    assert_eq!(
        unchecked(
            "actor Seeker 8x8 {\n  on Found(b) {\n    b.vx = 1\n  }\n  yield\n}\nproc e(x: Ball?) {\n  emit Found(x)\n}\nevent Found(b: Ball?)\n"
        ),
        [":3 b"]
    );
    clean(
        "actor Seeker 8x8 {\n  on Found(b) {\n    if let b {\n      b.vx = 1\n    }\n  }\n  yield\n}\nproc e(x: Ball?) {\n  emit Found(x)\n}\nevent Found(b: Ball?)\n",
    );
}

// ---- (4) || -----------------------------------------------------------------

#[test]
fn an_or_no_longer_narrows_its_right_operand() {
    assert_eq!(
        unchecked(
            "proc p(b: Ball?) {\n  if b == none || b.vx > 0 {\n    flag = true\n  }\n  let k = b == none || b.vx == 0\n}\n"
        ),
        [":2 b", ":5 b"]
    );
    assert_eq!(
        unchecked("proc p(b: Ball?) {\n  flag = b != none || b.vx > 0\n}\n"),
        [":2 b"]
    );
}

// ---- (5) assignments and initializers ---------------------------------------
//
// Rulings ▸ Seventy-sixth round 1: an assignment or an initializer of a
// value known to exist no longer narrows a declared optional; it still
// ends an unwrapping.

#[test]
fn an_assignment_of_a_reference_no_longer_narrows() {
    assert_eq!(
        unchecked("proc p(s: Ball) {\n  var t: Ball? = none\n  t = s\n  t.vx = 1\n}\n"),
        [":4 t"]
    );
}

#[test]
fn an_assignment_of_a_tested_name_no_longer_narrows() {
    assert_eq!(
        unchecked(
            "proc p(c: Ball?) {\n  var t: Ball? = none\n  if c != none {\n    t = c\n  }\n  if c == none { return }\n  t = c\n  t.vx = 1\n}\n"
        ),
        [":8 t"]
    );
}

/// Rulings ▸ Seventy-eighth round 1: an unwrapped name is a `let`, so
/// assigning it is D-LET-REASSIGNED, and ends no unwrapping (today's
/// checker ended it, and the later use was a second error).
#[test]
fn assigning_an_unwrapped_name_is_refused_and_ends_nothing() {
    assert_eq!(
        unchecked_after_a_write(
            "proc p(s: Ball, c: Ball?) {\n  var t: Ball? = s\n  guard let t else { return }\n  t.vx = 1\n  t = c\n  t.vx = 2\n}\n"
        ),
        Vec::<String>::new()
    );
}

#[test]
fn lending_an_unwrapped_name_to_an_inout_is_refused_and_ends_nothing() {
    assert_eq!(
        unchecked_after_a_write(
            "proc q(inout t: Ball?) { }\nproc p(s: Ball) {\n  var t: Ball? = s\n  guard let t else { return }\n  q(&t)\n  t.vx = 1\n}\n"
        ),
        Vec::<String>::new()
    );
}

/// A `var` a narrowed value initialized is no `let`, and its type is the
/// value's, a plain `Ball` (review rv67a F8; the cut-over, leaf kVipam):
/// assigning it an optional is refused at that optional, where it ended
/// a narrowing of a `Ball?` and refused the read after.
#[test]
fn an_assignment_of_a_var_ends_its_narrowing() {
    assert_eq!(
        unchecked(
            "proc p(c: Ball?, e: Ball?) {\n  if let c {\n    var t = c\n    t.vx = 1\n    t = e\n    t.vx = 2\n  }\n}\n"
        ),
        [":5 e"]
    );
}

/// Rulings ▸ Forty-eighth round 23 narrowed a declared optional
/// initialized from a value known to exist; Seventy-sixth round 1 withdrew
/// it.
#[test]
fn an_initializer_known_to_exist_no_longer_narrows_the_declared_optional() {
    assert_eq!(
        unchecked("proc p(s: Ball) {\n  var b: Ball? = s\n  b.vx = 1\n}\n"),
        [":3 b"]
    );
    assert_eq!(
        unchecked(
            "proc p(c: Ball?) {\n  if c != none {\n    var b: Ball? = c\n    b.vx = 1\n  }\n}\n"
        ),
        [":4 b"]
    );
    // A binder of `if let` is a plain reference, and so is a `let` of it.
    clean("proc p(c: Ball?) {\n  if let c {\n    let b = c\n    b.vx = 1\n  }\n}\n");
    assert_eq!(
        unchecked("proc p(c: Ball?) {\n  var b: Ball? = c\n  b.vx = 1\n}\n"),
        [":3 b"]
    );
}

// ---- (6) a wait ends every unwrapping of a kind some kill can kill -----------
//
// Each body below kills a Ball (`kb`, after the code under test): since
// leaf `RZoSi3` (question 282) a wait keeps the unwrapping of a kind
// nothing kills (round49_flow.rs).

/// The remedy leads with `if let b` since leaf `VFAGKn` (rulings ▸
/// Forty-eighth round 22); it led with `if b != none` and a new name.
#[test]
fn a_wait_ends_an_unwrapping() {
    let got = report(
        "task t(b: Ball?) {\n  if let b {\n    wait 1\n    b.vx = 1\n  }\n}\nproc kb(b: Ball) { kill b }\n",
    );
    assert_eq!(
        got,
        [
            "D-OPTIONAL-UNCHECKED :4 b may be none here (checked before wait 1 (:14)) | check it again after the wait: if let b { … }, or guard let b else { … }"
        ]
    );
}

#[test]
fn an_await_of_a_task_that_waits_ends_an_unwrapping() {
    assert_eq!(
        unchecked(
            "task w() { wait 1 }\ntask t(b: Ball?) {\n  guard let b else { return }\n  await w()\n  b.vx = 1\n}\nproc kb(b: Ball) { kill b }\n"
        ),
        [":5 b"]
    );
}

#[test]
fn a_call_that_cannot_wait_keeps_an_unwrapping() {
    clean(
        "proc n() { }\ntask t(b: Ball?) {\n  wait 1\n  guard let b else { return }\n  n()\n  b.vx = 1\n}\n",
    );
}

/// `text` in a variable font waits (04 §7 ▸ Fonts in text); in a fixed
/// font it does not.
#[test]
fn a_waiting_text_ends_an_unwrapping_and_a_fixed_one_does_not() {
    let fonts = "font talk variable from \"assets/fonts/talk.yaff\"\nfont plain fixed from \"assets/fonts/plain.yaff\"\n";
    assert_eq!(
        unchecked(&format!(
            "{fonts}task t(b: Ball?) {{\n  guard let b else {{ return }}\n  text \"hi\" at (0, 0) font plain\n  b.vx = 1\n  text \"hi\" at (0, 0) font talk\n  b.vx = 2\n}}\nproc kb(b: Ball) {{ kill b }}\n"
        )),
        [":8 b"]
    );
}

#[test]
fn a_wait_until_ends_an_unwrapping() {
    assert_eq!(
        unchecked(
            "task t(b: Ball?) {\n  guard let b else { return }\n  wait until flag\n  b.vx = 1\n}\nproc kb(b: Ball) { kill b }\n"
        ),
        [":4 b"]
    );
}

#[test]
fn a_place_written_after_its_values_await_is_past_the_wait() {
    assert_eq!(
        unchecked(
            "task w() -> i8 {\n  wait 1\n  return 1\n}\ntask t(b: Ball?) {\n  guard let b else { return }\n  b.vx = await w()\n}\nproc kb(b: Ball) { kill b }\n"
        ),
        [":7 b"]
    );
}

/// One mistake, one report: a reference bound by `if let s = b` and held
/// across a wait is D-REF-ACROSS-WAIT's; an unwrapped optional is this
/// rule's.
#[test]
fn a_wait_reports_once_beside_ref_across_wait() {
    let kills = "proc k(b: Ball) {\n  kill b\n}\n";
    let bound = report(&format!(
        "{kills}task t(b: Ball?) {{\n  if let s = b {{\n    wait 1\n    s.vx = 1\n  }}\n}}\n"
    ));
    assert_eq!(bound.len(), 1, "{bound:#?}");
    assert!(bound[0].starts_with("D-REF-ACROSS-WAIT"), "{bound:#?}");
    let narrowed = report(&format!(
        "{kills}task t(b: Ball?) {{\n  if let b {{\n    wait 1\n    b.vx = 1\n  }}\n}}\n"
    ));
    assert_eq!(narrowed.len(), 1, "{narrowed:#?}");
    assert!(
        narrowed[0].starts_with("D-OPTIONAL-UNCHECKED"),
        "{narrowed:#?}"
    );
}

// ---- (7) fields and vars ------------------------------------------------------

const SEEKER: &str = "actor Seeker 8x8 {
  target: Ball? = none
  every frame {
";

#[test]
fn a_field_of_an_optional_type_is_judged() {
    let got = report(&format!("{SEEKER}    target.vx = 1\n  }}\n  yield\n}}\n"));
    assert_eq!(
        got,
        [
            "D-OPTIONAL-UNCHECKED :4 target may be none here (its type is Ball?) | bind it to a local first, since anything may write a field between statements: if let t = target { … }"
        ]
    );
}

#[test]
fn a_field_tested_in_its_own_statement_is_judged() {
    assert_eq!(
        unchecked(&format!(
            "{SEEKER}    if target != none && target.vx > 0 {{\n      flag = true\n    }}\n    if let t = target {{\n      t.vx = 1\n    }}\n  }}\n  yield\n}}\n"
        )),
        [":4 target"]
    );
}

#[test]
fn a_field_is_not_narrowed_across_statements() {
    assert_eq!(
        unchecked(&format!(
            "{SEEKER}    if target != none {{\n      target.vx = 1\n    }}\n    if self.target == none {{ return }}\n    self.target.vx = 2\n  }}\n  yield\n}}\n"
        )),
        [":5 target", ":8 self.target"]
    );
}

#[test]
fn a_global_var_of_an_optional_type_is_judged() {
    assert_eq!(
        unchecked("var hero: Ball? = none\nproc p() {\n  hero.vx = 1\n}\n"),
        [":3 hero"]
    );
}

// ---- (8) a match arm's binder -----------------------------------------------

/// A `none =>` arm is refused (rulings ▸ Sixty-first round 1; 03 Revision
/// 104): this test narrowed by `match b { none => { return } k => … }`, and
/// `guard let` is the one way to write it now.
#[test]
fn a_binder_after_a_guard_let_is_the_reference() {
    clean("proc p(b: Ball?) {\n  guard let b else { return }\n  b.vx = 1\n}\n");
}

#[test]
fn a_binder_with_no_none_arm_before_it_may_be_none() {
    assert_eq!(
        unchecked("proc p(b: Ball?) {\n  match b {\n    k => { k.vx = 1 }\n  }\n}\n"),
        [":3 k"]
    );
}

/// Written with a `none =>` arm that fell through until rulings ▸
/// Sixty-first round 1 refused the arm; `if let … else` is its form now.
#[test]
fn after_an_if_let_whose_else_falls_through_the_name_is_unnarrowed() {
    assert_eq!(
        unchecked(
            "proc p(b: Ball?) {\n  if let b { b.vx = 1 } else { flag = true }\n  b.vx = 1\n}\n"
        ),
        [":3 b"]
    );
}

// ---- tests that do not narrow ---------------------------------------------------

/// A call's argument or a comparison with another reference does not rule
/// out none: an access under it is judged.
#[test]
fn a_call_or_a_comparison_with_a_reference_does_not_narrow() {
    assert_eq!(
        unchecked(
            "fn ok(b: Ball?) -> bool {\n  return true\n}\nproc p(b: Ball?, c: Ball?) {\n  if ok(b) { b.vx = 1 }\n  if b == c { b.vx = 2 }\n}\n"
        ),
        [":5 b", ":6 b"]
    );
}

/// `b.alive` is false for none, as `K.alive` guards a single kind (03 ▸
/// Single kinds); it narrowed as `b != none` did (question 280) until
/// rulings ▸ Seventy-sixth round 1.
#[test]
fn alive_no_longer_narrows() {
    assert_eq!(
        unchecked(
            "proc p(b: Ball?) {\n  if b.alive { b.vx = 1 }\n  if !b.alive { return }\n  b.vx = 2\n}\n"
        ),
        [":2 b", ":4 b"]
    );
}

/// The fastest of three checks of `src`.
fn time(src: &str) -> std::time::Duration {
    let parses = [ldh_syntax::check("t.ldh", src)];
    assert!(parses[0].errors().is_empty(), "{:?}", parses[0].errors());
    (0..3)
        .map(|_| {
            let t = std::time::Instant::now();
            let _ = ldh_check::check(&parses);
            t.elapsed()
        })
        .min()
        .expect("three runs")
}

/// Every guard adds an unwrapping that holds to the end of the body,
/// so each later `if` starts from all of them: the state an `if` copies
/// must not make the walk quadratic.
#[test]
#[ignore = "pre-release: a timing bound, which needs a quiet core"]
fn prerelease_timing_many_early_exits_then_ifs_are_linear() {
    let mk = |n: usize| {
        let mut s = String::new();
        s.push_str("proc p() {\n");
        for k in 0..n {
            s.push_str(&format!(
                "  let b{k} = spawn Shot(pos: (8, 8))\n  guard let b{k} else {{ return }}\n  if flag {{\n    b{k}.vx = 1\n  }}\n"
            ));
        }
        s.push_str("}\n");
        s
    };
    let (small, large) = (mk(200), mk(800));
    assert_eq!(report(&small), Vec::<String>::new());
    let (a, b) = (
        time(&format!("{DECLS}{small}")),
        time(&format!("{DECLS}{large}")),
    );
    let a = a.max(std::time::Duration::from_millis(2));
    assert!(b.as_secs_f64() <= a.as_secs_f64() * 8.0, "{a:?} then {b:?}");
}
