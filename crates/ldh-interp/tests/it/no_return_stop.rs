//! A `fn`, `proc` or `task` with a result whose body reaches its end
//! without `return` (rulings ▸ Hundred-twenty-first round 5): ldh check
//! refuses it, D-NO-RETURN, so no checked program reaches the interpreter's
//! stop for it; behind a forced verdict the run stops there, typed as a
//! checker defect, rather than carry a value of no type on to a later
//! statement (project/gotchas.md ▸ an executor guard the checker
//! pre-empts).

use ldh_interp::RunError;

use crate::support::{check, input, not_run, parse_clean};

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
