//! Statements run from the typed AST (leaf YiU7Z2; design part 12 ▸ The
//! typed AST): the desugarer's rewrites with their hidden locals, `if let`
//! and `guard` clauses (rulings ▸ Forty-seventh round 8 to 10), the
//! trace's statement tags for rewritten statements, and the declaration
//! order the typed AST's id order (names sorted) does not keep.

use ldh_interp::RunError;
use ldh_ir::{Button, TraceRecord};

use crate::support::{input, parse_clean, run};

const HEAD: &str = "game T { target: dmg, edition: 1 }\n";

fn records(body: &str, ticks: u32, keys: &[(u32, &[Button])]) -> Vec<TraceRecord> {
    let files = parse_clean("t.ldh", &format!("{HEAD}{body}"));
    run(&files, &input(ticks, keys)).unwrap_or_else(|e| panic!("{e:?}\n{body}"))
}

fn outcome(body: &str, ticks: u32) -> Result<Vec<TraceRecord>, RunError> {
    let files = parse_clean("t.ldh", &format!("{HEAD}{body}"));
    run(&files, &input(ticks, &[]))
}

fn var(r: &[TraceRecord], name: &str) -> Vec<i64> {
    r.iter().map(|x| x.vars[name]).collect()
}

/// The last record's value of each `var` named.
fn last(r: &[TraceRecord], names: &[&str]) -> Vec<i64> {
    let x = r.last().expect("a record");
    names.iter().map(|n| x.vars[*n]).collect()
}

/// A scene whose script is `stmts`, then waits.
fn scene(decls: &str, stmts: &str) -> String {
    format!("{decls}scene S {{\n{stmts}\n  loop {{ yield }}\n}}\nstart S\n")
}

// Declaration order.

/// `var`s start at their initializers in declaration order (04 ▸
/// Semantics the draft didn't cover), so `a` reads `z`'s value though
/// `a` sorts first.
#[test]
fn vars_start_in_declaration_order() {
    let r = records(&scene("var z: u8 = 3\nvar a: u8 = z + 1\n", ""), 1, &[]);
    assert_eq!(last(&r, &["z", "a"]), [3, 4]);
}

/// The walk visits kinds in declaration order (04 ▸ 3), not by name:
/// `Zed`, declared first, writes before `Amy` reads.
#[test]
fn the_walk_visits_kinds_in_declaration_order() {
    let src = scene(
        "var n: u8 = 0\nvar seen: u8 = 0\n\
         actor Zed 8x8 {\n  every frame { n += 1 }\n}\n\
         actor Amy 8x8 {\n  every frame { seen = n }\n}\n",
        "  spawn Zed\n  spawn Amy",
    );
    let r = records(&src, 3, &[]);
    assert_eq!(var(&r, "seen"), [0, 1, 2]);
}

/// `every frame` fires in its owner's first tick, `every 1` a tick later
/// (04 ▸ 3; part 12 Revision 36).
#[test]
fn every_frame_fires_a_tick_before_every_1() {
    let src = "var f: u8 = 0\nvar one: u8 = 0\n\
               scene S {\n  every frame { f += 1 }\n  every 1 { one += 1 }\n  loop { yield }\n}\n\
               start S\n";
    let r = records(src, 3, &[]);
    assert_eq!(var(&r, "f"), [1, 2, 3]);
    assert_eq!(var(&r, "one"), [0, 1, 2]);
}

// The desugarer's hidden locals.

/// `xs[i(k)] += 5` is `let t = i(k); xs[t] = xs[t] + 5` (part 12 ▸ The
/// sugar table, `x op= e`): the hidden local holds the index.
#[test]
fn a_compound_assignment_through_an_index_writes_its_element() {
    let src = scene(
        "var xs: u8[3] = [0, 0, 0]\nvar k: u8 = 0\nvar x1: u8 = 0\n\
         fn i(n: u8) -> u8 {\n  return n + 1\n}\n",
        "  xs[i(k)] += 5\n  xs[i(k)] += 2\n  x1 = xs[1]",
    );
    let r = records(&src, 1, &[]);
    assert_eq!(last(&r, &["x1"]), [7]);
}

/// `xs[k] = p()` runs `p` first, into a hidden local, then the index
/// (rulings ▸ Fifty-fifth round 1): `p` moves `k`.
#[test]
fn an_effectful_right_side_runs_before_the_index() {
    let src = scene(
        "var xs: u8[3] = [0, 0, 0]\nvar k: u8 = 0\nvar x0: u8 = 0\nvar x1: u8 = 0\n\
         proc p() -> u8 {\n  k = 1\n  return 7\n}\n",
        "  xs[k] = p()\n  x0 = xs[0]\n  x1 = xs[1]",
    );
    let r = records(&src, 1, &[]);
    assert_eq!(last(&r, &["x0", "x1"]), [0, 7]);
}

/// Each statement of a rewrite is tagged as the statement written (the
/// trace's `at`, S2's tags): `let … else` is `let`, not `guard`. (A
/// `loop`'s own tag is overwritten by its body's first statement in the
/// same turn, so no record shows it.)
#[test]
fn rewritten_statements_keep_their_written_tags() {
    let src = format!(
        "{POOL}var kept: K? = none\n\
         actor B 8x8 {{\n  every frame {{\n    let r = kept else {{ return }}\n  }}\n}}\n\
         scene S {{\n  spawn B\n  kept = spawn K in ks\n  loop {{ yield }}\n}}\nstart S\n"
    );
    let r = records(&src, 2, &[]);
    let at = &r[1].at;
    assert_eq!(at["B"]["h0"], "let", "{at:?}");
}

/// A destructuring `let` evaluates every value first, then binds (part 12
/// Revision 1, F2): the swap reads the old values.
#[test]
fn a_destructuring_let_binds_after_every_value() {
    let src = scene(
        "var a: u8 = 1\nvar b: u8 = 2\n",
        "  let (x, y) = (b, a)\n  a = x\n  b = y",
    );
    let r = records(&src, 1, &[]);
    assert_eq!(last(&r, &["a", "b"]), [2, 1]);
}

/// `k as foes.Index` is interpreter-checked (03 ▸ Arrays): a value past
/// the array stops as an index past it does.
#[test]
fn a_cast_into_a_typed_index_past_its_array_stops() {
    let src = scene(
        "var foes: u8[4]\nvar i: foes.Index = 0\nvar m: u8 = 9\n",
        "  i = m as foes.Index",
    );
    match outcome(&src, 1) {
        Err(RunError::Debug {
            check: ldh_interp::DebugCheck::Bounds { index: 9, len: 4 },
            ..
        }) => {}
        other => panic!("{:?}", other.map(|_| ())),
    }
}

// `if let` and `guard` (rulings ▸ Forty-seventh round 8 to 10).

const POOL: &str = "actor K 8x8 {\n  hp: u8 = 4\n  loop { yield }\n}\npool ks: K[2]\n";

/// `if let` binds a present reference in its block and skips `none`.
#[test]
fn if_let_binds_a_present_reference() {
    let src = scene(
        &format!("{POOL}var got: u8 = 0\nvar miss: u8 = 0\n"),
        "  let a = spawn K in ks\n  let b = spawn K in ks\n  let c = spawn K in ks\n\
         \x20 if let k = a {\n    got = k.hp\n  }\n\
         \x20 if let k = c {\n    got = 99\n  } else {\n    miss = 1\n  }",
    );
    let r = records(&src, 1, &[]);
    assert_eq!(last(&r, &["got", "miss"]), [4, 1]);
}

/// Clauses run left to right, each seeing the binders before it, and stop
/// at the first that fails: the clause after a failing one is never
/// tested (it would stop the run out of bounds).
#[test]
fn clauses_run_in_order_and_stop_at_the_first_failure() {
    let src = scene(
        &format!("{POOL}var n: u8 = 0\nvar xs: u8[3] = [0, 0, 0]\nvar bad: u8 = 9\n"),
        "  let a = spawn K in ks\n  let b = spawn K in ks\n  let c = spawn K in ks\n\
         \x20 if let k = a, k.hp == 4, n == 0 {\n    n += 1\n  }\n\
         \x20 if let k = a, k.hp == 5, xs[bad] == 0 {\n    n += 10\n  }\n\
         \x20 if let k = c, xs[bad] == 0 {\n    n += 100\n  }",
    );
    let r = records(&src, 1, &[]);
    assert_eq!(last(&r, &["n"]), [1]);
}

/// A `guard`'s binder stays bound to the end of the block around it; its
/// `else` leaves that block.
#[test]
fn a_guard_binds_to_the_end_of_its_block() {
    let src = format!(
        "{POOL}var got: u8 = 0\nvar after: u8 = 0\n\
         proc look(r: K?) {{\n  guard let k = r else {{ return }}\n  got = k.hp\n}}\n\
         proc stop(r: K?) {{\n  guard let k = r else {{ return }}\n  after = 1\n}}\n\
         scene S {{\n  let a = spawn K in ks\n  let b = spawn K in ks\n  let c = spawn K in ks\n\
         \x20 look(a)\n  stop(c)\n  loop {{ yield }}\n}}\nstart S\n"
    );
    let r = records(&src, 1, &[]);
    assert_eq!(last(&r, &["got", "after"]), [4, 0]);
}

/// `let k = e else { … }` is the guard's one-clause form.
#[test]
fn let_else_binds_or_leaves() {
    let src = scene(
        &format!("{POOL}var got: u8 = 0\nvar left: u8 = 0\n"),
        "  let a = spawn K in ks\n  let b = spawn K in ks\n  let c = spawn K in ks\n\
         \x20 repeat 1 {\n    let k = a else { break }\n    got = k.hp\n  }\n\
         \x20 repeat 1 {\n    let k = c else { left = 1\n break }\n    got = 0\n  }",
    );
    let r = records(&src, 1, &[]);
    assert_eq!(last(&r, &["got", "left"]), [4, 1]);
}

/// An exit from a guard's `else` inside a race runs the `finally` of each
/// statement it leaves, innermost first (rulings ▸ Forty-seventh round
/// 10).
#[test]
fn a_guard_exit_through_races_runs_each_finally_innermost_first() {
    let src = scene(
        &format!("{POOL}var log: u16 = 0\n"),
        "  let a = spawn K in ks\n  let b = spawn K in ks\n  let c = spawn K in ks\n\
         \x20 repeat 1 {\n    race {\n      race {\n        guard let k = c else { break }\n        wait 5\n      } with {\n        wait 9\n      } finally {\n        log = log * 10 + 1\n      }\n    } with {\n      wait 9\n    } finally {\n      log = log * 10 + 2\n    }\n  }",
    );
    let r = records(&src, 1, &[]);
    assert_eq!(last(&r, &["log"]), [12]);
}

/// A guard's binder seen by a later statement of the block after a wait:
/// it is a local of the trail like any other.
#[test]
fn a_guard_binder_survives_a_wait() {
    let src = scene(
        &format!("{POOL}var got: u8 = 0\n"),
        "  let a = spawn K in ks\n  guard let k = a else { return }\n  yield\n  got = k.hp",
    );
    let r = records(&src, 2, &[]);
    assert_eq!(var(&r, "got"), [0, 4]);
    assert!(outcome(&src, 1).is_ok());
}

/// A name a guard narrowed, tested again after a wait (`if let a`), tests
/// the binding's own optional (rulings ▸ Seventy-sixth round 1): the
/// elaborator refused it as a gap until leaf `ehuf65`. A kind some `kill`
/// names may be none after the wait, so the recheck is legal.
#[test]
fn a_narrowed_name_is_rechecked_after_a_wait() {
    let src = scene(
        &format!("{POOL}var got: u8 = 0\nproc kb(k: K) {{\n  kill k\n}}\n"),
        "  let a = spawn K in ks\n  guard let a else { return }\n  yield\n  if let a {\n    got = a.hp\n  }",
    );
    let r = records(&src, 2, &[]);
    assert_eq!(var(&r, "got"), [0, 4]);
}
