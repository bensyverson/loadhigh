//! `pool.first` (rulings ▸ Seventy-ninth round 2): the live member in the
//! pool's lowest slot, or `none` when the pool is empty; and the actors help
//! page, whose example keeps one across a wait.

use crate::support::{input, parse_clean, run};

const HEAD: &str = "game T { target: dmg, edition: 1 }\n";

/// None while the pool is empty, then the member in slot 0; once slot 0's
/// member is killed, the one in slot 1. A spawn is live from the tick's
/// phase 5 (memory.rs ▸ Actor), so the reads follow a `yield`, as `alive`
/// and `for` see it.
#[test]
fn a_pools_first_is_its_lowest_live_member_or_none() {
    let src = format!(
        "{HEAD}var empty: bool = false\nvar a: u8 = 0\nvar b: u8 = 0\nactor Rock 8x8 {{\n  id: u8 = 0\n  loop {{ yield }}\n}}\npool rocks: Rock[3]\nscene S {{\n  empty = rocks.first == none\n  spawn Rock(id: 7) in rocks\n  spawn Rock(id: 9) in rocks\n  yield\n  if let r = rocks.first {{\n    a = r.id\n    kill r\n  }}\n  yield\n  if let r = rocks.first {{\n    b = r.id\n  }}\n  loop {{ yield }}\n}}\nstart S\n"
    );
    let files = parse_clean("t.ldh", &src);
    let r = run(&files, &input(3, &[])).unwrap_or_else(|e| panic!("{e:?}"));
    assert_eq!(r[0].vars["empty"], 1);
    assert_eq!(r[1].vars["a"], 7);
    assert_eq!(r[2].vars["b"], 9);
}

/// A pool's `count` reads its live members, which the help page prints:
/// none reserved this tick, none killed.
#[test]
fn a_pools_count_is_its_live_members() {
    let src = format!(
        "{HEAD}var n0: u8 = 9\nvar n1: u8 = 9\nvar n2: u8 = 0\nactor Rock 8x8 {{\n  loop {{ yield }}\n}}\npool rocks: Rock[3]\nscene S {{\n  n0 = rocks.count\n  spawn Rock() in rocks\n  spawn Rock() in rocks\n  n1 = rocks.count\n  yield\n  n2 = rocks.count\n  loop {{ yield }}\n}}\nstart S\n"
    );
    let files = parse_clean("t.ldh", &src);
    let r = run(&files, &input(2, &[])).unwrap_or_else(|e| panic!("{e:?}"));
    assert_eq!((r[0].vars["n0"], r[0].vars["n1"]), (0, 0));
    assert_eq!(r[1].vars["n2"], 2);
}

/// crates/ldh-help/text/topics/actors.md's example: it checks and has a
/// typed AST, and with its sprites and its `text` left out (the
/// interpreter runs neither a `sprite` item nor a `text` statement yet) it
/// runs, `a` pressed to fire shots: `shots.first` kept across the wait,
/// then unwrapped.
#[test]
fn the_actors_help_pages_example_types_and_runs() {
    let page = include_str!("../../../ldh-help/text/topics/actors.md");
    let start = page.find("```ldh\n").expect("the page's example") + "```ldh\n".len();
    let end = start + page[start..].find("```").expect("the example's end");
    let example = &page[start..end];
    let files = parse_clean("actors.ldh", example);
    assert!(
        crate::support::check(&files).runnable().is_some(),
        "no typed AST"
    );
    let spriteless: String = example
        .lines()
        .filter(|l| !l.starts_with("sprite ") && !l.trim_start().starts_with("text "))
        .map(|l| l.replace(" sprite dot", "").replace(" sprite ship", "") + "\n")
        .collect();
    assert!(!spriteless.contains("sprite"), "{spriteless}");
    let files = parse_clean("actors.ldh", &spriteless);
    let a: &[ldh_ir::Button] = &[ldh_ir::Button::A];
    let keys = [(5, a), (6, &[][..]), (40, a), (41, &[][..])];
    let r = run(&files, &input(90, &keys)).unwrap_or_else(|e| panic!("{e:?}"));
    assert_eq!(r.len(), 90);
}

/// A pool parameter's `count` and `first` read the pool the caller passed
/// (03 ▸ Pool parameters; rulings ▸ Seventy-ninth round 2).
#[test]
fn a_pool_parameters_count_and_first_read_the_pool_passed() {
    let src = format!(
        "{HEAD}var n: u8 = 0\nvar m: u8 = 0\nvar f: u8 = 0\nactor Rock 8x8 {{\n  id: u8 = 0\n  loop {{ yield }}\n}}\npool rocks: Rock[3]\npool stones: Rock[3]\nproc tally(of: pool Rock) -> u8 {{\n  return of.count\n}}\nproc lowest(of: pool Rock) -> u8 {{\n  if let r = of.first {{\n    return r.id\n  }}\n  return 0\n}}\nscene S {{\n  spawn Rock(id: 4) in rocks\n  spawn Rock(id: 5) in rocks\n  spawn Rock(id: 6) in stones\n  yield\n  n = tally(rocks)\n  m = tally(stones)\n  f = lowest(stones)\n  loop {{ yield }}\n}}\nstart S\n"
    );
    let files = parse_clean("t.ldh", &src);
    let r = run(&files, &input(2, &[])).unwrap_or_else(|e| panic!("{e:?}"));
    assert_eq!((r[1].vars["n"], r[1].vars["m"], r[1].vars["f"]), (2, 1, 6));
}
