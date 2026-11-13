//! Leaf `mPaBV2`: review rv26's findings in flow, beyond its probes
//! (rv26_probes.rs): the same causes through other forms, and the nearest
//! legal programs staying clean. Typing's are in rv26_types.rs.

use ldh_diag::Diagnostic;

fn checked(src: &str) -> Vec<Diagnostic> {
    let p = ldh_syntax::check("t.ldh", src);
    assert!(p.errors().is_empty(), "{src}\n{:?}", p.errors());
    ldh_check::check(&[p]).diagnostics
}

fn all(src: &str) -> Vec<String> {
    checked(src)
        .iter()
        .map(|d| format!("{}: {} :{}", d.code.name(), d.message, d.primary.line))
        .collect()
}

fn codes(src: &str) -> Vec<String> {
    checked(src)
        .iter()
        .map(|d| format!("{} :{}", d.code.name(), d.primary.line))
        .collect()
}

fn clean(src: &str) {
    assert_eq!(all(src), Vec::<String>::new(), "{src}");
}

/// Ball, Paddle, a flag, a number and four optional slots (lines 1 to 9).
const DECLS: &str = "actor Ball 8x8 {
  vx: i8 = 0
}
actor Paddle 8x8 {
  vy: i8 = 0
}
var flag: bool = false
var g: i8 = 0
var slots: Ball?[4] = [none, none, none, none]
";

fn with(body: &str) -> String {
    format!("{DECLS}{body}")
}

// ---- F10: a binder is keyed by its own declaration -------------------------

/// A binder narrowed in a block that `break`s out of a `loop` reaches the
/// loop's end; a later `for` binder of the same name is another local,
/// still unchecked. It was a `match` binder after a `none =>` arm until
/// rulings ▸ Sixty-first round 1 refused the arm; an `if let` binds it now.
#[test]
fn a_binder_narrowed_before_a_break_does_not_reach_a_later_binder() {
    let body = "task a(b: Ball?) {
  loop {
    if let x = b { break }
    wait 1
  }
  for x in slots {
    x.vx = 1
  }
}
";
    assert_eq!(codes(&with(body)), ["D-OPTIONAL-UNCHECKED :16"]);
}

/// The nearest legal program: a later binder tested before its use is
/// clean, and each binder's own narrowing still holds in its scope. The
/// first binder is an `if let`, not a `match` arm after `none =>` (rulings
/// ▸ Sixty-first round 1).
#[test]
fn a_later_binder_tested_before_use_is_clean() {
    clean(&with(
        "proc a(b: Ball?) {
  if let x = b { x.vx = 1 }
  for x in slots {
    if x != none {
      x.vx = 1
    }
  }
  for (i, x) in slots {
    guard let x else { continue }
    x.vx = 2
  }
}
",
    ));
}

// ---- F1: a wait-free path out of a block statement --------------------------

/// D-LOOP-WITHOUT-WAIT names the statement whose `else` or block the
/// path leaves by: the guard, the `let … else`, the `suspend` (a straight
/// path through a guard's `else` read "the path through the body").
#[test]
fn a_loop_without_wait_names_the_statement_a_continue_leaves() {
    let body = "fn maybe() -> Ball? {
  return none
}
task a() {
  loop {
    guard flag else { continue }
    wait 1
  }
}
task b() {
  loop {
    let s = maybe() else { continue }
    s.vx = 1
    wait 1
  }
}
task c() {
  loop {
    suspend Paddle {
      if flag { continue }
    }
    wait 1
  }
}
task d() {
  loop {
    allow tear {
      continue
    }
    wait 1
  }
}
";
    let paths: Vec<String> = all(&with(body))
        .into_iter()
        .filter_map(|d| {
            let rest = d.split_once("the path ")?.1;
            Some(rest.split_once(" reaches")?.0.to_owned())
        })
        .collect();
    assert_eq!(
        paths,
        [
            "guard flag else { … }",
            "let s = maybe() else { … }",
            "if flag { … }",
            "allow tear { … }"
        ]
    );
}

// ---- F2, F7: D-ELSE-MUST-LEAVE is the flow walk's judgment ------------------

/// A `match` of a number with no `_` arm falls through where no arm
/// matches, so its arms' `return`s do not make the `else` leave; a match
/// of an enum is exhaustive (D-MATCH-NOT-EXHAUSTIVE otherwise), so they do.
#[test]
fn an_else_ending_in_a_match_leaves_only_when_the_match_is_exhaustive() {
    let body = "enum Mode { a, b }
proc m(b: Ball?, k: Mode) {
  guard let s = b else {
    match g {
      0 => { return }
      1 => { return }
    }
  }
  s.vx = 1
}
proc e(b: Ball?, k: Mode) {
  guard let s = b else {
    match k {
      .a => { return }
      .b => { return }
    }
  }
  s.vx = 1
}
";
    assert_eq!(codes(&with(body)), ["D-ELSE-MUST-LEAVE :12"]);
}

/// A spawn's `else` runs only when the pool is full: its `return` does not
/// make an `else` leave, nor end the paths after the spawn; a `par` whose
/// branch leaves never completes.
#[test]
fn a_spawns_else_is_conditional_and_a_par_with_a_leaving_branch_leaves() {
    let body = "pool balls: Ball[2]
task a(b: Ball?) {
  guard let s = b else {
    spawn Ball in balls else { return }
  }
  s.vx = 1
  wait 1
}
task c(b: Ball?) {
  spawn Ball in balls else { return }
  b.vx = 1
  wait 1
}
task d(b: Ball?) {
  guard let s = b else {
    par {
      return
    } with {
      wait 1
    }
  }
  s.vx = 1
  wait 1
}
";
    assert_eq!(
        codes(&with(body)),
        ["D-ELSE-MUST-LEAVE :12", "D-OPTIONAL-UNCHECKED :20"]
    );
}

/// `while true` leaves only by a `break` of its own.
#[test]
fn an_else_ending_in_while_true_with_a_break_completes() {
    let body = "task a(b: Ball?) {
  guard let s = b else {
    while true max 10 {
      if flag { break }
      wait 1
    }
  }
  s.vx = 1
  wait 1
}
";
    assert_eq!(codes(&with(body)), ["D-ELSE-MUST-LEAVE :11"]);
}

/// An `else` that leaves from inside matches nested as deep as the parser
/// allows, past the flow walk's depth: what the walk did not follow is not
/// judged, so no false D-ELSE-MUST-LEAVE.
#[test]
fn an_else_leaving_past_the_walks_depth_is_not_refused() {
    let make = |n: usize| {
        format!(
            "var g: u8 = 0\nproc f() {{\n  guard g > 0 else {{\n{}return\n{}  }}\n  g = 1\n}}\n",
            "match g {\n_ => {\n".repeat(n),
            "}\n}\n".repeat(n)
        )
    };
    let ok = |n: usize| ldh_syntax::check("t.ldh", &make(n)).errors().is_empty();
    let mut n = 1;
    while ok(n * 2) && n < 1024 {
        n *= 2;
    }
    let (mut lo, mut hi) = (n, n * 2);
    while hi - lo > 1 {
        let mid = (lo + hi) / 2;
        if ok(mid) {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    assert!(
        lo * 3 > 640,
        "{lo}: the nest no longer passes the walk's depth"
    );
    let got: Vec<String> = codes(&make(lo))
        .into_iter()
        .filter(|c| c.starts_with("D-ELSE-MUST-LEAVE"))
        .collect();
    assert_eq!(got, Vec::<String>::new());
}

// ---- F8: an `&&` chain's guards, collected once per operand ----------------

/// `K.alive` guards every later operand of its `&&` chain, wherever it
/// stands in it, and nothing past an `||` level or outside the chain.
#[test]
fn an_alive_test_guards_the_rest_of_its_and_chain_only() {
    let src = "actor Ball 8x8 {
  vx: i8 = 0
}
var flag: bool = false
proc p() {
  let a: bool = Ball.alive && flag && Ball.vx > 0
  let b: bool = flag && Ball.alive && flag && flag && Ball.vx > 0
  let c: bool = Ball.alive && flag || Ball.vx > 0
  let d: bool = Ball.alive && flag || flag && Ball.vx > 0
  let e: bool = (Ball.alive && flag) && Ball.vx > 0
  let f: bool = (Ball.alive && flag) == (Ball.vx > 0)
}
";
    assert_eq!(
        codes(src),
        [
            "D-SINGLE-KIND-UNGUARDED :8",
            "D-SINGLE-KIND-UNGUARDED :9",
            "D-SINGLE-KIND-UNGUARDED :11"
        ]
    );
}

// ---- F5: a killable reference after a wait is D-REF-ACROSS-WAIT's ----------

/// A later test of the same stale reference, after D-REF-ACROSS-WAIT has
/// reported its first use, is not "known to exist" either; before the
/// wait, and for a kind nothing kills, it is.
#[test]
fn only_a_reference_a_wait_may_have_killed_escapes_d_never_none() {
    let body = "proc k(b: Ball) {
  kill b
}
task t(b: Ball) {
  wait 1
  b.vx = 1
  if b != none {
    b.vx = 2
  }
}
task u(b: Ball, p: Paddle) {
  if b != none {
    b.vx = 1
  }
  wait 1
  if p != none {
    p.vy = 1
  }
}
";
    assert_eq!(
        codes(&with(body)),
        [
            "D-REF-ACROSS-WAIT :15",
            "D-NEVER-NONE :21",
            "D-NEVER-NONE :25"
        ]
    );
}

// ---- F6: a let clause of a value that is never none -------------------------

/// Rulings ▸ Forty-ninth round 25: `if let x = 5` is refused, in `if`,
/// `else if`, `guard` and the one-clause `if let`; so is a reference made
/// by a call, and `let n` of a number. (A tuple of literals is untyped,
/// so `let (p, q) = (1, 2)` is not judged.)
#[test]
fn a_let_clause_of_a_non_optional_value_is_never_none() {
    let body = "fn first(b: Ball) -> Ball {
  return b
}
proc a(n: u8, c: Ball) {
  if let x = 5 {
    g = 1
  }
  if flag {
    g = 2
  } else if let y = n + 1 {
    g = 3
  }
  guard let z = first(c) else { return }
  if let n {
    g = 5
  }
}
";
    assert_eq!(
        all(&with(body)),
        [
            "D-NEVER-NONE: 5 cannot be none here (it is a number), so let x = 5 always holds :14",
            "D-NEVER-NONE: n + 1 cannot be none here (its type is u8), so let y = n + 1 always holds :19",
            "D-NEVER-NONE: first(c) cannot be none here (its type is Ball), so let z = first(c) always holds :22",
            "D-NEVER-NONE: n cannot be none here (its type is u8), so let n always holds :23"
        ]
    );
}

/// The nearest legal programs: an optional's clause, and a pattern that
/// can fail to match, which is a test of its own.
#[test]
fn a_let_clause_of_an_optional_or_a_refutable_pattern_is_clean() {
    clean(&with(
        "union Act { Idle, Heal(by: u8) }
fn maybe() -> Ball? {
  return none
}
proc a(act: Act, b: Ball?) {
  if let s = maybe() {
    s.vx = 1
  }
  if let .Heal(k) = act {
    g = 1
  }
  guard let t = b else { return }
  t.vx = 2
}
",
    ));
}
