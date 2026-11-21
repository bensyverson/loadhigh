//! A `fn`, `proc` or `task` with a result whose body reaches its end
//! without `return` (rulings ▸ Hundred-twenty-first round 5): ldh check
//! refuses it, D-NO-RETURN, and a call that only may stop the trail
//! excuses nothing (rulings ▸ Hundred-twenty-fourth round 2, question 983
//! (b)), so a checked program never reaches the interpreter's stop for it;
//! only a forced verdict does. That stop is typed as a checker defect,
//! rather than carry a value of no type on to a later statement
//! (project/gotchas.md ▸ an executor guard the checker pre-empts). A path
//! that ends in a call that never returns needs no `return`, and runs.

use ldh_interp::RunError;

use crate::support::{check, input, not_run, parse_clean, run};

const HEAD: &str = "game T { target: dmg, edition: 1 }\n";

/// Runs `src` with its verdict forced to Accepted, for two ticks.
fn forced(src: &str) -> Result<Vec<ldh_ir::TraceRecord>, RunError> {
    let files = parse_clean("t.ldh", &format!("{HEAD}{src}"));
    not_run(&files, "D-NO-RETURN");
    let mut checked = check(&files);
    checked.typed.verdict = ldh_ir::ast::Verdict::Accepted;
    ldh_interp::trace(&checked, &input(2, &[]))
}

#[track_caller]
fn is_no_return_stop(r: Result<Vec<ldh_ir::TraceRecord>, RunError>) {
    match r {
        Err(RunError::Unsupported(u)) => assert_eq!(u.what, ldh_interp::NO_RETURN),
        other => panic!("{:?}", other.map(|r| r.len())),
    }
}

#[test]
fn a_proc_reaching_its_end_stops_at_the_call() {
    is_no_return_stop(forced(
        "var got: u8 = 0\nproc f() -> u8 {\n}\nscene S {\n  got = f()\n  loop { yield }\n}\nstart S\n",
    ));
}

#[test]
fn a_task_reaching_its_end_stops_at_the_await() {
    is_no_return_stop(forced(
        "var got: u8 = 0\ntask t() -> u8 {\n  wait 1\n}\nscene S {\n  got = await t()\n  loop { yield }\n}\nstart S\n",
    ));
}

/// Question 983 (a)'s program: a fall-off behind a call that may stop the
/// trail and did not. ldh check refuses it now (question 983 (b)); forced,
/// the run still stops at the call (review rv210 F2).
#[test]
fn a_fall_off_behind_a_may_stop_call_is_refused_and_stops_when_forced() {
    is_no_return_stop(forced(
        "var got: u8 = 0\nproc fail(c: bool) {\n  if c {\n    goto Over\n  }\n}\nproc f(c: bool) -> u8 {\n  fail(c)\n}\nscene S {\n  got = f(false)\n  loop { yield }\n}\nscene Over {\n  loop { yield }\n}\nstart S\n",
    ));
}

/// A task whose last path awaits a task that never ends is accepted
/// (review rv210 F7), and runs: the await never comes back.
#[test]
fn a_task_ending_in_an_await_of_a_task_that_never_ends_runs() {
    let files = parse_clean(
        "t.ldh",
        &format!(
            "{HEAD}var got: u8 = 0\nvar beats: u8 = 0\ntask forever() {{\n  loop {{\n    beats += 1\n    wait 1\n  }}\n}}\ntask t() -> u8 {{\n  if got > 0 {{\n    return 1\n  }}\n  await forever()\n}}\nscene S {{\n  got = await t()\n  loop {{ yield }}\n}}\nstart S\n"
        ),
    );
    let records = run(&files, &input(4, &[])).expect("runs");
    let last = records.last().expect("a record");
    assert_eq!(last.vars["got"], 0);
    assert!(last.vars["beats"] > 1, "{:?}", last.vars);
}

/// A proc whose last path calls a proc that always `goto`s runs: the call
/// stops the trail, and the scene changes.
#[test]
fn a_proc_ending_in_a_call_that_never_returns_runs() {
    let files = parse_clean(
        "t.ldh",
        &format!(
            "{HEAD}var got: u8 = 0\nproc fail() {{\n  goto Over\n}}\nproc f(c: bool) -> u8 {{\n  guard c else {{\n    fail()\n  }}\n  return 1\n}}\nscene S {{\n  got = f(false)\n  loop {{ yield }}\n}}\nscene Over {{\n  loop {{ yield }}\n}}\nstart S\n"
        ),
    );
    let records = run(&files, &input(2, &[])).expect("runs");
    assert_eq!(records.last().expect("a record").scene, "Over");
}

/// The stop says it is a checker defect, not a construct the interpreter
/// does not run yet (review rv210 F2); one not built yet still says so.
#[test]
fn a_checker_defect_stop_is_worded_as_one() {
    for what in ldh_interp::CHECKER_DEFECTS {
        let e = RunError::Unsupported(ldh_interp::Unsupported::new(what, "f(false)"));
        assert_eq!(
            e.to_string(),
            format!("the interpreter stopped at {what}, at `f(false)`")
        );
        let e = RunError::Unsupported(ldh_interp::Unsupported::new(what, ""));
        assert_eq!(e.to_string(), format!("the interpreter stopped at {what}"));
    }
    let e = RunError::Unsupported(ldh_interp::Unsupported::new("this statement", "x"));
    assert_eq!(
        e.to_string(),
        "the interpreter does not run this statement yet, at `x`"
    );
}

/// Every stop ldh-interp words as a checker defect is in the list.
#[test]
fn every_checker_defect_stop_is_listed() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut found = 0;
    for entry in std::fs::read_dir(&dir).expect("ldh-interp's src") {
        let path = entry.expect("an entry").path();
        if path.extension().is_none_or(|x| x != "rs") {
            continue;
        }
        let source = std::fs::read_to_string(&path).expect("a source file");
        for (i, _) in source.match_indices("(a checker defect)\"") {
            let start = source[..i].rfind('"').expect("the literal's open quote") + 1;
            let what = &source[start..i + "(a checker defect)".len()];
            assert!(
                ldh_interp::CHECKER_DEFECTS.contains(&what),
                "{} stops with {what:?}, not in CHECKER_DEFECTS",
                path.display()
            );
            found += 1;
        }
    }
    assert_eq!(found, ldh_interp::CHECKER_DEFECTS.len());
}
