//! A `fn` or `proc` that waits (03 ▸ Callables; 08 Revision 1366): `ldh
//! check` refuses one, D-PROC-WAITS (effects/callables.rs), where before
//! leaf fQNYYl it accepted a waiting `fn` and `ldh run` stopped here. The
//! stop stays as defense in depth, and only a forced verdict reaches it
//! (project/gotchas.md ▸ an executor guard the checker pre-empts).

use ldh_interp::RunError;

use crate::support::{check, input, not_run, parse_clean};

const HEAD: &str = "game T { target: dmg, edition: 1 }\n";

/// The fn from the task, and the proc beside it, which the same code
/// refused before this leaf.
const FN: &str = "fn f() -> u8 {\n  wait 1\n  return 1\n}\nscene S {\n  let v = f()\n  loop { yield }\n}\nstart S\n";
const PROC: &str = "proc p() -> u8 {\n  wait 1\n  return 1\n}\nscene S {\n  let v = p()\n  loop { yield }\n}\nstart S\n";

/// The callable meets the interpreter's Unsupported behind a forced
/// verdict, never a wait the callee runs in its caller's frame.
fn stops(src: &str) {
    let files = parse_clean("t.ldh", &format!("{HEAD}{src}"));
    not_run(&files, "D-PROC-WAITS");
    let mut checked = check(&files);
    checked.typed.verdict = ldh_ir::ast::Verdict::Accepted;
    match ldh_interp::trace(&checked, &input(3, &[])) {
        Err(RunError::Unsupported(u)) => {
            assert_eq!(u.what, "a fn or proc that waits or leaves its body")
        }
        other => panic!("{:?}", other.map(|r| r.len())),
    }
}

#[test]
fn a_waiting_fn_stops_the_interpreter() {
    stops(FN);
}

#[test]
fn a_waiting_proc_stops_the_interpreter() {
    stops(PROC);
}
