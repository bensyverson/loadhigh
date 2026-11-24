//! `self` as a value (leaf `av7bXi`, item 3): an actor's own reference
//! passed to a proc or task, held in a place, or taken inside a `for`
//! over another actor group, where the base is the item and `self` is the
//! saved one. The backend refused every one as "a use of `self`"; the
//! interpreter is the reference, each program's trace compared with it.

use crate::rv114_probes::{must_agree, ticks};

const HEAD: &str = "game G { target: dmg, edition: 1 }\nprotocol Count { n: u8 }\n";

/// A proc's argument (a reference passed as its address).
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_self_passed_to_a_proc_agrees() {
    let src = format!(
        "{HEAD}proc bump(c: Count) {{\n  c.n += 1\n}}\nactor Ticker: Count 8x8 {{\n  n: u8 = 0\n  loop {{\n    bump(self)\n    bump(self)\n    yield\n  }}\n}}\nscene S {{\n  let t = spawn Ticker(pos: (8, 8)) else {{ goto S }}\n  loop {{ yield }}\n}}\nstart S\n"
    );
    must_agree("self-proc", &src, &ticks(6));
}

/// A task's optional-protocol argument, awaited across a tick.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_self_passed_to_a_task_agrees() {
    let src = format!(
        "{HEAD}task twice(who: Count?) {{\n  if let c = who {{ c.n += 1 }}\n  yield\n  if let c = who {{ c.n += 2 }}\n}}\nactor Ticker: Count 8x8 {{\n  n: u8 = 0\n  loop {{\n    await twice(self)\n    yield\n  }}\n}}\nscene S {{\n  let t = spawn Ticker(pos: (8, 8)) else {{ goto S }}\n  loop {{ yield }}\n}}\nstart S\n"
    );
    must_agree("self-task", &src, &ticks(8));
}

/// Two pooled actors, each passing its own `self`: the base moves with
/// the slot, so each bumps its own count.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_self_in_pooled_actors_names_each_its_own_slot() {
    let src = format!(
        "{HEAD}proc bump(c: Count, by: u8) {{\n  c.n += by\n}}\nactor Ticker: Count 8x8 {{\n  n: u8 = 0\n  by: u8 = 1\n  loop {{\n    bump(self, by)\n    yield\n  }}\n}}\npool ts: Ticker[2]\nscene S {{\n  spawn Ticker(pos: (8, 8), by: 1) in ts else {{ goto S }}\n  spawn Ticker(pos: (24, 8), by: 5) in ts else {{ goto S }}\n  loop {{ yield }}\n}}\nstart S\n"
    );
    must_agree("self-pooled", &src, &ticks(6));
}

/// Inside a `for` over another group the base is the item: `self` is
/// the saved base, and a bump of it is its own.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_self_inside_a_for_agrees() {
    let src = format!(
        "{HEAD}proc bump(c: Count) {{\n  c.n += 1\n}}\nactor Mote: Count 8x8 {{\n  n: u8 = 0\n  loop {{ yield }}\n}}\nactor Boss: Count 8x8 {{\n  n: u8 = 0\n  loop {{\n    for m in motes {{\n      bump(self)\n      bump(m)\n    }}\n    yield\n  }}\n}}\npool motes: Mote[3]\nscene S {{\n  spawn Boss(pos: (8, 8)) else {{ goto S }}\n  spawn Mote(pos: (24, 8)) in motes else {{ goto S }}\n  spawn Mote(pos: (40, 8)) in motes else {{ goto S }}\n  loop {{ yield }}\n}}\nstart S\n"
    );
    must_agree("self-for", &src, &ticks(6));
}

/// `self` kept in a var, read from the scene: a stored reference, here
/// the address alone since no actor ends (lowering refs.rs).
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_self_stored_in_a_var_agrees() {
    let src = format!(
        "{HEAD}var last: Count? = none\nactor Ticker: Count 8x8 {{\n  n: u8 = 0\n  last = self\n  loop {{ yield }}\n}}\nscene S {{\n  let t = spawn Ticker(pos: (8, 8)) else {{ goto S }}\n  loop {{\n    if let c = last {{ c.n += 3 }}\n    yield\n  }}\n}}\nstart S\n"
    );
    must_agree("self-stored", &src, &ticks(8));
}

/// A handler's `self`: the same base as the script's.
#[test]
fn self_in_a_handler_agrees() {
    let src = format!(
        "{HEAD}proc bump(c: Count) {{\n  c.n += 1\n}}\nactor Ticker: Count 8x8 {{\n  n: u8 = 0\n  on press a {{ bump(self) }}\n  loop {{ yield }}\n}}\nscene S {{\n  let t = spawn Ticker(pos: (8, 8)) else {{ goto S }}\n  loop {{ yield }}\n}}\nstart S\n"
    );
    let input = r#"{"ticks": 8, "keys": [[3, ["a"]], [4, []], [5, ["a"]], [6, []]], "pokes": []}"#;
    must_agree("self-handler", &src, input);
}
