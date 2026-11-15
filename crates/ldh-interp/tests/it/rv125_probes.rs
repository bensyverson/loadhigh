//! Review rv125's probes of D-LET-FAULTS (`ldh_interp::constant_faults`)
//! and power-on's evaluation of every constant (consts.rs ▸
//! every_constant; 04 Revision 372, 08 Revision 371).

use ldh_diag::{Code, Diagnostic};

use crate::support::{check, input, parse_clean};

const ZERO: &str = "fn zero() -> u8 {\n  return 0\n}\n";

/// The constant faults of `src`, after asserting the checker gives no
/// error.
fn faults(src: &str) -> Vec<Diagnostic> {
    let files = parse_clean("t.ldh", src);
    let checked = check(&files);
    let errors: Vec<_> = checked
        .diagnostics
        .iter()
        .filter(|d| d.severity == ldh_diag::Severity::Error)
        .collect();
    assert!(errors.is_empty(), "checker errors: {errors:#?}");
    ldh_interp::constant_faults(&checked)
}

fn codes(ds: &[Diagnostic]) -> Vec<(Code, u32)> {
    ds.iter().map(|d| (d.code, d.primary.line)).collect()
}

/// 08 ▸ D-LET-FAULTS: every top-level constant is evaluated and one that
/// faults is a compile error from `ldh check`. A file with no `start` (a
/// module checked alone, a game half written) checks clean with the
/// checker, and its faulting constant is not reported: `Interp::ready`
/// refuses "a program without `start`" and constant_faults gives none.
#[test]
#[ignore = "rv125 red probe: a program the checker accepts but the interpreter cannot set up (no start) has no constant evaluated, so a faulting constant checks clean"]
fn a_program_without_start_still_has_its_constants_checked() {
    let ds = faults(&format!("{ZERO}let B: u8 = 10 / zero()\n"));
    assert_eq!(codes(&ds), [(Code::LetFaults, 4)], "{ds:#?}");
}

/// The same with a construct the interpreter refuses at set-up, far from
/// any constant (model.rs ▸ a scene setting it does not run, `sprites
/// cycle keep`): the whole program's constants go unevaluated.
#[test]
#[ignore = "rv125 red probe: a scene setting the interpreter does not model (sprites cycle keep) makes constant_faults give none, so a faulting constant checks clean"]
fn an_unmodelled_scene_setting_does_not_hide_a_faulting_constant() {
    let src = format!(
        "{ZERO}let B: u8 = 10 / zero()\nactor Ship 8x8 {{\n  loop {{ yield }}\n}}\nscene Main {{\n  sprites cycle keep Ship\n  loop {{ yield }}\n}}\nstart Main\n"
    );
    let ds = faults(&src);
    assert_eq!(codes(&ds), [(Code::LetFaults, 4)], "{ds:#?}");
}

/// Control for the two above: the same constant in a plain program is
/// reported.
#[test]
fn control_a_plain_program_s_faulting_constant_is_reported() {
    let src = format!(
        "{ZERO}let B: u8 = 10 / zero()\nscene Main {{\n  loop {{ yield }}\n}}\nstart Main\n"
    );
    let ds = faults(&src);
    assert_eq!(codes(&ds), [(Code::LetFaults, 4)], "{ds:#?}");
}

/// A constant that reads one the interpreter cannot compute (an array
/// rule) is never evaluated past that read, so its own fault in an operand
/// after it goes unreported, though the ROM's fold would meet it.
#[test]
#[ignore = "rv125 red probe (low): a fault after a read of an unsupported constant is hidden, so ldh check passes a constant the ROM cannot fold"]
fn a_fault_behind_a_read_of_an_unsupported_constant_is_reported() {
    let src = format!(
        "{ZERO}let W: u8[4] = [for i in 0..4: 0]\nlet A: u8 = W[0] + 10 / zero()\nscene Main {{\n  loop {{ yield }}\n}}\nstart Main\n"
    );
    let ds = faults(&src);
    assert_eq!(codes(&ds), [(Code::LetFaults, 5)], "{ds:#?}");
}

/// Before this change a game that used std.racer ran: racer's tables
/// (array rules the interpreter does not run yet) were computed at their
/// first read, and a game that never read them ran. Power-on now computes
/// them, so every game that uses std.racer stops before tick 0, and the
/// stop names no place.
#[test]
#[ignore = "rv125 red probe: every game that uses std.racer now stops at power-on on racer's array-rule tables, read or not, with no place named"]
fn a_game_using_std_racer_still_runs() {
    let src = "use std.racer\nvar x: u8 = 0\nscene S {\n  loop {\n    x += 1\n    yield\n  }\n}\nstart S\n";
    let files = parse_clean("t.ldh", src);
    let checked = check(&files);
    assert!(checked.runnable().is_some(), "{:#?}", checked.diagnostics);
    match ldh_interp::trace(&checked, &input(3, &[])) {
        Ok(records) => assert_eq!(records.len(), 3),
        Err(e) => panic!("{e}"),
    }
}
