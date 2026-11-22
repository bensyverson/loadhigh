//! Review rv252's probes of ad4eba78 (D-TEST-WAITS).

use ldh_diag::Severity;

fn codes(src: &str) -> Vec<String> {
    let parses = [ldh_syntax::check("t.ldh", src)];
    assert!(parses[0].errors().is_empty(), "{:?}", parses[0].errors());
    ldh_check::check(&parses)
        .diagnostics
        .iter()
        .filter(|d| d.severity == Severity::Error)
        .map(|d| format!("{} :{}:{}", d.code.name(), d.primary.line, d.primary.col))
        .collect()
}

const GAME: &str = "var n: u8 = 0\nproc p() {\n  par {\n    n = 1\n  } with {\n    n = 2\n  }\n}\n\
                    scene S {\n  loop { yield }\n}\nstart S\n";

/// F2 (a judgment for Ben): a `par` whose branches never wait is legal in
/// a proc, and a test that calls that proc checks clean and passes under
/// `ldh test` (its statements run as a proc body's, 08 Revision 1384), yet
/// the same `par` written in the test is refused as one that "cannot run
/// between ticks".
#[test]
#[ignore = "red probe: rv252 F2, a waitless par is refused in a test but runs through a proc the test calls"]
fn a_waitless_par_in_a_test_is_judged_as_in_the_proc_it_could_move_to() {
    let through_proc = format!("{GAME}test T \"x\" in S {{\n  p()\n  expect n == 2\n}}\n");
    assert!(
        codes(&through_proc).is_empty(),
        "{:?}",
        codes(&through_proc)
    );
    let written = format!(
        "{GAME}test T \"x\" in S {{\n  par {{\n    n = 1\n  }} with {{\n    n = 2\n  }}\n  expect n == 2\n}}\n"
    );
    assert!(codes(&written).is_empty(), "{:?}", codes(&written));
}

/// F3: an `await` of a name that is not declared draws D-UNKNOWN-NAME and,
/// on the same statement, D-TEST-WAITS, though nothing shows it waits (in
/// a body the unknown callee adds no second code).
#[test]
#[ignore = "red probe: rv252 F3, D-TEST-WAITS beside D-UNKNOWN-NAME at an unknown awaited callee"]
fn an_unknown_awaited_callee_in_a_test_is_reported_once() {
    let src = format!("{GAME}test T \"x\" in S {{\n  await nosuch()\n}}\n");
    let got = codes(&src);
    assert_eq!(got.len(), 1, "{got:?}");
    assert!(got[0].starts_with("D-UNKNOWN-NAME"), "{got:?}");
}
