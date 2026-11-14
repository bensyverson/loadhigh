//! The constructs the frozen Pong and platformer programs use beyond the
//! order cases (leaf qNbiK8, stage 1): assets, `play`, `text` and
//! `center`, a spawn's `else`, records, `match`, tasks and `await`, named
//! `suspend`, recycling pools; then stage 2's collisions by hitbox.

use ldh_ir::{Button, TraceRecord};

use crate::support::{input, parse_clean, run};

const HEAD: &str = "game T { target: dmg, edition: 1 }\n";

fn records(body: &str, ticks: u32, keys: &[(u32, &[Button])]) -> Vec<TraceRecord> {
    let files = parse_clean("t.ldh", &format!("{HEAD}{body}"));
    run(&files, &input(ticks, keys)).unwrap_or_else(|e| panic!("{e:?}\n{body}"))
}

/// The last record's value of each `var` named.
fn last(r: &[TraceRecord], names: &[&str]) -> Vec<i64> {
    let x = r.last().expect("a record");
    names.iter().map(|n| x.vars[*n]).collect()
}

/// A scene whose script is `stmts`, then waits.
fn scene(decls: &str, stmts: &str) -> String {
    format!("{decls}scene S {{\n{stmts}\n  loop {{ yield }}\n}}\nstart S\n")
}

/// A sprite and sound effects are declarations the trace does not show;
/// `play` changes no traced state, and the statements after it run.
#[test]
fn assets_and_play_run() {
    let src = scene(
        "sprite dot 8x8 (a)\nsfx blip\nvar n: u8 = 0\n\
         actor A 8x8 sprite dot {\n  every frame { n += 1 }\n}\n",
        "  spawn A\n  play blip\n  n += 10",
    );
    let r = records(&src, 2, &[]);
    assert_eq!(last(&r, &["n"]), [11]);
}

/// `text` and std's `center` draw nothing the trace compares for a program
/// with no write queue, and the script runs past them.
#[test]
fn text_and_center_run() {
    let src = scene(
        "var n: u8 = 1\n",
        "  text \"N {n}\" at (1, 0)\n  center(\"HI\", 8)\n  n = 2",
    );
    let r = records(&src, 1, &[]);
    assert_eq!(last(&r, &["n"]), [2]);
}

// Records (03 ▸ Records).

const RECORDS: &str = "record Cell { x: u8 = 1, y: u8 = 2 }\n\
                       record Box { at: Cell = Cell(), hits: u8 = 0, live: bool = true }\n";

/// A record built with its defaults and named arguments, read field by
/// field, nested records included.
#[test]
fn a_record_is_built_and_read() {
    let src = scene(
        &format!("{RECORDS}var a: u8 = 0\nvar b: u8 = 0\nvar c: u8 = 0\n"),
        "  let k = Box(hits: 5)\n  a = k.hits\n  b = k.at.y\n  let d = Cell(y: 9)\n  c = d.x + d.y",
    );
    assert_eq!(last(&records(&src, 1, &[]), &["a", "b", "c"]), [5, 2, 10]);
}

/// A record's field is a place: assigned directly, through a nested
/// record, and through an `inout` parameter; a `fn` returns one.
#[test]
fn a_records_fields_are_places() {
    let src = scene(
        &format!(
            "{RECORDS}var a: u8 = 0\nvar b: u8 = 0\nvar c: u8 = 0\n\
             proc bump(inout k: Box) {{ k.hits += 1\n  k.at.x = 7 }}\n\
             fn make(n: u8) -> Cell {{ return Cell(x: n) }}\n"
        ),
        "  var k = Box()\n  k.hits = 3\n  bump(&k)\n  a = k.hits\n  b = k.at.x\n  c = make(4).x",
    );
    assert_eq!(last(&records(&src, 1, &[]), &["a", "b", "c"]), [4, 7, 4]);
}

/// A record field of an actor is traced flattened, `body.at.x`, and a
/// `let` record global is a constant.
#[test]
fn an_actors_record_field_is_traced_flat() {
    let src = scene(
        &format!(
            "{RECORDS}let START = Cell(x: 3)\n\
             actor A 8x8 {{\n  body: Box = Box(at: START)\n  every frame {{ body.hits += 1 }}\n}}\n"
        ),
        "  spawn A",
    );
    let r = records(&src, 3, &[]);
    let f = &r[2].actors[0].fields;
    assert_eq!(
        (
            f["body.at.x"],
            f["body.at.y"],
            f["body.hits"],
            f["body.live"]
        ),
        (3, 2, 2, 1)
    );
}

// `match` statements (03 ▸ match).

/// The first arm whose pattern matches and whose guard holds runs:
/// members, numbers, a binder with a guard, and `_`.
#[test]
fn match_runs_the_first_arm_that_matches() {
    let src = scene(
        "enum Mode { idle, run, jump }\nvar a: u8 = 0\nvar b: u8 = 0\nvar c: u8 = 0\n\
         fn pick(n: u8) -> u8 {\n  match n {\n    0 => { return 10 }\n    k if k > 5 => { return k }\n    _ => { return 1 }\n  }\n}\n",
        "  let m = Mode.run\n  match m {\n    .idle => { a = 1 }\n    .run => { a = 2 }\n    .jump => { a = 3 }\n  }\n  \
         b = pick(0) + pick(3)\n  c = pick(9)",
    );
    assert_eq!(last(&records(&src, 1, &[]), &["a", "b", "c"]), [2, 11, 9]);
}

/// A `match` arm may wait: its body is a block of the trail, so the
/// statement after the `match` runs once the arm ends.
#[test]
fn a_match_arm_may_wait() {
    let src = scene(
        "var n: u8 = 0\n",
        "  match n {\n    0 => {\n      wait 2\n      n = 5\n    }\n    _ => {}\n  }\n  n += 1",
    );
    let r = records(&src, 3, &[]);
    let n: Vec<i64> = r.iter().map(|x| x.vars["n"]).collect();
    assert_eq!(n, [0, 0, 6]);
}

// Tasks and `await` (04 ▸ 4).

/// `await t(…)` runs the task in the awaiting trail, across its waits;
/// the statement after it runs once the task ends, and `let x = await`
/// binds what it returns. The task's by-value argument is a copy.
#[test]
fn await_runs_a_task_across_its_waits() {
    let src = scene(
        "var n: u8 = 0\nvar got: u8 = 0\n\
         task count_up(times: u8) -> u8 {\n  var i: u8 = 0\n  while i < times {\n    n += 1\n    i += 1\n    yield\n  }\n  return times * 2\n}\n\
         task idle() {\n  wait 2\n}\n",
        "  await idle()\n  got = await count_up(3)",
    );
    let r = records(&src, 7, &[]);
    let seen: Vec<(i64, i64)> = r.iter().map(|x| (x.vars["n"], x.vars["got"])).collect();
    assert_eq!(
        seen,
        [(0, 0), (0, 0), (1, 0), (2, 0), (3, 0), (3, 6), (3, 6)]
    );
}

// `suspend K { … }`, named kinds (open question 429).

/// `suspend B { … }` freezes only the actors of the kinds it names while
/// its body runs; the scene's script and other kinds go on.
#[test]
fn suspend_of_named_kinds_freezes_only_them() {
    let src = scene(
        "var a: u8 = 0\nvar b: u8 = 0\n\
         actor A 8x8 {\n  every frame { a += 1 }\n}\n\
         actor B 8x8 {\n  every frame { b += 1 }\n}\n",
        "  spawn A\n  spawn B\n  yield\n  suspend B {\n    wait 3\n  }",
    );
    let r = records(&src, 6, &[]);
    let seen: Vec<(i64, i64)> = r.iter().map(|x| (x.vars["a"], x.vars["b"])).collect();
    assert_eq!(seen, [(0, 0), (1, 0), (2, 0), (3, 0), (4, 1), (5, 2)]);
}

// Recycling pools (04 ▸ 3, Revision 21).

/// A full `recycle` pool's spawn replaces its oldest member at the
/// statement: the slot's generation is bumped there, so a reference to the
/// old member reads as dead at once, and the new member takes the slot.
#[test]
fn a_full_recycling_pool_replaces_its_oldest_member() {
    let src = scene(
        "var gen: u8 = 0\n\
         actor Shot 8x8 {\n  id: u8 = 0\n  loop { yield }\n}\npool shots: Shot[2] recycle\n",
        "  spawn Shot(id: 1) in shots\n  spawn Shot(id: 2) in shots\n  yield\n  \
         spawn Shot(id: 3) in shots\n  gen = shots.count",
    );
    let r = records(&src, 3, &[]);
    // The old member is gone at the statement; the new one is not live
    // until phase 5.
    assert_eq!(last(&r, &["gen"]), [1]);
    let mut shots: Vec<(u8, u8, i64)> = r[2]
        .actors
        .iter()
        .map(|a| (a.slot, a.generation, a.fields["id"]))
        .collect();
    shots.sort();
    assert_eq!(shots, [(0, 1, 3), (1, 0, 2)]);
}

// Stage 2: collision pairs by hitbox (04 ▸ 3).

/// Whether `on hit` fires between `A`, a 16x16 actor declared with
/// `hitbox`, at (0, 0) and an 8x8 `B` at (`bx`, `by`).
fn hits(hitbox: &str, bx: i64, by: i64) -> i64 {
    let src = scene(
        &format!(
            "var n: u8 = 0\n\
             actor A 16x16 {hitbox} {{\n  on hit B {{ n += 1 }}\n}}\n\
             actor B 8x8 {{\n}}\n"
        ),
        &format!("  spawn A(pos: (0, 0))\n  spawn B(pos: ({bx}, {by}))"),
    );
    last(&records(&src, 2, &[]), &["n"])[0]
}

/// A hitbox smaller than its sprite with no `at` sits bottom-centered in
/// it (05 ▸ PG-2, recommended; the S2 prototype's rule): `12x15` in 16x16
/// spans x 2 to 13 and y 1 to 15, so a box from x 14 misses and one from
/// x 13 hits, as one ending above y 1 misses.
#[test]
fn a_hitbox_sits_bottom_centered() {
    assert_eq!(hits("hitbox 12x15", 13, 0), 1);
    assert_eq!(hits("hitbox 12x15", 14, 0), 0);
    assert_eq!(hits("hitbox 12x15", 0, -7), 0);
    assert_eq!(hits("hitbox 12x15", 0, -6), 1);
}

/// `hitbox WxH at (x, y)` places the box at that offset in the sprite.
#[test]
fn a_hitbox_at_sits_at_its_offset() {
    assert_eq!(hits("hitbox 4x4 at (6, 6)", -2, 6), 0);
    assert_eq!(hits("hitbox 4x4 at (6, 6)", -1, 6), 1);
    assert_eq!(hits("hitbox 4x4 at (6, 6)", 3, 3), 1);
    assert_eq!(hits("hitbox 4x4 at (6, 6)", 10, 6), 0);
}
