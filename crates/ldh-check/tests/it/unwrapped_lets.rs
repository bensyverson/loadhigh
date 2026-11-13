//! Rulings ▸ Seventy-eighth round 1 and 2 (leaf `1c0mJc`), in both
//! checkers: a name `if let` or `guard let` unwrapped is a `let`, and a
//! named optional passed or stored where a plain reference is expected is
//! D-OPTIONAL-UNCHECKED.

use super::rv66b_fixes::{both, both_say};

// ---- 1: an unwrapped name is a `let` ------------------------------------

const IF_LET_Q: &str = "D-LET-REASSIGNED q is a let constant; this assigns it | assign q outside the block, or bind a new name: if let t = q { … }";
const GUARD_Q: &str = "D-LET-REASSIGNED q is a let constant; this assigns it | assign q before the guard, or bind a new name: guard let t = q else { … }";

#[test]
fn assigning_a_name_if_let_unwrapped_is_let_reassigned() {
    both(
        "proc a(c: Ball?, d: Ball) {\n  var q: Ball? = c\n  if let q {\n    q = d\n  }\n}\n",
        &[IF_LET_Q],
    );
    both(
        "proc a(c: Ball?, d: Ball, f: bool) {\n  var q: Ball? = c\n  if f {\n    n = 1\n  } else if let q {\n    if f {\n      q = d\n    }\n  }\n}\n",
        &[IF_LET_Q],
    );
    both(
        "proc a(c: Ball?, e: Ball?, d: Ball) {\n  var q: Ball? = c\n  if let e, let q {\n    q = d\n  }\n}\n",
        &[IF_LET_Q],
    );
}

#[test]
fn assigning_a_name_guard_let_unwrapped_is_let_reassigned() {
    both(
        "proc a(c: Ball?, d: Ball) {\n  var q: Ball? = c\n  guard let q else { return }\n  q = d\n}\n",
        &[GUARD_Q],
    );
    both(
        "proc a(c: Ball?, d: Ball) {\n  var q: Ball? = c\n  guard let q else { return }\n  repeat 2 {\n    q = d\n  }\n}\n",
        &[GUARD_Q],
    );
}

/// A parameter unwrapped is the `let`, whatever the parameter was: the
/// write is D-LET-REASSIGNED, not D-PARAM-READONLY.
#[test]
fn assigning_an_unwrapped_parameter_is_let_reassigned() {
    both(
        "proc a(q: Ball?, d: Ball) {\n  if let q {\n    q = d\n  }\n}\n",
        &[IF_LET_Q],
    );
    both(
        "proc a(inout q: Ball?, d: Ball) {\n  if let q {\n    q = d\n  }\n}\n",
        &[IF_LET_Q],
    );
}

#[test]
fn lending_an_unwrapped_name_to_an_inout_is_let_reassigned() {
    both(
        "proc bump(inout b: Ball?) {\n  b = none\n}\nproc a(c: Ball?) {\n  var q: Ball? = c\n  if let q {\n    bump(&q)\n  }\n}\n",
        &[IF_LET_Q],
    );
}

/// The `let` is the scope's, not the flow's: a wait that ends the
/// unwrapping leaves the name a `let`.
#[test]
fn an_unwrapped_name_stays_a_let_after_a_wait() {
    let (today, elab) = both_say(
        "task a(c: Ball?, d: Ball) {\n  var q: Ball? = c\n  if let q {\n    wait 1\n    q = d\n  }\n}\nproc z(x: Ball) {\n  kill x\n}\n",
    );
    // `d` held across the wait is D-REF-ACROSS-WAIT, the effects pass's.
    let lets = |v: Vec<String>| -> Vec<String> {
        v.into_iter().filter(|d| d.starts_with("D-LET")).collect()
    };
    assert_eq!(lets(today), [IF_LET_Q]);
    assert_eq!(lets(elab), [IF_LET_Q]);
}

/// The binder the remedy names is fresh in the item: `t`, or `s` for a
/// name `t`, numbered where the item uses it.
#[test]
fn the_remedy_binds_a_fresh_name() {
    both(
        "proc a(t: Ball?, d: Ball) {\n  var s: Ball? = t\n  if let t {\n    t = d\n  }\n}\n",
        &[
            "D-LET-REASSIGNED t is a let constant; this assigns it | assign t outside the block, or bind a new name: if let s2 = t { … }",
        ],
    );
}

#[test]
fn reading_and_writing_through_an_unwrapped_name_stay_legal() {
    both(
        "proc a(c: Ball?, d: Ball) {\n  var q: Ball? = c\n  if let q {\n    q.hp -= 1\n    let e = q\n    n = e.hp\n  }\n  q = d\n}\n",
        &[],
    );
    both(
        "proc a(c: Ball?, d: Ball) {\n  var q: Ball? = c\n  guard let q else { return }\n  q.mate = d\n  n = q.hp\n}\n",
        &[],
    );
}

/// Where the name is not unwrapped it is the `var` it was: an `else`,
/// after the `if`, a guard's own `else`, and a local declared inside.
#[test]
fn where_the_name_is_not_unwrapped_it_may_be_assigned() {
    both(
        "proc a(c: Ball?, d: Ball) {\n  var q: Ball? = c\n  if let q {\n    n = 1\n  } else {\n    q = d\n  }\n  q = d\n}\n",
        &[],
    );
    both(
        "proc a(c: Ball?, d: Ball) {\n  var q: Ball? = c\n  guard let q else {\n    q = d\n    return\n  }\n  n = q.hp\n}\n",
        &[],
    );
    both(
        "proc a(c: Ball?, d: Ball) {\n  var q: Ball? = c\n  if n > 1 {\n    guard let q else { return }\n    n = q.hp\n  }\n  q = d\n}\n",
        &[],
    );
}

// ---- 2: a named optional where a plain reference is expected -------------

const HURT: &str = "proc hurt(b: Ball) {\n  b.hp -= 1\n}\n";

fn hurting(body: &str) -> String {
    format!("{HURT}{body}")
}

#[test]
fn passing_a_named_optional_is_unchecked() {
    both(
        &hurting("proc a(c: Ball?) {\n  hurt(c)\n}\n"),
        &[
            "D-OPTIONAL-UNCHECKED c may be none here (its type is Ball?) | unwrap it: if let c { hurt(c) }",
        ],
    );
    both(
        &hurting("proc a(c: Ball?) {\n  hurt((c))\n}\n"),
        &[
            "D-OPTIONAL-UNCHECKED c may be none here (its type is Ball?) | unwrap it: if let c { hurt((c)) }",
        ],
    );
    // A protocol parameter, the root `Actor` included.
    both(
        "proc any(a: Actor) {\n  n = 1\n}\nproc b(c: Ball?) {\n  any(c)\n}\n",
        &[
            "D-OPTIONAL-UNCHECKED c may be none here (its type is Ball?) | unwrap it: if let c { any(c) }",
        ],
    );
}

#[test]
fn storing_a_named_optional_where_a_plain_reference_is_expected_is_unchecked() {
    both(
        "proc a(c: Ball?) {\n  var k: Ball = c\n}\n",
        &[
            "D-OPTIONAL-UNCHECKED c may be none here (its type is Ball?) | unwrap it: if let c { … }, or guard let c else { … }",
        ],
    );
    both(
        "proc a(c: Ball?, d: Ball) {\n  var k: Ball = d\n  k = c\n}\n",
        &[
            "D-OPTIONAL-UNCHECKED c may be none here (its type is Ball?) | unwrap it: if let c { k = c }",
        ],
    );
    both(
        "fn f(c: Ball?) -> Ball {\n  return c\n}\n",
        &[
            "D-OPTIONAL-UNCHECKED c may be none here (its type is Ball?) | unwrap it: if let c { return c }",
        ],
    );
    both(
        "actor H 8x8 {\n  t: Ball? = none\n  u: Ball = Ball()\n  on tick {\n    self.u = self.t\n  }\n}\n",
        &[
            "D-OPTIONAL-UNCHECKED self.t may be none here (its type is Ball?) | bind it to a local first, since anything may write a field between statements: if let s = self.t { … }",
        ],
    );
}

#[test]
fn an_unwrapped_name_passes_clean() {
    both(
        &hurting("proc a(c: Ball?) {\n  if let c {\n    hurt(c)\n  }\n}\n"),
        &[],
    );
    both(
        &hurting("proc a(c: Ball?) {\n  guard let c else { return }\n  hurt(c)\n}\n"),
        &[],
    );
    both(
        &hurting("proc a(c: Ball?) {\n  if let k = c {\n    hurt(k)\n  }\n}\n"),
        &[],
    );
}

#[test]
fn after_an_early_exit_the_remedy_offers_guard_let() {
    both(
        &hurting("proc a(c: Ball?) {\n  if c == none {\n    return\n  }\n  hurt(c)\n}\n"),
        &[
            "D-OPTIONAL-UNCHECKED c may be none here (its type is Ball?) | unwrap it: guard let c else { return }, or if let c { hurt(c) }",
        ],
    );
}

/// Today's flow walk judges a wait's end of the unwrapping (part 12
/// Revision 37); the elaborator judges no wait.
#[test]
fn an_unwrapped_name_passed_after_a_wait_that_can_kill_it_is_unchecked() {
    let (today, _) = both_say(&hurting(
        "task a(c: Ball?) {\n  if let c {\n    wait 1\n    hurt(c)\n  }\n}\nproc z(x: Ball) {\n  kill x\n}\n",
    ));
    assert_eq!(
        today,
        [
            "D-OPTIONAL-UNCHECKED c may be none here (checked before wait 1 (:12)) | check it again after the wait: if let c { … }, or guard let c else { … }"
        ]
    );
}

/// A field through an unwrapped name, which today's typing leaves
/// Unknown (project/gotchas.md), and any other optional value: an `if`'s
/// values, a `??`, a call.
#[test]
fn every_other_optional_passed_is_unchecked_in_both() {
    both(
        &hurting("proc a(b: Ball?) {\n  if let b {\n    hurt(b.mate)\n  }\n}\n"),
        &[
            "D-OPTIONAL-UNCHECKED b.mate may be none here (its type is Ball?) | bind it to a local first, since anything may write a field between statements: if let t = b.mate { … }",
        ],
    );
    both(
        &hurting("proc a(b: Ball?) {\n  hurt(b.mate)\n}\n"),
        &[
            "D-OPTIONAL-UNCHECKED b may be none here (its type is Ball?) | unwrap it: if let b { … }, or guard let b else { … }",
        ],
    );
    both(
        &hurting(
            "proc a(c: Ball?, d: Ball?, t: bool, e: Ball) {\n  hurt(if t { c } else { e })\n  hurt(c ?? d)\n}\n",
        ),
        &[
            "D-OPTIONAL-UNCHECKED c may be none here (its type is Ball?) | unwrap it: if let c { … }, or guard let c else { … }",
            "D-OPTIONAL-UNCHECKED c ?? d may be none here (its type is Ball?) | unwrap it: if let b = c ?? d { … }",
        ],
    );
    both(
        &hurting("fn pick() -> Ball? {\n  return none\n}\nproc a() {\n  hurt(pick())\n}\n"),
        &[
            "D-OPTIONAL-UNCHECKED pick() may be none here (its type is Ball?) | unwrap it: if let b = pick() { … }",
        ],
    );
}

/// An optional of another kind than the one expected is that mismatch
/// alone.
#[test]
fn an_optional_of_another_kind_is_a_mismatch_alone() {
    let (today, elab) = both_say(
        "actor Foe 8x8 {\n  hp: u8 = 1\n}\nproc f(x: Foe) {\n  n = x.hp\n}\nproc a(c: Ball?) {\n  f(c)\n}\n",
    );
    for d in today.iter().chain(&elab) {
        assert!(d.starts_with("D-TYPE-MISMATCH"), "{d}");
    }
    assert_eq!(today.len(), 1, "{today:?}");
    assert_eq!(elab.len(), 1, "{elab:?}");
}
