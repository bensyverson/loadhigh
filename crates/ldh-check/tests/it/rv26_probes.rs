//! Probes from the independent review rv26 of 04ede11 (the Forty-eighth
//! round's literal-local, index, row and tuple rulings) and e66b125 (`if
//! let b`, condition chains, `guard`, D-ELSE-MUST-LEAVE, D-NEVER-NONE and
//! D-UNWRAP-NOT-LOCAL). Each asserts the behavior the rulings and the
//! design state; the ignored ones are red today, each with its finding.
//! The Forty-ninth round (kill self as an exit, a wait ending narrowing
//! only for killable kinds, row matches, `if let x = 5`, …) is not built
//! and not probed as red.

use ldh_diag::Diagnostic;

fn checked(src: &str) -> Vec<Diagnostic> {
    let p = ldh_syntax::check("t.ldh", src);
    assert!(p.errors().is_empty(), "{src}\n{:?}", p.errors());
    ldh_check::check(&[p])
        .diagnostics
        .into_iter()
        // Part 12 Revision 65: D-CHECKER-GAP refuses a program the elaborator
        // cannot type yet (fail closed); these tests ask about the other codes.
        .filter(|d| d.code != ldh_diag::Code::CheckerGap)
        .collect::<Vec<_>>()
}

/// Each diagnostic as `CODE: message :line`.
fn all(src: &str) -> Vec<String> {
    checked(src)
        .iter()
        .map(|d| format!("{}: {} :{}", d.code.name(), d.message, d.primary.line))
        .collect()
}

/// Each diagnostic as `CODE :line`.
fn codes(src: &str) -> Vec<String> {
    checked(src)
        .iter()
        .map(|d| format!("{} :{}", d.code.name(), d.primary.line))
        .collect()
}

fn clean(src: &str) {
    assert_eq!(all(src), Vec::<String>::new(), "{src}");
}

/// What each `let b: bool = x` says `x` is.
fn found(src: &str) -> Vec<String> {
    all(src)
        .into_iter()
        .filter_map(|d| {
            let rest = d.strip_prefix("D-TYPE-MISMATCH: expected bool in local ")?;
            Some(rest.split_once(", found ")?.1.to_owned())
        })
        .collect()
}

/// Two kinds, Ball (never killed unless a body says so) and Paddle, a
/// flag and a number (lines 1 to 8).
const DECLS: &str = "actor Ball 8x8 {
  vx: i8 = 0
}
actor Paddle 8x8 {
  vy: i8 = 0
}
var flag: bool = false
var g: i8 = 0
";

fn with(body: &str) -> String {
    format!("{DECLS}{body}")
}

// ---- F1: the effects CFG loses a `continue` out of suspend, allow and let-else

/// A `continue` that skips the loop's only wait is a wait-free path back
/// to the loop head, D-LOOP-WITHOUT-WAIT, wherever it stands. effects/cfg.rs
/// ▸ `paths`: `StmtKind::Suspend | StmtKind::Allow` keep only `through`
/// (cont and brk dropped, lines 281 to 287), and `StmtKind::Let` is
/// `through` whatever its `else` does (line 197), so the `continue` in a
/// suspend, an allow or a `let … else` is lost. A guard's (the same
/// `continue`) is seen, so the guard and its one-clause form disagree.
#[test]
fn a_continue_out_of_suspend_allow_or_let_else_is_a_path_back() {
    let body = "fn maybe() -> Ball? {
  return none
}
task a() {
  loop {
    suspend Paddle {
      if flag { continue }
    }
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
    allow tear {
      guard flag else { continue }
    }
    wait 1
  }
}
";
    let got: Vec<String> = codes(&with(body))
        .into_iter()
        .filter(|c| c.starts_with("D-LOOP-WITHOUT-WAIT"))
        .collect();
    assert_eq!(
        got,
        [
            "D-LOOP-WITHOUT-WAIT :13",
            "D-LOOP-WITHOUT-WAIT :21",
            "D-LOOP-WITHOUT-WAIT :28"
        ]
    );
}

/// The guard's own `continue` is seen (a pin of what F1 is measured by).
#[test]
fn a_guards_continue_is_a_path_back() {
    let body = "fn maybe() -> Ball? {
  return none
}
task a() {
  loop {
    guard let s = maybe() else { continue }
    s.vx = 1
    wait 1
  }
}
";
    assert_eq!(codes(&with(body)), ["D-LOOP-WITHOUT-WAIT :13"]);
}

// ---- F10: a binder's narrowing leaks to a later binder of the same name ---

/// A false D-NEVER-NONE. optional_stmts.rs ▸ `match_stmt` narrows a
/// binder arm's name as `Key::Local(Decl::Name("x"))` (line 162), and
/// the narrowing survives the match when its `none =>` arm returns (the
/// join with no path keeps it). A later `for x in slots` binder is not a
/// declaration literal_scan.rs ▸ `declared` knows, so `decl("x")` is the
/// same `Decl::Name("x")`, and the loop's element, a `Ball?`, reads as
/// already checked: `x != none` and `let x` are refused, and `x.vx`
/// unchecked would be silent. The same name in two binders is common
/// (`t`, `b`, `x`). Rulings ▸ Sixty-first round 1 refuses the `none =>`
/// arm, so the first binder is an `if let x = b` whose `else` returns,
/// which leaves the same join as the arm did.
#[test]
fn a_later_binder_of_the_same_name_is_not_narrowed() {
    let body = "var slots: Ball?[4] = [none, none, none, none]
proc a(b: Ball?) {
  if let x = b { g = 1 } else { return }
  for x in slots {
    if let x {
      x.vx = 1
    }
  }
  for (i, x) in slots {
    if let x {
      x.vx = 1
    }
  }
}
proc c(b: Ball?) {
  if let x = b { g = 1 } else { return }
  for x in slots {
    x.vx = 1
  }
}
";
    assert_eq!(codes(&with(body)), ["D-OPTIONAL-UNCHECKED :26"]);
}

// ---- F2: D-ELSE-MUST-LEAVE counts a block statement as completing ---------

/// else_leaves.rs ▸ `stmt_completes` reads `suspend`, `cut` and `allow` as
/// completing (`_ => true`), so an `else` that leaves from inside one is
/// refused: a false D-ELSE-MUST-LEAVE, and a rule the author cannot
/// follow. The flow walk (optional_flow.rs, `children`) agrees the block
/// leaves, so the two passes disagree.
#[test]
fn an_else_that_leaves_from_inside_suspend_cut_or_allow_leaves() {
    clean(&with(
        "task a(b: Ball?) {
  guard let s = b else {
    suspend Paddle {
      return
    }
  }
  s.vx = 1
  wait 1
}
task c(b: Ball?) {
  guard let s = b else {
    cut {
      return
    }
  }
  s.vx = 1
  wait 1
}
task d(b: Ball?) {
  guard let s = b else {
    allow tear {
      return
    }
  }
  s.vx = 1
  wait 1
}
",
    ));
}

/// `while true` without a `break` never completes, as `loop` does not;
/// else_leaves.rs counts only `loop`. A false D-ELSE-MUST-LEAVE, minor
/// since `loop` is the idiom.
#[test]
fn an_else_ending_in_while_true_leaves() {
    clean(&with(
        "task a(b: Ball?) {
  guard let s = b else {
    while true max 1000 {
      wait 1
    }
  }
  s.vx = 1
  wait 1
}
",
    ));
}

/// Soundness: each way an `else` leaves or does not, as else_leaves.rs's
/// head lists them.
#[test]
fn else_leaves_judges_loops_matches_and_nested_loops() {
    // A `break` of a loop nested in the else breaks only that loop.
    assert_eq!(
        codes(&with(
            "task a(b: Ball?) {
  loop {
    guard let s = b else {
      repeat 2 {
        break
      }
    }
    s.vx = 1
    wait 1
  }
}
",
        )),
        ["D-ELSE-MUST-LEAVE :11"]
    );
    // A loop whose only break is a nested loop's, a match whose arms all
    // return, an if let whose both blocks return. (A mutation that counts
    // a nested loop's break in else_leaves.rs ▸ breaks_out passed every
    // test of the commit.)
    clean(&with(
        "task a(b: Ball?) {
  guard let s = b else {
    loop {
      if flag {
        wait 1
      }
      repeat 2 {
        break
      }
      wait 1
    }
  }
  s.vx = 1
  wait 1
}
proc m(b: Ball?) {
  guard let s = b else {
    match g {
      0 => { return }
      _ => { return }
    }
  }
  s.vx = 1
}
proc l(b: Ball?, c: Ball?) {
  guard let s = b else {
    if let t = c {
      return
    } else {
      return
    }
  }
  s.vx = 1
}
",
    ));
}

// ---- F3: a top-level var of a row type is untyped at every use -------------

const TABLES: &str = "record Foe { hp: u8, atk: u8 }
table foe_kinds: Foe (hp, atk) {
  SLIME: 12 5
  BAT: 9 6
}
table bosses: Foe (hp, atk) {
  OGRE: 90 9
}
";

/// 03 ▸ Tables: "`t.Row` is a type". symbols.rs ▸ `Symbols::new` fills
/// the globals before every other item (lines 203 to 219), so when a
/// global's written `foe_kinds.Row` is resolved the table is not yet in
/// `tables` and `row_of` gives None: the global is Unknown at every use,
/// wherever it stands. Its initializer is judged (check.rs resolves the
/// type again), which hides the gap. `arr.Index` is resolved in the same
/// pass and works, because the globals are filled twice.
#[test]
fn a_top_level_var_or_let_of_a_row_type_is_a_row() {
    let src = format!(
        "{TABLES}var cur: foe_kinds.Row = foe_kinds.SLIME
let FIRST: foe_kinds.Row = foe_kinds.BAT
proc q() {{
  let a: bool = cur
  let b: bool = FIRST
}}
"
    );
    assert_eq!(
        found(&src),
        ["foe_kinds.Row (cur) :12", "foe_kinds.Row (FIRST) :13"]
    );
}

/// A write through a row writes its table, which is ROM (03 ▸ Tables, D-ROM-WRITE:
/// `copy the row into a record first`). Before 04ede11 `let r =
/// foe_kinds.BAT` was a copy of the row record and `r.hp = 3` was
/// D-LET-REASSIGNED; now `r` is a `foe_kinds.Row` and the write is silent,
/// `let` or `var`: write.rs ▸ `place` reports D-ROM-WRITE only for a
/// place whose base is the table's own name (line 131), and write.rs ▸
/// `is_value_type` (line 364) lacks `Ty::Row`, so a `let` row's field
/// write is no write to the binding either.
#[test]
fn a_field_written_through_a_row_local_is_refused() {
    let src = format!(
        "{TABLES}proc q2() {{
  let r = foe_kinds.BAT
  r.hp = 3
}}
proc q3() {{
  var r = foe_kinds.BAT
  r.atk = 1
}}
"
    );
    let got = codes(&src);
    assert_eq!(got.len(), 2, "{:#?}", all(&src));
    assert!(got.iter().all(|c| c.starts_with("D-ROM-WRITE")), "{got:#?}");
}

/// The same written type on a local, a parameter, a field and a return is
/// typed (a pin: F3 is the globals' alone).
#[test]
fn a_row_type_elsewhere_is_typed() {
    let src = format!(
        "{TABLES}fn pick() -> foe_kinds.Row {{
  return foe_kinds.BAT
}}
record Pick {{ kind: foe_kinds.Row }}
proc q(r: foe_kinds.Row) {{
  let a: bool = r
  let b: bool = pick()
  let p = Pick(kind: foe_kinds.BAT)
  let c: bool = p.kind
}}
"
    );
    assert_eq!(
        found(&src),
        [
            "foe_kinds.Row (r) :14",
            "foe_kinds.Row (pick()) :15",
            "foe_kinds.Row (p.kind) :17"
        ]
    );
}

// ---- F4: a literal-only local read in its own widening write ---------------

/// Rulings ▸ Forty-eighth round 19: a literal-only local used before the
/// assignment that gives it a wider type is D-ANNOTATION-NEEDED. In
/// `c = c + w` the read is in that assignment: `c` is still untyped there,
/// so `c + w` is Unknown, literal_locals.rs ▸ `promote_by_assignment` joins
/// nothing (`(Ty::Int(_), Unknown)` matches no arm, line 404), and `c`
/// stays untyped for the rest of the body. The common accumulator, `var
/// total = 0; for x in xs { total = total + x }`, is silently untyped, so
/// every later use of it is unchecked.
///
/// Since the hard line (rulings ▸ Fifty-second round 1 and 2) the local is
/// its literal type, a `u8`, where its own write reads it, so `c + w` is
/// D-MIXED-TYPES at the operator (no longer D-ANNOTATION-NEEDED at the
/// declaration): the accumulator is still never silently untyped.
#[test]
fn a_local_read_in_its_own_widening_write_is_mixed_types() {
    let src = "var w: u16 = 0
var xs: u16[4] = [1, 2, 3, 4]
proc a() {
  var c = 0
  c = c + w
}
proc t() {
  var total = 0
  for x in xs {
    total = total + x
  }
}
";
    assert_eq!(codes(src), ["D-MIXED-TYPES :5", "D-MIXED-TYPES :10"]);
}

/// Soundness of the rest of question 211 and 210: a use after the widening
/// write is clean, a use before it is refused, `&x` promotes, a write of
/// the literal's own width after a read is no widening.
#[test]
fn widening_writes_judge_reads_by_source_order() {
    let src = "var flag: bool = false
var n: u8 = 0
var w: u16 = 0
var g: i8 = 0
proc bump(inout x: u16) {
  x = x + 1
}
proc a() {
  var k = 1
  bump(&k)
  w = k
}
proc b() {
  var c = 0
  if flag {
    c = w
  }
  w = c
}
proc d() {
  var c = 0
  var m: u8 = c
  c = n
}
proc e() {
  var c = 0
  var d = c
  c = w
}
proc f() {
  var k = 1
  g = k
  bump(&k)
}
";
    // The widenings no use precedes are W-WIDENED-LOCAL since leaf
    // `RZoSi3` (rulings ▸ Forty-ninth round 1).
    assert_eq!(
        all(src),
        [
            "W-WIDENED-LOCAL: k is inferred as u16, not the u8 its literals give, because of passing &k to bump at :10 :9",
            "W-WIDENED-LOCAL: c is inferred as u16, not the u8 its literals give, because of c = w at :16 :14",
            "D-ANNOTATION-NEEDED: the type of c is not known here: c is used before c = w makes it u16 :26",
            "D-ANNOTATION-NEEDED: the type of k is not known here: k is used before passing &k to bump makes it u16 :31"
        ]
    );
}

// ---- F12: an `&x` argument is never judged against its inout's type --------

/// args.rs ▸ the argument loop sends an `&x` argument to
/// literal_widen.rs ▸ `ref_argument`, which types the place and promotes
/// a literal-only `x`, and then `continue`s: nothing compares the place's
/// type with the `inout` parameter's. So a `bool` or a `u16` passed to
/// `inout x: u8` is clean, and so is Forty-eighth round 1's own case once
/// the literals do not fit the parameter: `var k = 300` then `bump8(&k)`
/// makes `k` a `u16` and passes it silently. (The gap predates 04ede11;
/// the commit rewrote the line and built round 1 on it.)
#[test]
fn an_inout_argument_of_another_type_is_refused() {
    let src = "proc bump8(inout x: u8) {
  x = x + 1
}
proc a() {
  var k: bool = false
  bump8(&k)
}
proc b() {
  var k: u16 = 300
  bump8(&k)
}
proc c() {
  var k = 300
  bump8(&k)
}
";
    let got = codes(src);
    assert_eq!(got.len(), 3, "{:#?}", all(src));
}

// ---- F5: a reference held across a wait reports twice ----------------------

/// 08 ▸ style guide 3, one diagnostic per cause. A `Ball` parameter of a
/// task, tested after a wait where Ball can be killed, draws
/// D-REF-ACROSS-WAIT ("declare it Ball? and narrow after the wait") and
/// D-NEVER-NONE ("drop the test; b is already known to exist") at the same
/// span: the second contradicts the first, and its "known to exist" is
/// false after the wait. optional_never.rs ▸ `never_none` refuses any
/// `Ty::Kind` subject, waits or not.
#[test]
fn a_test_of_a_killable_reference_after_a_wait_reports_once() {
    let body = "proc k(b: Ball) {
  kill b
}
task t(b: Ball) {
  wait 1
  if b != none {
    b.vx = 1
  }
}
";
    let got = codes(&with(body));
    assert!(
        !got.contains(&"D-NEVER-NONE :14".to_owned()),
        "{:#?}",
        all(&with(body))
    );
}

// ---- F6: `let n` on a value of no optional type is silent ------------------

/// Rulings ▸ Forty-seventh round 8 (`if let b` unwraps the optional `b`)
/// and Forty-eighth round 26 ("as `if let b` on a non-optional already is
/// to be"): `let n` with `n: u8` is refused. conditions.rs ▸
/// `unwrap_clause` records the local's type and the flow walk judges only
/// a reference type (optional_never.rs ▸ `never_none`: `_ => None`), so
/// it is silent. Overlaps Forty-ninth round 25 (`if let x = 5`), not
/// built; the short form is the Forty-seventh round's.
#[test]
fn let_of_a_number_is_refused() {
    let got = codes(&with("proc a(n: u8) {\n  if let n {\n    g = 1\n  }\n}\n"));
    assert_eq!(got.len(), 1, "{got:#?}");
}

/// The same for a name that is no variable at all: conditions.rs ▸
/// `unwrap_clause` reports a field, a top-level `var` and an undeclared
/// name, and returns silently for any other declaration (lines 136 to
/// 145): a proc, a constant.
#[test]
fn let_of_a_proc_or_a_constant_is_refused() {
    let got = codes(&with(
        "let K: u8 = 3
proc helper() {
  g = 1
}
proc a() {
  if let helper {
    g = 1
  }
  if let K {
    g = 2
  }
}
",
    ));
    assert_eq!(got.len(), 2, "{got:#?}");
}

// ---- F8: a long && chain is quadratic in the checker ------------------------

fn and_chain(n: usize) -> String {
    format!(
        "var flag: bool = false\nproc f() {{\n  flag = {}flag\n}}\n",
        "flag && ".repeat(n)
    )
}

fn time(src: &str) -> std::time::Duration {
    let parses = [ldh_syntax::check("t.ldh", src)];
    assert!(parses[0].errors().is_empty());
    (0..3)
        .map(|_| {
            let t = std::time::Instant::now();
            let _ = ldh_check::check(&parses);
            t.elapsed()
        })
        .min()
        .expect("three runs")
}

/// The superlinear `&&` chain rv24 measured (rv24_depth.rs ▸
/// prerelease_a_long_and_chain_of_tests_costs_about_a_plain_one's note):
/// binary.rs ▸ `binary_level` calls `collect_guards(lhs)` at every `&&`
/// level (line 129), and the left side of a level is the whole chain
/// before it, which members.rs ▸ `collect_guards` walks to its end: n
/// levels, each O(n). Fixed by binary.rs ▸ `chain_guards`, which collects
/// each conjunct once along the chain; a timing bound, so pre-release.
#[test]
#[ignore = "pre-release: a timing bound, which needs a quiet core"]
fn prerelease_a_long_and_chain_is_linear() {
    let (a, b) = (time(&and_chain(250)), time(&and_chain(1000)));
    let a = a.max(std::time::Duration::from_millis(2));
    assert!(b.as_secs_f64() <= a.as_secs_f64() * 8.0, "{a:?} then {b:?}");
}

// ---- depth: an else's nested ifs at the parser's limit ------------------------

/// The largest `n` for which `make(n)` parses.
fn deepest_accepted(make: &dyn Fn(usize) -> String) -> usize {
    let ok = |n: usize| ldh_syntax::check("t.ldh", &make(n)).errors().is_empty();
    let (mut lo, mut hi) = (1, 2);
    while ok(hi) && hi < 2048 {
        (lo, hi) = (hi, hi * 2);
    }
    while hi - lo > 1 {
        let mid = (lo + hi) / 2;
        if ok(mid) {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    lo
}

/// else_leaves.rs ▸ `completes` recurses once per nested `if` in an
/// `else`; at the parser's deepest nest it runs within the test thread's
/// stack, and the verdict (every path leaves) is right.
#[test]
fn an_else_of_nested_ifs_at_the_parsers_limit_checks() {
    let make = |n: usize| {
        format!(
            "var flag: bool = false\nproc f() {{\n  guard flag else {{\n    {}return{}\n  }}\n  flag = false\n}}\n",
            "if flag {\n ".repeat(n),
            "\n } else { return }".repeat(n)
        )
    };
    let n = deepest_accepted(&make);
    assert!(n > 10, "{n}");
    let got: Vec<String> = codes(&make(n))
        .into_iter()
        .filter(|c| c.starts_with("D-ELSE-MUST-LEAVE"))
        .collect();
    assert_eq!(got, Vec::<String>::new());
}

// ---- soundness: D-NEVER-NONE is silent wherever the value may be none ------

/// After a race or a par that waits, after an await, at a loop's top where
/// the body reassigns, after an assignment of an optional, after a branch
/// narrows on one path only: each test is legal. `kb` kills a Ball, since a
/// wait keeps the narrowing of a kind nothing kills (question 282).
#[test]
fn a_recheck_where_the_value_may_be_none_is_legal() {
    clean(&with(
        "fn maybe() -> Ball? {
  return none
}
task sub() {
  wait 1
}
task t2(b: Ball?) {
  guard let b else { return }
  race {
    wait 1
  } with {
    wait 2
  }
  if let b {
    b.vx = 1
  }
}
task t3(b: Ball?) {
  guard let b else { return }
  par {
    wait 1
  } with {
    wait 2
  }
  if let b {
    b.vx = 1
  }
}
task t9(b: Ball?) {
  guard let b else { return }
  await sub()
  if let b {
    b.vx = 1
  }
}
proc p4(b: Ball?) {
  var c: Ball? = b
  repeat 3 {
    if let c {
      c.vx = 1
    }
    c = maybe()
  }
}
proc p6(b: Ball?) {
  if flag {
    guard let b else { return }
  }
  if let b {
    b.vx = 1
  }
}
proc p10(b: Ball?) {
  guard let b else { return }
  var c: Ball? = b
  c = maybe()
  if let c {
    c.vx = 1
  }
}
proc kb(b: Ball) {
  kill b
}
",
    ));
}

/// Soundness: a test known true is refused in each form, including after
/// a nested guard and in an inner `if let`.
#[test]
fn a_test_known_true_is_refused_in_each_form() {
    let got = codes(&with(
        "proc a4(b: Ball?) {
  guard let b else { return }
  guard let b else { return }
  b.vx = 1
}
proc a5(b: Ball?) {
  if let b {
    if let b {
      b.vx = 1
    }
  }
}
proc a6(b: Ball?) {
  guard let s = b else { return }
  if let t = s {
    t.vx = 1
  }
}
",
    ));
    assert_eq!(
        got,
        ["D-NEVER-NONE :11", "D-NEVER-NONE :16", "D-NEVER-NONE :23"]
    );
}

/// Where no path reaches (after a `return`), nothing is known to exist or
/// not, so a test there is not refused: optional_never.rs ▸ `never_none`'s
/// first check (a mutation removing it passed every test of the commit).
#[test]
fn a_test_where_no_path_reaches_is_not_refused() {
    let got: Vec<String> = codes(&with(
        "proc a(b: Ball?) {
  if flag {
    return
    if b != none {
      b.vx = 1
    }
  }
}
",
    ))
    .into_iter()
    .filter(|c| c.starts_with("D-NEVER-NONE"))
    .collect();
    assert_eq!(got, Vec::<String>::new());
}

// ---- soundness: clause scopes ------------------------------------------------

/// A clause's binding reaches the clauses after it and its block, never an
/// `else`, a later branch or past the block a guard stands in.
#[test]
fn clause_bindings_end_where_the_rulings_say() {
    let src = "actor Ball 8x8 {
  vx: i8 = 0
  next: Ball? = none
}
var flag: bool = false
var g: i8 = 0
fn maybe() -> Ball? {
  return none
}
proc a1(b: Ball?) {
  if let s = b, let t = s.next, t.vx > 0 {
    t.vx = s.vx
  } else if let u = maybe() {
    u.vx = 1
  }
  guard let s = b, let t = s.next else { return }
  guard let u = t.next else { return }
  u.vx = s.vx + t.vx
}
proc a2(b: Ball?) {
  if flag {
    guard let s = b else { return }
    s.vx = 1
  }
  s.vx = 2
}
proc a3(b: Ball?) {
  if let s = b, s.vx > 0 {
    g = 1
  } else {
    s.vx = 3
  }
}
actor Seeker 8x8 {
  prey: Ball? = none
  every frame {
    guard let p = prey else { return }
    p.vx = 1
  }
}
";
    assert_eq!(codes(src), ["D-UNKNOWN-NAME :25", "D-UNKNOWN-NAME :31"]);
}

/// A guard's binding held across a wait is a reference held across it.
#[test]
fn a_guard_binding_across_a_wait_is_judged() {
    let body = "proc k(b: Ball) {
  kill b
}
fn maybe() -> Ball? {
  return none
}
task a1() {
  guard let s = maybe() else { return }
  wait 1
  s.vx = 1
}
task a2() {
  if flag, let s = maybe() {
    wait 1
    s.vx = 1
  }
}
";
    assert_eq!(
        codes(&with(body)),
        ["D-REF-ACROSS-WAIT :18", "D-REF-ACROSS-WAIT :23"]
    );
}

/// A guard's `K.alive` guards the rest of its own block only, as an early
/// exit's does (03 ▸ Single kinds).
#[test]
fn a_guards_alive_test_ends_with_its_block() {
    let src = "actor Ball 8x8 {
  vx: i8 = 0
}
var flag: bool = false
proc p() {
  if flag {
    guard Ball.alive else { return }
    Ball.vx = 1
  }
  Ball.vx = 2
}
proc r() {
  repeat 2 {
    guard flag, Ball.alive else { continue }
    Ball.vx = 1
  }
  Ball.vx = 3
}
";
    assert_eq!(
        codes(src),
        ["D-SINGLE-KIND-UNGUARDED :10", "D-SINGLE-KIND-UNGUARDED :17"]
    );
}

// ---- F11: a destructuring of more components than binders is silent ------

/// Rulings ▸ Forty-eighth round 3: `let (a, b, c) = (1, 2, 3)` declares
/// three locals. With a count that differs, tuples.rs ▸
/// `destructured_locals` binds nothing and returns false, and the old path
/// binds the pattern against the tuple's type with no word: `let (x, y) =
/// (1, 2, 3)` is clean, and `x`, `y` are untyped. A pattern that does not
/// match its value's shape should be refused.
#[test]
fn a_destructuring_of_the_wrong_count_is_refused() {
    let got = codes("proc q() {\n  let (x, y) = (1, 2, 3)\n}\n");
    assert_eq!(got.len(), 1, "{got:#?}");
}

// ---- soundness: tuples, indexes ------------------------------------------------

#[test]
fn a_parenthesized_left_tuple_and_a_longer_chain_are_vectors() {
    let src = "var at: v2 = (0, 0)
proc q() {
  let a: bool = ((4, -8)) + at
  let b: bool = (4, -8) + at + at
  let (e, f) = (at, at)
  let c: bool = e
}
";
    assert_eq!(
        found(src),
        [
            "v2 (((4, -8)) + at) :3",
            "v2 ((4, -8) + at + at) :4",
            "v2 (e) :6"
        ]
    );
}

/// An index declared before its array, and one array's index where
/// another's is written, are judged.
#[test]
fn an_index_declared_before_its_array_is_typed() {
    let src = "var at: big.Index = 0
var big: u8[300] = [for i in 0..300: 0]
var small: u8[4] = [1, 2, 3, 4]
proc q(i: small.Index) {
  let a: bool = at
  let j: big.Index = i
}
";
    let got = all(src);
    assert_eq!(got.len(), 2, "{got:#?}");
    assert!(got[0].contains("found big.Index (at)"), "{got:#?}");
    assert!(
        got[1].contains("expected big.Index in local j, found small.Index"),
        "{got:#?}"
    );
}
