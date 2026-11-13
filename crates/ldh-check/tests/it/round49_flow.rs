//! Leaf `RZoSi3`, rulings ▸ Forty-ninth round 8 and 9: a trail's own
//! `kill self` (or a bare `kill`) leaves, for flow typing and for
//! D-ELSE-MUST-LEAVE, while a `kill` of another actor does not (question
//! 281); a wait ends the narrowing of a killable kind only, as
//! D-REF-ACROSS-WAIT judges (question 282).

/// Ball is a kind nothing kills unless a body adds `KILLS`; Shot is
/// pooled; Main is the scene (lines 1 to 11).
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

/// A `kill` of a Ball, which makes Ball a killable kind (one line).
const KILLS: &str = "proc k(b: Ball) { kill b }\n";

/// Each diagnostic as `CODE :line message`, its line counted within `body`.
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
                "{} :{} {}",
                d.code.name(),
                d.primary.line - DECL_LINES,
                d.message
            )
        })
        .collect()
}

fn clean(body: &str) {
    assert_eq!(report(body), Vec::<String>::new(), "{body}");
}

fn codes(body: &str) -> Vec<String> {
    report(body)
        .into_iter()
        .map(|d| d.split(' ').take(2).collect::<Vec<_>>().join(" "))
        .collect()
}

// ---- question 281: kill self leaves ---------------------------------------------

#[test]
fn a_kill_of_self_narrows_what_follows() {
    clean(
        "actor Hunter 8x8 {\n  let s = spawn Shot(pos: (0, 0))\n  guard let s else { kill self }\n  s.vx = 1\n  yield\n}\n",
    );
}

#[test]
fn a_bare_kill_narrows_what_follows() {
    clean(
        "actor Hunter 8x8 {\n  let s = spawn Shot(pos: (0, 0))\n  guard let s else { kill }\n  s.vx = 1\n  yield\n}\n",
    );
}

#[test]
fn a_kill_of_another_actor_does_not_leave() {
    assert_eq!(
        codes(
            "actor Hunter 8x8 {\n  let s = spawn Shot(pos: (0, 0))\n  let b = spawn Ball(pos: (0, 0))\n  guard let b else { return }\n  if s == none { kill b }\n  s.vx = 1\n  yield\n}\n"
        ),
        ["D-OPTIONAL-UNCHECKED :6"]
    );
}

#[test]
fn a_guard_else_that_kills_self_leaves() {
    clean(
        "actor Hunter 8x8 {\n  let s = spawn Shot(pos: (0, 0))\n  guard let t = s else { kill self }\n  t.vx = 1\n  yield\n}\n",
    );
    clean(
        "actor Hunter 8x8 {\n  let s = spawn Shot(pos: (0, 0))\n  let t = s else {\n    flag = true\n    kill\n  }\n  t.vx = 1\n  yield\n}\n",
    );
}

#[test]
fn a_guard_else_that_kills_another_actor_must_still_leave() {
    assert_eq!(
        codes(
            "actor Hunter 8x8 {\n  let s = spawn Shot(pos: (0, 0))\n  let b = spawn Ball(pos: (0, 0))\n  guard let t = s, let c = b else { kill shots[0] }\n  t.vx = 1\n  yield\n}\n"
        ),
        // `shots[0]` may be none, and since rulings ▸ Seventy-third round
        // 6 killing it unnarrowed is refused too; the else still does not
        // leave.
        ["D-ELSE-MUST-LEAVE :4", "D-OPTIONAL-UNCHECKED :4"]
    );
}

#[test]
fn a_race_branch_that_kills_self_leaves_only_that_branch() {
    // The race may end by the other branch, so the paths meet.
    assert_eq!(
        codes(
            "actor Hunter 8x8 {\n  let s = spawn Shot(pos: (0, 0))\n  race {\n    guard let s else { kill self }\n    s.vx = 1\n  } with {\n    yield\n  }\n  s.vx = 2\n  yield\n}\n"
        ),
        ["D-OPTIONAL-UNCHECKED :9"]
    );
}

// ---- question 282: a wait ends a killable kind's narrowing only ------------------

#[test]
fn a_wait_keeps_the_narrowing_of_a_kind_nothing_kills() {
    clean("task t(b: Ball?) {\n  guard let b else { return }\n  wait 1\n  b.vx = 1\n}\n");
    clean("task t(b: Ball?) {\n  if let b {\n    yield\n    b.vx = 1\n  }\n}\n");
}

#[test]
fn a_wait_ends_the_narrowing_of_a_killable_kind() {
    assert_eq!(
        codes(&format!(
            "{KILLS}task t(b: Ball?) {{\n  if b == none {{ return }}\n  wait 1\n  b.vx = 1\n}}\n"
        )),
        ["D-OPTIONAL-UNCHECKED :5"]
    );
}

#[test]
fn a_race_a_par_and_an_await_keep_the_narrowing_of_a_kind_nothing_kills() {
    clean(
        "task t(b: Ball?) {\n  guard let b else { return }\n  race {\n    wait 1\n  } with {\n    wait 2\n  }\n  b.vx = 1\n}\n",
    );
    clean(
        "task t(b: Ball?) {\n  guard let b else { return }\n  par {\n    wait 1\n  } with {\n    wait 2\n  }\n  b.vx = 1\n}\n",
    );
    clean(
        "task w() { wait 1 }\ntask t(b: Ball?) {\n  guard let b else { return }\n  await w()\n  b.vx = 1\n}\n",
    );
}

#[test]
fn a_race_and_an_await_end_the_narrowing_of_a_killable_kind() {
    assert_eq!(
        codes(&format!(
            "{KILLS}task t(b: Ball?) {{\n  if b == none {{ return }}\n  race {{\n    wait 1\n  }} with {{\n    wait 2\n  }}\n  b.vx = 1\n}}\n"
        )),
        ["D-OPTIONAL-UNCHECKED :9"]
    );
    assert_eq!(
        codes(&format!(
            "{KILLS}task w() {{ wait 1 }}\ntask t(b: Ball?) {{\n  if b == none {{ return }}\n  await w()\n  b.vx = 1\n}}\n"
        )),
        ["D-OPTIONAL-UNCHECKED :6"]
    );
}

#[test]
fn a_loop_whose_body_waits_keeps_a_kind_nothing_kills_narrowed_at_its_top() {
    clean(
        "task t(b: Ball?) {\n  guard let b else { return }\n  loop {\n    b.vx = 1\n    wait 1\n  }\n}\n",
    );
}

#[test]
/// An initializer known to exist narrowed a declared optional until
/// rulings ▸ Seventy-sixth round 1; a local bound to an unwrapped name is
/// a plain reference, and keeps a kind nothing kills across a wait.
fn a_local_bound_to_an_unwrapped_name_keeps_a_kind_nothing_kills() {
    clean(
        "task t(c: Ball?) {\n  guard let c else { return }\n  let b = c\n  wait 1\n  b.vx = 1\n}\n",
    );
    assert_eq!(
        codes("task t(c: Ball) {\n  var b: Ball? = c\n  wait 1\n  b.vx = 1\n}\n"),
        ["D-OPTIONAL-UNCHECKED :4"]
    );
}

/// This narrowed by a `match` with a `none =>` arm, which rulings ▸
/// Sixty-first round 1 refuses; `guard let` is the form now.
#[test]
fn a_guard_let_keeps_a_kind_nothing_kills() {
    clean("task t(b: Ball?) {\n  guard let b else { return }\n  wait 1\n  b.vx = 1\n}\n");
}

/// A protocol-typed reference is killable when any kind conforming to it
/// is (refwait.rs ▸ killable).
#[test]
fn a_protocol_reference_is_killable_when_a_conforming_kind_is() {
    let decls = "protocol Mover { vx: i8 }\nactor Fly: Mover 8x8 {\n  vx: i8 = 0\n}\n";
    clean(&format!(
        "{decls}task t(m: Mover?) {{\n  guard let m else {{ return }}\n  wait 1\n  m.vx = 1\n}}\n"
    ));
    assert_eq!(
        codes(&format!(
            "{decls}proc k(f: Fly) {{ kill f }}\ntask t(m: Mover?) {{\n  guard let m else {{ return }}\n  wait 1\n  m.vx = 1\n}}\n"
        )),
        ["D-OPTIONAL-UNCHECKED :9"]
    );
}

/// The narrowing a wait keeps is a narrowing: a recheck there is
/// D-NEVER-NONE, as it is for a plain Ball held across a wait that cannot
/// kill it (optional_never.rs).
#[test]
fn a_recheck_after_a_wait_that_cannot_kill_is_never_none() {
    assert_eq!(
        codes(
            "task t(b: Ball?) {\n  guard let b else { return }\n  wait 1\n  if let b {\n    b.vx = 1\n  }\n}\n"
        ),
        ["D-NEVER-NONE :4"]
    );
}

// ---- question 311: a none arm on a value known to exist -------------------------

/// Each diagnostic as `CODE :line:col message | remedy`.
fn full(body: &str) -> Vec<String> {
    let src = format!("{DECLS}{body}");
    let parse = ldh_syntax::check("t.ldh", &src);
    assert!(parse.errors().is_empty(), "{src}\n{:?}", parse.errors());
    let parses = [parse];
    ldh_check::check(&parses)
        .diagnostics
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

/// This unwrapped by a `none =>` arm, which rulings ▸ Sixty-first round 1
/// refuses on any optional; the `if let` that replaces it is judged so.
#[test]
fn an_unwrap_of_a_narrowed_local_always_holds() {
    assert_eq!(
        full("proc p(b: Ball?) {\n  guard let b else { return }\n  if let b { b.vx = 1 }\n}\n"),
        [
            "D-NEVER-NONE :3:6 b cannot be none here (already checked), so let b always holds | drop let b; b is already known to exist"
        ]
    );
}

#[test]
fn a_none_arm_on_a_reference_never_matches() {
    assert_eq!(
        full(
            "proc p(b: Ball) {\n  match b {\n    none => { flag = true }\n    k => { k.vx = 1 }\n  }\n}\n"
        ),
        [
            "D-NEVER-NONE :3:5 b cannot be none here (its type is Ball), so none => never matches | drop the none arm"
        ]
    );
}

/// Each case unwrapped by a `none =>` arm until rulings ▸ Sixty-first round
/// 1 refused it; `if let` is the form now, and legal wherever the value may
/// be none.
#[test]
fn an_unwrap_where_the_value_may_be_none_is_legal() {
    // Never narrowed.
    clean("proc p(b: Ball?) {\n  if let b { b.vx = 1 }\n}\n");
    // After a wait that can kill it.
    clean(&format!(
        "{KILLS}task t(b: Ball?) {{\n  if b == none {{ return }}\n  wait 1\n  if let b {{ b.vx = 1 }}\n}}\n"
    ));
    // After an assignment of a value that may be none.
    clean(
        "fn maybe() -> Ball? {\n  return none\n}\nproc p(c: Ball) {\n  var b: Ball? = c\n  b = maybe()\n  if let b { b.vx = 1 }\n}\n",
    );
    // At a loop's top, where the body reassigns.
    clean(
        "fn maybe() -> Ball? {\n  return none\n}\nproc p(c: Ball) {\n  var b: Ball? = c\n  repeat 3 {\n    if let b { b.vx = 1 }\n    b = maybe()\n  }\n}\n",
    );
    // Narrowed on one branch only.
    clean(
        "proc p(b: Ball?) {\n  if flag {\n    if b == none { return }\n  }\n  if let b { b.vx = 1 }\n}\n",
    );
}

/// As above: a `none =>` arm until rulings ▸ Sixty-first round 1.
#[test]
fn an_unwrap_after_a_wait_that_cannot_kill_always_holds() {
    assert_eq!(
        codes(
            "task t(b: Ball?) {\n  guard let b else { return }\n  wait 1\n  if let b { b.vx = 1 }\n}\n"
        ),
        ["D-NEVER-NONE :4"]
    );
}
