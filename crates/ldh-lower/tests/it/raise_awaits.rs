//! Review rv167 F2 (leaf masXgF; patterns.md Errata 220): K8's raise
//! reads a handler's first wait through its `await`s, so the 65,534-tick
//! limit on a raised handler's waits (Errata 156) reaches a task's wait
//! too, the task being lowered inline in the handler.

use ldh_lower::LowerError;

use crate::support::lower_text;

/// A raised handler whose first wait is a task's `wait 65535`: the raise
/// would wrap its timer, so it is refused by name.
#[test]
fn a_raised_handlers_tasks_wait_of_65535_is_refused() {
    let text = "game P { target: dmg, edition: 1 }
var t: u8 = 0
task long() {
  wait 65535
}
scene S {
  every frame {
    t += 1
    if t == 3 { emit ping }
  }
  on ping { await long() }
  loop { yield }
}
start S
";
    match lower_text("p", text) {
        Err(LowerError::Unsupported { what, .. }) => assert!(what.contains("65,534"), "{what}"),
        other => panic!("{other:?}"),
    }
}
