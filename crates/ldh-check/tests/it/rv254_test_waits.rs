//! rv254 probes for 4fdbce6e (D-TEST-WAITS judges a race/par by whether
//! its awaits wait): the shapes that must stay refused, and the ones where
//! an await counted as not waiting must still draw some code.

use ldh_diag::{Diagnostic, Severity};

fn diagnostics(src: &str) -> Vec<Diagnostic> {
    let parses = [ldh_syntax::check("t.ldh", src)];
    assert!(
        parses[0].errors().is_empty(),
        "{src}\n{:?}",
        parses[0].errors()
    );
    ldh_check::check(&parses).diagnostics
}

fn errors(src: &str) -> Vec<String> {
    diagnostics(src)
        .iter()
        .filter(|d| d.severity == Severity::Error)
        .map(|d| {
            format!(
                "{} :{}:{} {}",
                d.code.name(),
                d.primary.line,
                d.primary.col,
                d.message
            )
        })
        .collect()
}

const GAME: &str = "var n: u8 = 0\n\
                    task pick() -> u8 {\n  wait 1\n  return 2\n}\n\
                    proc three() -> u8 {\n  return 3\n}\n\
                    scene S {\n  loop { yield }\n}\nstart S\n";

fn with_test(body: &str) -> String {
    format!("{GAME}test T \"x\" in S {{\n{body}}}\n")
}

fn refused_at_race(src: &str, stmt: &str) {
    let got = errors(src);
    assert_eq!(got.len(), 1, "{src}\n{got:#?}");
    assert!(
        got[0].starts_with("D-TEST-WAITS :14:3 ") && got[0].contains(&format!("{stmt} in test T")),
        "{src}\n{got:#?}"
    );
}

/// A waiting await nested in an `if` inside a race's branch.
#[test]
fn rv254_await_in_if_in_race_branch_is_refused() {
    let src = with_test(
        "  race {\n    if n == 0 {\n      await pick()\n    }\n  } with {\n    n = 1\n  }\n",
    );
    refused_at_race(&src, "race");
}

/// A waiting await in a race nested in a race's branch.
#[test]
fn rv254_await_in_race_in_race_is_refused() {
    let src = with_test(
        "  race {\n    race {\n      await pick()\n    } with {\n      n = 2\n    }\n  } with {\n    n = 1\n  }\n",
    );
    refused_at_race(&src, "race");
}

/// `let v = await pick()` (an AwaitExpr) in a par's branch.
#[test]
fn rv254_await_expr_in_par_branch_is_refused() {
    let src =
        with_test("  par {\n    let v = await pick()\n    n = v\n  } with {\n    n = 1\n  }\n");
    refused_at_race(&src, "par");
}

/// `await say`, `fade`, `dialog` and `menu` record no awaited user call, so
/// they wait; in a race's branch the race is refused.
#[test]
fn rv254_await_builtin_in_race_branch_is_refused() {
    for aw in [
        "await say \"HI\"",
        "await fade out 4",
        "await dialog \"HI\"",
        "let c = await menu [\"A\", \"B\"]",
    ] {
        let src = with_test(&format!(
            "  race {{\n    {aw}\n  }} with {{\n    n = 1\n  }}\n"
        ));
        refused_at_race(&src, "race");
    }
}

/// A waiting await in a race's finally is no branch; the race is accepted
/// as a race, but the await itself is still refused by the test walk (and
/// D-FINALLY-EFFECT may name it too): never checks clean.
#[test]
fn rv254_await_in_race_finally_still_draws_a_report() {
    let src = with_test(
        "  race {\n    n = 1\n  } with {\n    n = 2\n  } finally {\n    await pick()\n  }\n",
    );
    let got = errors(&src);
    assert!(
        got.iter().any(|e| e.starts_with("D-TEST-WAITS ")),
        "{src}\n{got:#?}"
    );
}

/// A race with one waiting await beside one that does not: refused.
#[test]
fn rv254_waiting_await_beside_a_nonwaiting_one_is_refused() {
    let src = with_test("  race {\n    await three()\n  } with {\n    await pick()\n  }\n");
    let got = errors(&src);
    assert!(
        got.iter().any(|e| e.starts_with("D-TEST-WAITS :14:3 ")),
        "{src}\n{got:#?}"
    );
}

/// An await whose callee resolves to a test-local name (a shadowing
/// `let`) is Callee::Unknown, so the race is not refused; some other code
/// must still refuse the program (it calls a u8).
#[test]
fn rv254_await_of_a_shadowing_local_in_race_is_refused_somehow() {
    let src = with_test("  let pick = 3\n  race {\n    await pick()\n  } with {\n    n = 1\n  }\n");
    let got = errors(&src);
    assert!(!got.is_empty(), "{src} checks clean");
}
