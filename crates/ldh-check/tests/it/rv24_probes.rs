//! Probes from the independent review rv24 of the flow-typing rewrite of
//! D-OPTIONAL-UNCHECKED (leaf `U2NIKF` and the rv23 fixes), the condition
//! clauses (`if a, let x = e { }`, `guard … else { }`; leaf `VFAGKn`'s
//! parser half) and 0e80219's number tables and exclusivity. Each asserts
//! the behavior the design states; the ignored ones are red today, each
//! with its reason. Forms open questions 280 to 286 leave open, and the
//! seams conditions.rs names (`let b` binds nothing, a guard's `else` is
//! not yet required to leave, a guard narrows nothing after it), are not
//! probed as red.

use ldh_diag::Diagnostic;

fn checked(src: &str) -> Vec<Diagnostic> {
    let p = ldh_syntax::check("t.ldh", src);
    assert!(p.errors().is_empty(), "{src}\n{:?}", p.errors());
    ldh_check::check(&[p]).diagnostics
}

/// Each diagnostic as `CODE: message :line`.
fn all(src: &str) -> Vec<String> {
    checked(src)
        .iter()
        .map(|d| format!("{}: {} :{}", d.code.name(), d.message, d.primary.line))
        .collect()
}

fn clean(src: &str) {
    assert_eq!(all(src), Vec::<String>::new(), "{src}");
}

/// A single kind Ball that nothing kills (lines 1 to 5).
const DECLS: &str = "actor Ball 8x8 {
  vx: i8 = 0
}
var flag: bool = false
var g: i8 = 0
";

fn with(body: &str) -> String {
    format!("{DECLS}{body}")
}

/// The lines of the D-OPTIONAL-UNCHECKED diagnostics of `body`, counted
/// from its first line.
fn unchecked_lines(body: &str) -> Vec<u32> {
    checked(&with(body))
        .iter()
        .filter(|d| d.code.name() == "D-OPTIONAL-UNCHECKED")
        .map(|d| d.primary.line - 5)
        .collect()
}

// ---- (1) flow typing: silence where the value can be none -------------------

/// 03 ▸ Optional references (Revision 70): "A test narrows every path it
/// dominates", so the walk must go on past a `guard`. optional_flow.rs ▸
/// `visit` has no arm for `GuardStmt`, so the statement is walked as plain
/// children: the `return` in its `else` block takes the state to None (no
/// path), and None reads every later access as narrowed (`is_narrowed`).
/// So after any guard whose `else` leaves, nothing in the rest of the
/// block is judged, here an access through a second, never-tested `c`.
#[test]
fn a_guard_whose_else_leaves_keeps_judging_what_follows() {
    let body = "proc a(b: Ball?, c: Ball?) {
  guard let s = b else { return }
  c.vx = 1
}
proc t(c: Ball?) {
  repeat 4 {
    guard flag else { break }
    c.vx = 2
  }
}
proc u(c: Ball?, n: u8) {
  guard n > 0 else { return }
  c.vx = 3
}
";
    assert_eq!(unchecked_lines(body), [3, 8, 13]);
}

/// optional_flow.rs ▸ `if_stmt` records the paths on which a branch's
/// clauses fail (`failed`) only for a clause that is an expression; a
/// `LetClause` or an `UnwrapClause` goes to the third arm, which records
/// none. So in a branch whose clauses are all `let`s, the next branch (or
/// the `else`) starts from no path at all, and every access in it reads
/// as narrowed; and with no `else`, the `if`'s end keeps only the
/// block's end. Here `b` is surely none in the `else`, and `c` was never
/// tested.
#[test]
fn a_branch_of_only_let_clauses_keeps_its_failing_path() {
    let body = "proc a(b: Ball?) {
  if let b {
    g = 1
  } else {
    b.vx = 1
  }
}
proc c(b: Ball?, c: Ball?) {
  if let s = b, let t = b {
    return
  }
  c.vx = 2
}
proc d(b: Ball?, c: Ball?) {
  if flag {
    g = 1
  } else if let s = b {
    s.vx = 3
  } else {
    c.vx = 3
  }
}
";
    assert_eq!(unchecked_lines(body), [5, 12, 20]);
}

/// The same mistake with an ordinary test clause in front is reported:
/// a pin of the clause shape that works (green today).
#[test]
fn pin_a_branch_ending_in_a_test_clause_keeps_its_failing_path() {
    let body = "proc d(b: Ball?, c: Ball?) {
  if let s = b, flag {
    return
  }
  c.vx = 2
}
";
    assert_eq!(unchecked_lines(body), [5]);
}

/// conditions.rs ▸ guard_stmt binds a guard's `let s = b` for the rest of
/// the block as the reference (`Ball`), and its `else` is not yet required
/// to leave (a known seam). Given that seam the binding is unsound: when
/// the `else` falls through, `s` is none and `s.vx` is accepted silently,
/// since D-OPTIONAL-UNCHECKED judges only optional types. conditions.rs's
/// own doc says its seams give "a refusal too many, never an acceptance";
/// this one is an acceptance. Some diagnostic must stand here.
#[test]
fn a_guard_let_whose_else_falls_through_is_not_silent() {
    let got = all(&with(
        "proc a(b: Ball?) {\n  guard let s = b else { g = 1 }\n  s.vx = 1\n}\n",
    ));
    assert!(!got.is_empty(), "silent: s may be none at s.vx");
}

// ---- (1) flow typing: false errors on correct programs ----------------------

/// `&b.vx` lends a field of `b`, not `b`: the callee cannot make `b` none.
/// optional_flow.rs ▸ `lent` (and optional_loops.rs ▸ `killed`) take the
/// place's base whatever its segments, so the narrowing of `b` ends; and
/// `visit` calls `lent` before walking the argument, so even the `&b.vx`
/// itself is judged un-narrowed. Both lines of `a`, and the first iteration
/// of `r`'s loop, are false D-OPTIONAL-UNCHECKED today.
#[test]
fn lending_a_field_of_a_narrowed_reference_keeps_it_narrowed() {
    clean(&with(
        "proc bump(inout v: i8) {
  v = v + 1
}
proc a(b: Ball?) {
  if let b {
    bump(&b.vx)
    b.vx = 1
  }
}
proc r(b: Ball?) {
  guard let b else { return }
  repeat 3 {
    bump(&b.vx)
  }
}
",
    ));
}

/// rv24 found the one-clause `if let s = b { … }` narrowing `b` in its
/// block and the same clause in a chain not; this test asked the chain to
/// narrow `b` too. Rulings ▸ Seventy-sixth round 1 settles it the other
/// way: `let s = b` binds `s` and unwraps nothing else, in a chain or
/// alone, so both reads through `b` are unchecked.
#[test]
fn a_let_clause_binds_its_new_name_and_leaves_its_value_unwrapped() {
    let body = "proc a(b: Ball?) {
  if let s = b, b.vx > 0 {
    s.vx = 1
  }
}
proc c(b: Ball?) {
  if let s = b, flag {
    g = 1
  } else {
    return
  }
  b.vx = 2
}
";
    assert_eq!(unchecked_lines(body), [2, 12]);
}

// ---- (1) pins: green today --------------------------------------------------

/// Paths that the walk joins correctly (each pin found sound by rv24): an
/// early return before an `if`, a `break` out of a loop when none, a copy
/// of an unwrapped name that outlives the original's assignment, a `while`
/// whose body sets the name to none, a `for` whose unwrap ran in one
/// iteration only. Each tested by comparison with `none` until rulings ▸
/// Seventy-sixth round 1; `guard let` and `if let` stand in.
#[test]
fn pin_joins_rv24_found_sound() {
    let body = "proc c3(b: Ball?) {
  guard let b else {
    return
  }
  if flag {
    g = 1
  }
  b.vx = 3
}
proc e4(b: Ball?) {
  repeat 4 {
    guard let b else { break }
    b.vx = 4
  }
  b.vx = 4
}
proc e7(p: Ball?) {
  var b: Ball? = p
  if let c = b {
    let d = c
    b = none
    d.vx = 7
    b.vx = 7
  }
}
proc e8(p: Ball?) {
  var b: Ball? = p
  while flag max 4 {
    if let b { b.vx = 1 }
    b = none
    b.vx = 8
  }
}
proc e9(b: Ball?) {
  for i in 0..3 {
    if i == 0 {
      guard let b else { return }
    }
    b.vx = 9
  }
}
";
    assert_eq!(unchecked_lines(body), [15, 23, 31, 39]);
}

// ---- (2) condition clauses ---------------------------------------------------

/// A `let x = e` clause binds in its own branch only, and the same binder
/// name in two branches is two locals (green today).
#[test]
fn pin_a_clauses_binder_is_its_branchs_alone() {
    clean(&with(
        "proc a(b: Ball?, c: Ball?) {
  if let s = b {
    s.vx = 1
  } else if let s = c, s.vx > 0 {
    s.vx = 2
  } else if flag, let u = c {
    u.vx = 3
  }
}
",
    ));
    let got = all(&with(
        "proc a(b: Ball?) {\n  if let s = b, flag {\n    s.vx = 1\n  } else {\n    s.vx = 2\n  }\n}\n",
    ));
    assert_eq!(got.len(), 1, "{got:#?}");
    assert!(got[0].starts_with("D-UNKNOWN-NAME"), "{got:#?}");
}

/// D-REF-ACROSS-WAIT follows a chain's and a guard's bindings across a
/// wait, once (green today).
#[test]
fn pin_clause_bindings_are_held_across_a_wait() {
    let src = with(
        "proc k(b: Ball) {
  kill b
}
task t1(b: Ball?) {
  guard let s = b else { return }
  wait 1
  s.vx = 1
}
task t2(b: Ball?) {
  if let s = b, flag {
    wait 1
    s.vx = 1
  }
}
",
    );
    let got = all(&src);
    assert_eq!(got.len(), 2, "{got:#?}");
    assert!(
        got.iter().all(|d| d.starts_with("D-REF-ACROSS-WAIT")),
        "{got:#?}"
    );
}

// ---- (3) number tables and built-in field names ------------------------------

/// W-INEXACT-LITERAL's remedy offers "the neighbor if that is what you
/// meant", and at a type's end that neighbor does not fit the type:
/// `127.998` in `fx` names 128.0, which is D-LITERAL-RANGE when written
/// (ldh-tables' literal.rs ▸ `neighbor` is `toward + 1` unchecked against
/// the range). A remedy followed must check clean. At a type's end there
/// is no neighbor in the type, so 08's second wording names the end
/// instead (08 ▸ Revision 191), and its remedy offers only the value it
/// stores.
#[test]
fn an_inexact_literals_neighbor_fits_its_type() {
    for (literal, value, num, end) in [
        ("127.998", "127.99609375", "32767", "largest"),
        ("-128.001", "-128.0", "-32768", "smallest"),
    ] {
        let ds = checked(&format!("proc t() {{\n  let a: fx = {literal}\n}}\n"));
        assert_eq!(ds.len(), 1, "{ds:#?}");
        assert_eq!(
            ds[0].message,
            format!("{literal} is not exact in fx; using {value} ({num}/256), the {end} fx")
        );
        assert_eq!(
            ds[0].remedy.as_deref(),
            Some(format!("write {value}, the value it stores (ldh fix writes it)").as_str())
        );
        clean(&format!("proc t() {{\n  let a: fx = {value}\n}}\n"));
    }
    // Inside the type the neighbor is named, and fits.
    let ds = checked("proc t() {\n  let a: fx = 127.993\n}\n");
    let m = &ds[0].message;
    let neighbor = m.split("neighbor ").nth(1).unwrap_or("");
    let value = neighbor.split(' ').next().unwrap_or("");
    assert!(!value.is_empty(), "{m}");
    clean(&format!("proc t() {{\n  let a: fx = {value}\n}}\n"));
}

/// Question 271 (a) leaves a protocol's field named like a built-in clean,
/// while a kind's field of that name is D-SHADOWS-BUILTIN; so no kind can
/// conform to `protocol Timed { ticks: u16 }` (03 ▸ Protocols: a conforming
/// kind declares the field itself), and the error lands on the kind, whose
/// author cannot rename a field the protocol requires. The protocol's
/// declaration is where the program can be fixed.
#[test]
#[ignore = "rv24 F7, question 521: a protocol may require a field no kind may declare (D-SHADOWS-BUILTIN only at the kind)"]
fn a_protocol_field_no_kind_may_declare_is_refused_at_the_protocol() {
    let got =
        all("protocol Timed {\n  ticks: u16\n}\nactor Clock: Timed 8x8 {\n  ticks: u16 = 0\n}\n");
    assert_eq!(got.len(), 1, "{got:#?}");
    assert!(got[0].ends_with(":2"), "{got:#?}");
}

// ---- (4) the effects CFG's exits out of suspend and allow ------------------

/// Z4Aqid (3): a `break` out of an inner loop from inside `suspend` or
/// `allow` is a wait-free path back to the outer loop's head, as a race's
/// is; effects/cfg.rs ▸ `paths` keeps a `continue` there (rv26 F1, pinned
/// by rv26_probes) and a `break` the same way.
#[test]
fn a_break_out_of_suspend_or_allow_is_a_path_on() {
    let body = "actor Paddle 8x8 {
  vy: i8 = 0
}
task a() {
  loop {
    loop {
      suspend Paddle {
        if flag { break }
      }
      wait 1
    }
  }
}
task b() {
  loop {
    loop {
      allow tear {
        guard flag else { break }
      }
      wait 1
    }
  }
}
";
    let got: Vec<u32> = checked(&with(body))
        .iter()
        .filter(|d| d.code.name() == "D-LOOP-WITHOUT-WAIT")
        .map(|d| d.primary.line - 5)
        .collect();
    assert_eq!(got, [5, 15], "{:#?}", all(&with(body)));
}
