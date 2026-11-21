//! A `cut` body that waits (04 §7 ▸ `cut`; review rv221 F1): a body is
//! its trail's proc body, which never waits, so ldh check refuses one
//! that does, D-CUT-BODY-WAITS (cut_waits.rs). Only a forced verdict
//! reaches the interpreter's stop for it, which replaces the silent
//! truncation `run_body` once made (a body run that came back Waiting was
//! mapped to `()`, dropping the rest of the body with no report); the
//! stop is typed as a checker defect, as the house pattern has it
//! (project/gotchas.md ▸ an executor guard the checker pre-empts). The
//! ROM keeps Errata 84's reading, resuming the body at the trail's next
//! turn, as defense in depth on its side. The same code refuses a nested
//! cut (review rv221 F2), whose older stop in `try_cut` — "a `cut`
//! outside a trail's own statements" — also lives on only behind a
//! forced verdict now.

use ldh_interp::RunError;

use crate::support::{check, input, not_run, parse_clean};

const HEAD: &str = "game T { target: dmg, edition: 1 }\n";

/// Review rv221 F1's trail probe: the body waits in the trail itself,
/// which needed no task to reach.
const TRAIL: &str = "var n: u8 = 0\nscene S {\n  cut fade 2 {\n    n = 1\n    wait 1\n    n = 2\n  }\n  loop { yield }\n}\nstart S\n";

/// The same body in a task, the doorway leaf jfh0SY opened.
const TASK: &str = "var n: u8 = 0\ntask t() {\n  cut fade 2 {\n    n = 1\n    wait 1\n    n = 2\n  }\n}\nscene S {\n  await t()\n  loop { yield }\n}\nstart S\n";

/// Runs `src` with its verdict forced to Accepted, for its cut to be
/// reached: the checker refused it, so nothing else would.
fn forced(src: &str) -> Result<Vec<ldh_ir::TraceRecord>, RunError> {
    let files = parse_clean("t.ldh", &format!("{HEAD}{src}"));
    not_run(&files, "D-CUT-BODY-WAITS");
    let mut checked = check(&files);
    checked.typed.verdict = ldh_ir::ast::Verdict::Accepted;
    ldh_interp::trace(&checked, &input(8, &[]))
}

#[track_caller]
fn is_body_wait_stop(r: Result<Vec<ldh_ir::TraceRecord>, RunError>) {
    match r {
        Err(RunError::Unsupported(u)) => assert_eq!(
            u.what,
            "a cut body that waits, which D-CUT-BODY-WAITS refuses (a checker defect)"
        ),
        // Before the stop, the body was silently truncated: the run came
        // back with n 1 and the rest of the body dropped.
        other => panic!("{:?}", other.map(|r| r.len())),
    }
}

#[test]
fn a_cut_body_that_waits_in_a_trail_is_refused_and_stops_when_forced() {
    is_body_wait_stop(forced(TRAIL));
}

#[test]
fn a_cut_body_that_waits_in_a_task_is_refused_and_stops_when_forced() {
    is_body_wait_stop(forced(TASK));
}

/// Review rv221 F2: a nested cut is refused by the same code, and the
/// interpreter's older stop for it ("a `cut` outside a trail's own
/// statements", cut.rs ▸ try_cut) stays as defense in depth; the checker
/// pre-empts it now, so only a forced verdict reaches it.
#[test]
fn a_nested_cut_in_a_trail_is_refused_and_stops_when_forced() {
    let src =
        "var n: u8 = 0\nscene S {\n  cut {\n    cut { n = 2 }\n  }\n  loop { yield }\n}\nstart S\n";
    let files = parse_clean("t.ldh", &format!("{HEAD}{src}"));
    not_run(&files, "D-CUT-BODY-WAITS");
    let mut checked = check(&files);
    checked.typed.verdict = ldh_ir::ast::Verdict::Accepted;
    match ldh_interp::trace(&checked, &input(4, &[])) {
        Err(RunError::Unsupported(u)) => {
            assert_eq!(u.what, "a `cut` outside a trail's own statements")
        }
        other => panic!("{:?}", other.map(|r| r.len())),
    }
}
