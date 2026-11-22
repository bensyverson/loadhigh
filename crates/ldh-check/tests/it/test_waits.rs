//! D-TEST-WAITS (leaf `OQYSd0`, review rv250 F2): a test's statements run
//! between ticks, outside every trail (03 Revision 1369), and a test lets
//! ticks pass only with its own statements (`tick`, `press`, `hold`,
//! `expect within`), so every form that waits written in a test is refused
//! at the statement: a `wait` of every kind, `yield`, an `await` of a task
//! that waits or of `say`, `menu`, `dialog` or `fade`, a `cut`, and a
//! `race` or `par`, one whose branches hold no wait included (it runs on
//! the tick's walk, as in a cut body, D-CUT-BODY-WAITS). `ldh check`
//! accepted all of them and `ldh test` then stopped each test with "the
//! interpreter does not run a test body that waits or leaves its block
//! yet". An `await` that does not wait is another code's alone: on a proc,
//! a fn or a built-in D-AWAIT-NOT-TASK's, on a task that never waits
//! D-TASK-NEVER-WAITS's.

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

/// Every error as `CODE :line:col message | remedy`.
fn errors(src: &str) -> Vec<String> {
    diagnostics(src)
        .iter()
        .filter(|d| d.severity == Severity::Error)
        .map(|d| {
            format!(
                "{} :{}:{} {} | {}",
                d.code.name(),
                d.primary.line,
                d.primary.col,
                d.message,
                d.remedy.as_deref().unwrap_or("")
            )
        })
        .collect()
}

fn codes(src: &str) -> Vec<String> {
    diagnostics(src)
        .iter()
        .filter(|d| d.severity == Severity::Error)
        .map(|d| d.code.name().to_owned())
        .collect()
}

/// A task that waits, a proc, and a scene for a test
/// to run in; the test's body starts on line 14.
const GAME: &str = "var n: u8 = 0\n\
                    task pick() -> u8 {\n  wait 1\n  return 2\n}\n\
                    proc three() -> u8 {\n  return 3\n}\n\
                    scene S {\n  loop { yield }\n}\nstart S\n";

fn with_test(body: &str) -> String {
    format!("{GAME}test T \"x\" in S {{\n{body}}}\n")
}

const REMEDY: &str =
    "let ticks pass with tick N, press or hold, and leave the waits to the game's scripts";

fn refused(line: usize, col: usize, stmt: &str) -> String {
    format!(
        "D-TEST-WAITS :{line}:{col} {stmt} in test T waits, and a test's statements run between ticks, outside every trail | {REMEDY}"
    )
}

#[test]
fn each_waiting_form_in_a_test_is_refused_once_at_the_statement() {
    for (body, stmt) in [
        ("  wait 1\n", "wait 1"),
        ("  wait press a\n", "wait press a"),
        ("  wait release a\n", "wait release a"),
        ("  wait until n == 1\n", "wait until n == 1"),
        ("  yield\n", "yield"),
        ("  await pick()\n", "await pick()"),
        ("  await say \"HI\"\n", "await say \"HI\""),
        ("  await dialog \"HI\"\n", "await dialog \"HI\""),
        ("  await fade out 4\n", "await fade out 4"),
        ("  cut {\n    n = 1\n  }\n", "cut"),
        (
            "  race {\n    wait 1\n  } with {\n    wait 2\n  }\n",
            "race",
        ),
    ] {
        let src = with_test(body);
        assert_eq!(errors(&src), [refused(14, 3, stmt)], "{src}");
    }
}

/// An `await` inside a statement is named from its keyword.
#[test]
fn an_await_inside_a_statement_is_refused_at_the_await() {
    let src = with_test("  let v = await pick()\n  expect v == 2\n");
    assert_eq!(errors(&src), [refused(14, 11, "await pick()")], "{src}");
    let src = with_test("  let c = await menu [\"A\", \"B\"]\n");
    assert_eq!(
        errors(&src),
        [refused(14, 11, "await menu [\"A\", \"B\"]")],
        "{src}"
    );
}

/// A `race` or `par` whose branches hold no wait is accepted in a test, as
/// in a proc body (08 Revision 1384; rv252 F2 reversed Revision 1460's
/// second wording): the same statement checks clean in a proc the test
/// calls. One whose branches wait stays refused, with the first wording.
#[test]
fn a_race_or_par_with_no_wait_is_accepted_and_one_that_waits_is_refused() {
    for body in [
        "  par {\n    n = 1\n  } with {\n    n = 2\n  }\n",
        "  race {\n    n = 1\n  } with {\n    n = 2\n  }\n",
    ] {
        let src = with_test(body);
        assert_eq!(errors(&src), Vec::<String>::new(), "{src}");
    }
    let src = with_test("  par {\n    wait 1\n  } with {\n    n = 2\n  }\n");
    assert_eq!(errors(&src), [refused(14, 3, "par")], "{src}");
}

/// A race's branch's `await` waits only as the await alone would: one of
/// an unknown callee is D-UNKNOWN-NAME's alone, and one of a proc
/// D-AWAIT-NOT-TASK's alone, so the race beside them is not refused too
/// (tw83's loose end, session 83: `holds_wait` counted any await).
#[test]
fn a_race_whose_only_await_does_not_wait_is_not_refused() {
    for (body, code) in [
        (
            "  race {\n    await nosuch()\n  } with {\n    n = 1\n  }\n",
            "D-UNKNOWN-NAME",
        ),
        (
            "  par {\n    await three()\n  } with {\n    n = 1\n  }\n",
            "D-AWAIT-NOT-TASK",
        ),
    ] {
        let src = with_test(body);
        assert_eq!(codes(&src), [code], "{:#?}", errors(&src));
    }
}

/// A wait nested in a test's `if`, loop or `match` is in the test too.
#[test]
fn a_wait_nested_in_a_tests_block_is_refused() {
    for body in [
        "  if n == 0 {\n    wait 1\n  }\n",
        "  repeat 2 {\n    wait 1\n  }\n",
        "  for i in 0..2 {\n    wait 1\n  }\n",
        "  while n == 0 {\n    wait 1\n  }\n",
        "  match n {\n    _ => {\n      wait 1\n    }\n  }\n",
    ] {
        let src = with_test(body);
        let got = errors(&src);
        assert_eq!(got.len(), 1, "{src}\n{got:#?}");
        assert!(
            got[0].starts_with("D-TEST-WAITS ") && got[0].contains(" wait 1 in test T waits"),
            "{src}\n{got:#?}"
        );
    }
}

/// A statement that waits is reported once, not again at each wait inside
/// it: the race's branches' waits are legal once the race moves into a
/// script. A cut's body is still a cut body, so a wait in it is also
/// D-CUT-BODY-WAITS's.
#[test]
fn the_waits_inside_a_refused_statement_are_not_reported_again() {
    let race = with_test("  race {\n    wait 1\n  } with {\n    await pick()\n  }\n");
    assert_eq!(codes(&race), ["D-TEST-WAITS"], "{:#?}", errors(&race));

    let cut = with_test("  cut {\n    wait 1\n  }\n");
    assert_eq!(
        codes(&cut),
        ["D-TEST-WAITS", "D-CUT-BODY-WAITS"],
        "{:#?}",
        errors(&cut)
    );
}

/// Each waiting statement of a test is reported, in each test.
#[test]
fn each_wait_in_each_test_is_reported() {
    let src = format!(
        "{GAME}test A \"a\" in S {{\n  wait 1\n  tick 1\n  yield\n}}\n\
         test B \"b\" {{\n  wait press a\n}}\n"
    );
    let got = errors(&src);
    assert_eq!(got.len(), 3, "{got:#?}");
    assert!(got[0].contains("wait 1 in test A waits"), "{got:#?}");
    assert!(got[1].contains("yield in test A waits"), "{got:#?}");
    assert!(got[2].contains("wait press a in test B waits"), "{got:#?}");
}

/// What must still hold: a test's own statements let ticks pass and check
/// clean; an `await` that does not wait is its own code's alone; a proc a
/// test calls stays legal; and a wait in a script, a task or a race outside
/// a test is untouched.
#[test]
fn the_neighbors_of_the_rule_stay_as_they_were() {
    let own = with_test(
        "  tick 1\n  press a\n  hold right for 3\n  release right\n  expect within 3: n == 0\n  let v = three()\n  expect v == 3\n",
    );
    assert!(errors(&own).is_empty(), "{:#?}", errors(&own));

    let on_proc = with_test("  let v = await three()\n");
    assert_eq!(
        codes(&on_proc),
        ["D-AWAIT-NOT-TASK"],
        "{:#?}",
        errors(&on_proc)
    );

    // (`await rand` also draws D-ANNOTATION-NEEDED, annotated or not.)
    let on_builtin = codes(&with_test("  let v: u8 = await rand(0, 1)\n"));
    assert!(
        on_builtin.iter().any(|c| c == "D-AWAIT-NOT-TASK")
            && !on_builtin.iter().any(|c| c == "D-TEST-WAITS"),
        "{on_builtin:?}"
    );

    let never = format!(
        "task now() -> u8 {{\n  return 3\n}}\n{}",
        with_test("  let v = await now()\n  expect v == 3\n")
    );
    assert_eq!(
        codes(&never),
        ["D-TASK-NEVER-WAITS"],
        "{:#?}",
        errors(&never)
    );

    let scripts = "var n: u8 = 0\n\
                   task pick() -> u8 {\n  wait 1\n  return 2\n}\n\
                   scene S {\n  let v = await pick()\n  race {\n    wait 1\n  } with {\n    n = 1\n  }\n  cut {\n    n = 2\n  }\n  wait press a\n  loop { yield }\n}\nstart S\n\
                   test T \"x\" in S {\n  tick 3\n}\n";
    assert!(errors(scripts).is_empty(), "{:#?}", errors(scripts));
}

/// `text` in a variable font waits, but in a test it is
/// D-VARIABLE-FONT-NO-WAIT's alone, as in a cut body.
#[test]
fn a_variable_font_text_in_a_test_is_not_this_codes() {
    let src = format!(
        "font talk variable from \"assets/fonts/talk.yaff\"\n{}",
        with_test("  text \"a\" at (0, 0) font talk\n")
    );
    assert!(
        !codes(&src).iter().any(|c| c == "D-TEST-WAITS"),
        "{:#?}",
        errors(&src)
    );
}
