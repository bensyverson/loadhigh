//! Counts past the tick counter's range (rv25 F9, F10), beyond the probes:
//! a typed limit, never a wrapped count or a wrong name.

use super::outcome;

/// A count `ldh check` refuses since leaf `RZoSi3` (D-LITERAL-RANGE),
/// which the interpreter does not run (leaf 52Pfen: this ran it past the
/// checker and named its limit).
fn refused_count(src: &str) {
    super::not_run(src, "D-LITERAL-RANGE");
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
    refused_count(&every(1 << 32));
    refused_count(&every((1 << 32) + 1));
}

/// The largest count that fits still waits past the run.
#[test]
#[ignore = "red probe: no typed AST until the elaborator types every 4294967295 (its defect: an every count that is no number); the interpreter runs only the typed AST (leaf 52Pfen)"]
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
    refused_count(src);
}
