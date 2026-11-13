//! Review rv30's probes of commit e8aa7a7 in ldh-interp: Val::Contextual
//! removed (eval.rs ▸ literal_shift, arith.rs ▸ shift), an emit's payload
//! stored as its binder's type (scheduler.rs ▸ payload), and compound
//! assignment on a literal-only local (stmts.rs ▸ untyped_compound). A
//! probe marked `#[ignore = "rv30 F<n>: …"]` asserts the correct behavior
//! and fails today; the rest pin what was checked and found sound.

use ldh_interp::RunError;
use ldh_ir::TraceRecord;

use crate::support::{input, run};

const HEAD: &str = "game T { target: dmg, edition: 1 }\n";

/// The checker's errors for `body`, and the run's outcome when there are
/// none.
fn probe(body: &str) -> (Vec<String>, Option<Result<Vec<TraceRecord>, RunError>>) {
    let src = format!("{HEAD}{body}");
    let parse = ldh_syntax::check("t.ldh", &src);
    assert!(parse.errors().is_empty(), "{body}\n{:?}", parse.errors());
    let files = vec![parse];
    let checked = crate::support::check(&files);
    let errors: Vec<String> = checked
        .diagnostics
        .iter()
        .filter(|d| d.severity == ldh_diag::Severity::Error)
        .map(|d| format!("{} {}", d.code.name(), d.message))
        .collect();
    if !errors.is_empty() {
        return (errors, None);
    }
    // Accepted by today's checker and refused by the elaborator: no typed
    // AST, so refused for the run (crate::support::no_typed_ast).
    if checked.typed.is_none() {
        return (crate::support::no_typed_ast(&files), None);
    }
    (errors, Some(run(&files, &input(1, &[]))))
}

/// The run of `body`, which must check clean.
fn outcome(body: &str) -> Result<Vec<TraceRecord>, RunError> {
    let (errors, out) = probe(body);
    assert!(errors.is_empty(), "{errors:?}");
    out.expect("a run")
}

fn records(body: &str) -> Vec<TraceRecord> {
    outcome(body).unwrap_or_else(|e| panic!("{e:?}"))
}

fn var(records: &[TraceRecord], name: &str) -> i64 {
    records.last().expect("a record").vars[name]
}

/// What THE GOAL forbids: an accepted program that stops. Either the
/// checker refuses `body`, or it runs.
#[track_caller]
fn refused_or_runs(body: &str) {
    if let (_, Some(Err(e))) = probe(body) {
        panic!("accepted, then stopped: {e:?}");
    }
}

// ---- F1, F2: literals the checker does not see as literals -----------------------

/// rv30 F1: `~0 >> n` checks clean (ldh-check rv30_probes ▸
/// a_complemented_literal_shifted_by_a_variable_is_refused), and the
/// interpreter, holding `~0` as the literal -1, stops with LITERAL_SHIFT.
/// Likewise an `if` expression of literal arms, which the checker types
/// Unknown and the interpreter evaluates to a literal. (Before e8aa7a7
/// Val::Contextual carried both to the store.)
#[test]
fn a_complemented_literal_shifted_by_a_variable_runs_or_is_refused() {
    for e in ["~0 >> n", "(if ok { 1 } else { 2 }) << n"] {
        refused_or_runs(&format!(
            "var n: u8 = 2\nvar ok: bool = true\nvar y: u8 = 9\nscene S {{\n  y = {e}\n  loop {{ yield }}\n}}\nstart S\n"
        ));
    }
}

/// rv30 F2: a binder typed by literal `emit`s only is Unknown in the
/// checker and a literal in the interpreter (scheduler.rs ▸ payload passes
/// it as it is), so `v << n` is accepted and stops with LITERAL_SHIFT.
/// Before e8aa7a7 Val::Contextual carried it to the store.
#[test]
fn an_untyped_binder_shifted_by_a_variable_runs_or_is_refused() {
    refused_or_runs(
        "var n: u8 = 2\nvar y: u8 = 9\nscene S {\n  on ping(v) {\n    y = v << n\n  }\n  emit ping(3)\n  loop { yield }\n}\nstart S\n",
    );
}

/// The same binder as a count, beside a literal: the binder is a `u8`
/// (its `emit`'s literal types it, part 12 ▸ Event payloads; rulings ▸
/// Fifty-fourth round 7), so `1 << v` is a literal shifted by a count that
/// is no constant, whose type must be written (rulings ▸ Fifty-first round
/// 7): the elaborator refuses it, and it is not run. (It ran as two exact
/// literals, 8, while the binder was untyped; leaf 52Pfen.)
#[test]
fn an_untyped_binder_as_a_count_is_refused_by_the_elaborator() {
    let (errors, out) = probe(
        "var y: u8 = 9\nscene S {\n  on ping(v) {\n    y = 1 << v\n  }\n  emit ping(3)\n  loop { yield }\n}\nstart S\n",
    );
    assert!(out.is_none());
    assert!(
        errors[0].starts_with("D-ANNOTATION-NEEDED [1]"),
        "{errors:?}"
    );
}

// ---- F3: a fixed-point literal-only local ----------------------------------------

/// rv30 F3: `var k = 1.5` is an `fx` by 03 ▸ Inference, and `k <<= n` and
/// `k << n` check clean as `fx` shifts (04 §6 shifts a fixed-point value by
/// its raw bits: 1.5 << 1 is 3.0, raw 768). The interpreter keeps `k` as
/// its fixed-point literal, which neither eval.rs ▸ literal_shift (an
/// IntLit only) nor stmts.rs ▸ untyped_compound (an IntLit only) types, so
/// arith.rs ▸ shift stops: "a shift of a value that is not an integer".
#[test]
fn a_fixed_point_literal_only_local_shifts_in_fx() {
    let compound = "var n: u8 = 1\nvar f: fx = 0\nscene S {\n  var k = 1.5\n  k <<= n\n  f = k\n  loop { yield }\n}\nstart S\n";
    assert_eq!(var(&records(compound), "f"), 768);
    let binary = "var n: u8 = 1\nvar f: fx = 0\nscene S {\n  var k = 1.5\n  f = k << n\n  loop { yield }\n}\nstart S\n";
    assert_eq!(var(&records(binary), "f"), 768);
}

/// rv30 F3's fix, by a literal count: `k <<= 1` and `k << 1` are `fx`
/// shifts too (a literal-only local is a typed value, not a literal, so
/// rulings ▸ Fifty-first round 10 does not refuse them), 1.5 << 1 is 3.0.
#[test]
fn a_fixed_point_literal_only_local_shifts_by_a_literal_count_in_fx() {
    let compound = "var f: fx = 0\nscene S {\n  var k = 1.5\n  k <<= 1\n  f = k\n  loop { yield }\n}\nstart S\n";
    assert_eq!(var(&records(compound), "f"), 768);
    let binary =
        "var f: fx = 0\nscene S {\n  var k = 1.5\n  f = k << 1\n  loop { yield }\n}\nstart S\n";
    assert_eq!(var(&records(binary), "f"), 768);
}

// ---- the side tables ---------------------------------------------------------------

/// The interpreter takes every type from the typed AST (design part 12 ▸
/// The typed AST), none from the checker's side tables: with
/// `expr_types` cleared, a typed shift and a literal-only local's
/// arithmetic run as before. (This replaced a probe that cleared the
/// table to reach eval.rs ▸ literal_shift's untyped arm, gone with the
/// port; leaf 52Pfen.)
#[test]
fn the_run_reads_no_expression_type_from_the_side_tables() {
    let src = format!(
        "{HEAD}var n: u8 = 1\nvar y: u8 = 0\nvar z: u16 = 0\nscene S {{\n  var k = 250\n  k += 5\n  y = (1 as u8) << n\n  z = k\n  loop {{ yield }}\n}}\nstart S\n"
    );
    let files = vec![ldh_syntax::check("t.ldh", &src)];
    let mut checked = crate::support::check(&files);
    checked.program.expr_types.clear();
    let r = ldh_interp::trace(&checked, &input(1, &[])).unwrap_or_else(|e| panic!("{e:?}"));
    assert_eq!((var(&r, "y"), var(&r, "z")), (2, 255));
}

// ---- F4: the parenthesized fixed-point remedy ------------------------------------

/// rv30 F4, applied: the remedy for `p = (200.0) << n` is
/// `p = ((200.0) as fx) << n`, which checks clean (`200.0 as fx` is not
/// refused, though `fx` holds -128 up to 128) and stops the run. Pinned as
/// built: no panic, a typed Unsupported. Under the elaborator the checker
/// refuses the cast: a literal cast is judged against its target (03:21;
/// part 12 Revision 8), so `(200.0) as fx` is D-LITERAL-RANGE; today's
/// checker lets it through to the run until the cut-over
/// (`ldh_check::CORE_TYPING`).
#[test]
fn the_parenthesized_fixed_remedy_stops_typed() {
    let src = "var n: u8 = 0\nvar p: px = 0\nscene S {\n  p = ((200.0) as fx) << n\n  loop { yield }\n}\nstart S\n";
    if ldh_check::CORE_TYPING {
        let (errors, _) = probe(src);
        assert_eq!(
            errors,
            ["D-LITERAL-RANGE (200.0) does not fit fx (max 127.996) in (200.0) as fx"]
        );
        return;
    }
    // Today's checker accepts it; the elaborator refuses it, so it has no
    // typed AST and is not run (it stopped with a typed Unsupported).
    let (errors, out) = probe(src);
    assert!(out.is_none());
    assert!(
        errors[0].starts_with("D-LITERAL-RANGE [(200.0)]"),
        "{errors:?}"
    );
}

// ---- sound: untyped_compound ------------------------------------------------------

/// `-|=` on a signed literal-only local saturates at its type's bound,
/// `+|=` by a typed count in the local's type, and `<<=` by a typed count
/// in the local's type (3 << 7 in `u8` is 128, into a `u16`).
#[test]
fn compound_saturation_and_shifts_on_literal_only_locals_run_in_their_type() {
    let r = records(
        "var a: i16 = 9\nvar b: u16 = 9\nvar c: u8 = 200\nvar n: u8 = 7\nvar d: u16 = 9\nscene S {\n  var k = -100\n  k -|= 100\n  a = k\n  var j = 100\n  j +|= c\n  b = j\n  var m = 3\n  m <<= n\n  d = m\n  loop { yield }\n}\nstart S\n",
    );
    assert_eq!((var(&r, "a"), var(&r, "b"), var(&r, "d")), (-128, 255, 128));
}

/// A literal-only local in a left-nested chain of shifts (eval.rs ▸
/// left_chain still reaches literal_shift through binary_rest), and an
/// immutable `let` local: `u8` shifts.
#[test]
fn a_literal_only_local_in_a_shift_chain_runs_in_its_type() {
    let r = records(
        "var n: u8 = 8\nvar o: u8 = 1\nvar y: u16 = 9\nvar z: u16 = 9\nscene S {\n  var k = 1\n  y = k << o << n\n  let h = 200\n  z = h << o\n  loop { yield }\n}\nstart S\n",
    );
    assert_eq!((var(&r, "y"), var(&r, "z")), (0, 144));
}

/// An untyped constant count is exact, and so is a literal shifted by a
/// typed constant. A typed constant in an expression, `1 << (SH + 0)`, is
/// a count that is no constant to the elaborator, which refuses the
/// literal's untyped shift (rulings ▸ Fifty-first round 7), so that
/// program is not run. (It ran as 256 by today's fold; leaf 52Pfen.)
#[test]
fn folded_constant_counts_are_exact() {
    let r = records(
        "let SH: u8 = 8\nlet T2 = 4\nvar z: u16 = 9\nvar v: u8 = 9\nscene S {\n  z = 1 << T2\n  v = 256 >> SH\n  loop { yield }\n}\nstart S\n",
    );
    assert_eq!((var(&r, "z"), var(&r, "v")), (16, 1));
    let (errors, out) = probe(
        "let SH: u8 = 8\nvar y: u16 = 9\nscene S {\n  y = 1 << (SH + 0)\n  loop { yield }\n}\nstart S\n",
    );
    assert!(out.is_none());
    assert!(
        errors[0].starts_with("D-ANNOTATION-NEEDED [1]"),
        "{errors:?}"
    );
}

// ---- sound: payload ---------------------------------------------------------------

/// A binder typed `u16` by its first `emit` holds a later literal as a
/// `u16`; one typed `fx` holds `2` as 2.0 (raw 512).
#[test]
fn an_emits_payload_takes_the_binders_type() {
    let r = records(
        "var w: u16 = 300\nvar d: u16 = 9\nvar f: fx = 0\nvar g: fx = 0\nscene S {\n  on ping(v) {\n    d = v + 65000\n  }\n  on pong(x) {\n    g = x\n  }\n  emit ping(w)\n  emit ping(7)\n  emit pong(f)\n  emit pong(2)\n  loop { yield }\n}\nstart S\n",
    );
    assert_eq!((var(&r, "d"), var(&r, "g")), (65007, 512));
}

// ---- sound: a loop inside a finally ----------------------------------------------

/// A `break` of a loop written inside a `finally` leaves that loop only:
/// the `finally` runs on, and the race's own loop is left by its branch.
#[test]
fn a_break_of_a_loop_inside_a_finally_leaves_that_loop() {
    let r = records(
        "var m: u8 = 0\nvar after: u8 = 0\nscene S {\n  loop {\n    race {\n      break\n    } with {\n      wait 9\n    } finally {\n      repeat 5 {\n        m += 1\n        if m > 1 {\n          break\n        }\n      }\n      after = m\n    }\n  }\n  loop { yield }\n}\nstart S\n",
    );
    assert_eq!((var(&r, "m"), var(&r, "after")), (2, 2));
}
