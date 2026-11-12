//! Counts past the tick counter's range (rv25 F9, F10), beyond the probes:
//! a typed limit, never a wrapped count or a wrong name.

use ldh_interp::{Limit, RunError};

use super::outcome;

/// The limit a program stops with, for a count `ldh check` refuses since
/// leaf `RZoSi3` (D-LITERAL-RANGE), run past the checker.
fn refused_limit_of(src: &str, ticks: u32) -> Limit {
    match super::refused(src, ticks, "D-LITERAL-RANGE") {
        Err(RunError::Limit { limit, .. }) => limit,
        other => panic!("expected a limit, got {:?}", other.map(|_| ())),
    }
}

fn every(count: u64) -> String {
    format!(
        "var n: u8 = 0\nscene S {{\n  every {count} {{\n    n += 1\n  }}\n  loop {{ yield }}\n}}\nstart S\n"
    )
}

/// `every 4294967296` ran as `every 0` (EveryZero); `every 4294967297` as
/// `every 1`.
#[test]
fn an_every_past_u32_stops_with_count_too_large() {
    assert_eq!(refused_limit_of(&every(1 << 32), 2), Limit::CountTooLarge);
    assert_eq!(
        refused_limit_of(&every((1 << 32) + 1), 2),
        Limit::CountTooLarge
    );
}

/// The largest count that fits still waits past the run.
#[test]
fn an_every_of_u32_max_waits() {
    let r = outcome(&every(u32::MAX as u64), 3, &[]).expect("the run");
    assert!(r.iter().all(|t| t.vars["n"] == 0));
}

#[test]
fn a_wait_past_u32_stops_with_count_too_large() {
    let src = "var k: u8 = 0
scene S {
  wait 4294967296
  k = 1
}
start S
";
    assert_eq!(refused_limit_of(src, 2), Limit::CountTooLarge);
}
