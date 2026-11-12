//! Recursion paths the depth guard must charge (rv25 F1, F8; depth.rs):
//! each program passes `ldh check` (the nested `finally` bodies draw only
//! D-FINALLY-EFFECT, since question 365), and must run or stop with
//! `Limit::Depth`, never overflow the 2 MiB test thread (an overflow
//! aborts the binary with no FAILED line; grep a run for `has
//! overflowed`).

use ldh_interp::{Limit, RunError};
use ldh_ir::Button::A;

use super::outcome;

/// Whether `body` (after the head) parses and checks with no error.
fn checks_clean(body: &str) -> bool {
    let src = format!("{}{body}", super::HEAD);
    let parse = ldh_syntax::check("t.ldh", &src);
    if !parse.errors().is_empty() {
        return false;
    }
    !ldh_check::check(&[parse])
        .diagnostics
        .iter()
        .any(|d| d.severity == ldh_diag::Severity::Error)
}

/// The run of `body` ran, or stopped at the depth guard.
fn runs_or_stops_at_the_guard(body: &str, ticks: u32, keys: &[(u32, &[ldh_ir::Button])]) {
    match outcome(body, ticks, keys) {
        Ok(_)
        | Err(RunError::Limit {
            limit: Limit::Depth,
            ..
        }) => {}
        Err(e) => panic!("{e:?}"),
    }
}

/// A scene whose press handler starts `levels` nested `emit`s, the last
/// handler evaluating `expr` into `x`.
fn emit_chain_then(levels: usize, expr: &str) -> String {
    let mut handlers = String::new();
    for i in 0..levels {
        handlers.push_str(&format!("  on e{i} {{\n    emit e{}\n  }}\n", i + 1));
    }
    handlers.push_str(&format!("  on e{levels} {{\n    x = {expr}\n  }}\n"));
    format!(
        "fn g(v: i8) -> i8 {{ return v }}\nvar v: i8 = 0\nvar x: i8 = 0\nscene S {{\n  on press a {{\n    emit e0\n  }}\n{handlers}  loop {{ yield }}\n}}\nstart S\n"
    )
}

/// The deepest nesting of each kind `ldh check` accepts (calls 255, a
/// right-nested sum, casts, built-in calls) at the bottom of 63 nested
/// `emit`s.
fn deep_expressions() -> [String; 4] {
    let n = 250;
    [
        format!("{}v{}", "g(".repeat(255), ")".repeat(255)),
        // Each level is a sum and a parenthesis, two of the checker's 256.
        format!("{}v{}", "v + (".repeat(125), ")".repeat(125)),
        format!("{}v{}", "(".repeat(125), " as i8)".repeat(125)),
        format!("{}v{}", "min(".repeat(n), ", v)".repeat(n)),
    ]
}

#[test]
fn the_emit_chains_with_deep_expressions_check_clean() {
    for e in deep_expressions() {
        assert!(checks_clean(&emit_chain_then(63, &e)), "{}", &e[..10]);
    }
}

/// F1 beyond its probe: each `emit` level is charged, so any deep
/// expression below 63 of them stops at the guard or runs. (The probe's
/// left-nested sums no longer nest at all: eval.rs ▸ left_chain.)
#[test]
fn deep_expressions_at_the_bottom_of_an_emit_chain_do_not_overflow() {
    for e in deep_expressions() {
        match outcome(&emit_chain_then(63, &e), 2, &[(1, &[A])]) {
            Ok(_)
            | Err(RunError::Limit {
                limit: Limit::Depth,
                ..
            }) => {}
            // At its own depth limit the checker leaves the innermost name
            // unresolved (rv22::limits ▸ runs_or_meets_the_checker_gap).
            Err(RunError::Unsupported(u)) if u.what == "a name the interpreter cannot read yet" => {
            }
            Err(e) => panic!("{e:?}"),
        }
    }
}

/// The checker's longest sum, left-nested, runs below 63 `emit`s.
#[test]
fn a_long_left_sum_at_the_bottom_of_an_emit_chain_runs() {
    let e = format!("v{}", " + v".repeat(1000));
    let r = outcome(&emit_chain_then(63, &e), 2, &[(1, &[A])]).expect("the run");
    assert_eq!(r[1].vars["x"], 0);
}

/// The folded chain keeps the recursive walk's meaning: left to right,
/// each `&&` and `||` short-circuiting where it stands.
#[test]
fn a_left_chain_folds_left_to_right_and_short_circuits() {
    let src = "var z: u8 = 0
var d: i8 = 0
var ok: bool = false
scene S {
  d = 10 - 3 - 2
  ok = false && 1 / z == 0 || true
  loop { yield }
}
start S
";
    let r = super::records(src, 1, &[]);
    assert_eq!((r[0].vars["d"], r[0].vars["ok"]), (5, 1));
}

/// `n` races nested in `finally` bodies, each exited by its first
/// branch's `goto`, so each `finally` runs inside the one around it
/// (race.rs ▸ run_finally).
fn nested_finally(n: usize) -> String {
    let mut body = String::from("x = 1");
    for _ in 0..n {
        body = format!("race {{\ngoto T\n}} with {{\nwait 9\n}} finally {{\n{body}\n}}");
    }
    format!(
        "var x: u8 = 0\nscene S {{\n{body}\nloop {{ yield }}\n}}\nscene T {{\nloop {{ yield }}\n}}\nstart S\n"
    )
}

/// The run of `body`, which `ldh check` refuses only with D-FINALLY-EFFECT
/// (a race nested in a `finally` waits, and its `goto` leaves; question
/// 365, leaf `ItxAsF`), past the checker.
fn finally_outcome(body: &str, ticks: u32) -> Result<Vec<ldh_ir::TraceRecord>, RunError> {
    let files = crate::support::parse_clean("t.ldh", &format!("{}{body}", super::HEAD));
    crate::support::run_refused_all(
        &files,
        &crate::support::input(ticks, &[]),
        "D-FINALLY-EFFECT",
    )
}

#[test]
fn nested_finally_bodies_are_refused_only_for_their_effects() {
    assert!(!checks_clean(&nested_finally(250)));
    finally_outcome(&nested_finally(2), 1).expect("the run");
}

#[test]
fn deeply_nested_finally_bodies_do_not_overflow() {
    match finally_outcome(&nested_finally(250), 2) {
        Ok(_)
        | Err(RunError::Limit {
            limit: Limit::Depth,
            ..
        }) => {}
        Err(e) => panic!("{e:?}"),
    }
}

/// A few nested `finally` bodies run, innermost last.
#[test]
fn a_few_nested_finally_bodies_run() {
    let r = finally_outcome(&nested_finally(10), 2).expect("the run");
    assert_eq!(r[0].vars["x"], 1);
}

/// `n` kinds, each with a field whose default calls a proc that spawns the
/// next kind (lifecycle.rs ▸ spawn and start_fields on the stack at each
/// level).
fn spawn_chain(n: usize) -> String {
    let mut src = String::new();
    for i in 0..n {
        src.push_str(&format!(
            "proc mk{i}() -> u8 {{\n  spawn K{i}\n  return 1\n}}\nactor K{i} 8x8 {{\n  w: u8 = mk{}()\n  loop {{ yield }}\n}}\n",
            i + 1
        ));
    }
    src.push_str(&format!(
        "proc mk{n}() -> u8 {{\n  return 1\n}}\nscene S {{\n  spawn K0\n  loop {{ yield }}\n}}\nstart S\n"
    ));
    src
}

#[test]
fn the_spawn_chain_checks_clean() {
    assert!(checks_clean(&spawn_chain(300)));
}

#[test]
fn a_long_spawn_chain_through_defaults_does_not_overflow() {
    runs_or_stops_at_the_guard(&spawn_chain(300), 1, &[]);
}

/// A short chain spawns every kind in one tick.
#[test]
fn a_short_spawn_chain_through_defaults_runs() {
    let r = outcome(&spawn_chain(10), 1, &[]).expect("the run");
    assert_eq!(r[0].actors.len(), 10);
}

/// A scene whose press handler starts `levels` nested `emit`s; the last
/// handler starts `races` nested races in a race's first branch, and its
/// second branch's `goto` aborts them all, so the abort's recursion
/// (race.rs ▸ abort) and each level's `finally` run at the bottom of the
/// emit chain.
fn emit_then_abort(levels: usize, races: usize) -> String {
    let mut body = String::from("wait 50");
    for _ in 0..races {
        body = format!("race {{\n{body}\n}} with {{\nwait 60\n}} finally {{\nx = 1\n}}");
    }
    let mut handlers = String::new();
    for i in 0..levels {
        handlers.push_str(&format!("  on e{i} {{\n    emit e{}\n  }}\n", i + 1));
    }
    handlers.push_str(&format!(
        "  on e{levels} {{\n    race {{\n{body}\n    }} with {{\n      goto T\n    }}\n  }}\n"
    ));
    format!(
        "var x: u8 = 0\nscene S {{\n  on press a {{\n    emit e0\n  }}\n{handlers}  loop {{ yield }}\n}}\nscene T {{\n  loop {{ yield }}\n}}\nstart S\n"
    )
}

#[test]
fn the_emit_then_abort_programs_check_clean() {
    assert!(checks_clean(&emit_then_abort(60, 150)));
}

#[test]
fn an_abort_at_the_bottom_of_an_emit_chain_does_not_overflow() {
    runs_or_stops_at_the_guard(&emit_then_abort(60, 150), 2, &[(1, &[A])]);
}
