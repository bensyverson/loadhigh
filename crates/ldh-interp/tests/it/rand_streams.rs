//! Named `rand` streams (04 ▸ 6, `rand` streams): `bag.rand(a, b)` draws
//! from `bag`, and `rand(a, b)` from the default stream, each advancing
//! only its own (leaf hNndjM: `Builtin::Rand` carries its stream).

use ldh_ir::TraceRecord;
use ldh_tables::RandStream;

use crate::support::{input, parse_clean, run};

fn var(records: &[TraceRecord], name: &str) -> Vec<i64> {
    records.iter().map(|r| r.vars[name]).collect()
}

const SRC: &str = "game T { target: dmg, edition: 1 }
rng bag seeded 7
rng dice seeded 300
var a: u8 = 0
var b: u8 = 0
var c: u8 = 0
scene S {
  loop {
    a = bag.rand(0, 255)
    b = rand(0, 255)
    c = dice.rand(10, 20)
    yield
  }
}
start S
";

#[test]
fn each_stream_draws_its_own_sequence() {
    let r = run(&parse_clean("t.ldh", SRC), &input(4, &[])).expect("the run");
    let draws = |mut s: RandStream, lo: i16, hi: i16| -> Vec<i64> {
        (0..4).map(|_| i64::from(s.rand(lo, hi))).collect()
    };
    let bag = RandStream::new(7).expect("a seed");
    let dice = RandStream::new(300).expect("a seed");
    assert_eq!(var(&r, "a"), draws(bag, 0, 255));
    assert_eq!(var(&r, "b"), draws(RandStream::DEFAULT, 0, 255));
    assert_eq!(var(&r, "c"), draws(dice, 10, 20));
}

#[test]
fn a_streams_state_is_traced_under_its_name() {
    let r = run(&parse_clean("t.ldh", SRC), &input(1, &[])).expect("the run");
    let mut bag = RandStream::new(7).expect("a seed");
    bag.rand(0, 255);
    assert_eq!(r[0].rng["bag"], bag.state());
}
