//! Rulings ▸ Fifty-first round 12 to 16: ldh-syntax parses `?.` and `??`
//! (leaf 5cLxUf), and until leaf 8vsKcW runs them the interpreter stops at
//! each with a typed Unsupported naming that leaf, never a guess: a read,
//! a default, a write and a call through a chain.

use ldh_interp::{OPTIONAL_CHAIN, RunError};

use crate::support::{input, parse_clean, run};

const HEAD: &str = "game T { target: dmg, edition: 1 }
actor K 8x8 {
  hp: u8 = 3
  loop { yield }
}
pool ks: K[2]
var x: u8 = 0
";

#[track_caller]
fn assert_stops_at_the_chain(body: &str) {
    let src =
        format!("{HEAD}scene S {{\n  spawn K in ks\n  {body}\n  loop {{ yield }}\n}}\nstart S\n");
    let files = parse_clean("t.ldh", &src);
    match run(&files, &input(2, &[])) {
        Err(RunError::Unsupported(u)) => assert_eq!(u.what, OPTIONAL_CHAIN, "{src}"),
        other => panic!("{src}\n{:?}", other.map(|r| r.len())),
    }
}

#[test]
fn a_read_through_a_chain_stops_typed() {
    assert_stops_at_the_chain("x = ks[0]?.hp ?? 0");
}

#[test]
fn a_default_stops_typed() {
    // No chain inside: the `??` alone stops it. Its left side is an
    // optional, since one that cannot be none (`x ?? 1` on a `u8`) is
    // D-NEVER-NONE since leaf 5MZetN, and this runs only checked programs.
    assert_stops_at_the_chain("let k = ks[0] ?? ks[1]");
}

#[test]
fn a_write_through_a_chain_stops_typed() {
    assert_stops_at_the_chain("ks[0]?.hp = 1");
}

#[test]
#[ignore = "red probe: no typed AST until the elaborator builds a ring call through a chain (its defect: not yet elaborated: a method of u8); the interpreter runs only the typed AST (leaf 52Pfen)"]
fn a_call_through_a_chain_stops_typed() {
    // Not a real method: the interpreter stores no ring yet, and the checker
    // does not judge a method call on a number, so any call shape stands for
    // `b?.hist.push(3)` here.
    assert_stops_at_the_chain("ks[0]?.hp.push(1)");
}
