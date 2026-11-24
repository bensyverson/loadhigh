//! Leaf VFc2jf: whether a later part of an expression's evaluation can
//! change the source an earlier part reads, so that the ROM, which reads
//! a place's operand when an op consumes it (a record's field when the
//! record is stored, a sum's left side at the sum), diverges from the
//! interpreter, which evaluates left to right. A call's, spawn's or task's
//! arguments are otherwise pure: a `fn` writes nothing (D-FN-IMPURE, a
//! record default it reaches included); a proc, `rand` and a ring's `pop`
//! are statements or whole right-hand sides (D-PROC-IN-EXPRESSION, a
//! parameter's default included); a spawn is no expression there. But a
//! record's field default may be a proc call (03 ▸ Records), which runs
//! wherever a construction leaves the field out, inside any expression.

use crate::rv114_probes::{agrees_or_is_refused, must_agree, ticks};

/// The head every probe shares: `bump` writes `n`, and `Q`'s and `P`'s
/// left-out `b` calls it.
const HEAD: &str = r#"var n: u8 = 1
var o1: u8 = 0
var o2: u8 = 0
proc bump() -> u8 {
  n += 1
  return n
}
record Q { b: u8 = bump() }
record P { a: u8 = 0, b: u8 = bump() }
record F { b: u8 = bump(), a: u8 = 0 }
"#;

fn program(name: &str, extra: &str, every: &str) -> String {
    format!(
        "game {name} {{ target: dmg, edition: 1 }}\n{HEAD}{extra}scene S {{\n  every frame {{\n{every}\n  }}\n  loop {{ yield }}\n}}\nstart S\n"
    )
}

/// `P(a: n)`: `a` reads `n`, then the left-out `b` bumps it; the
/// interpreter's `a` is the old `n`, where the ROM read `n` at the store.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_record_default_after_a_written_field_runs_after_its_read() {
    let src = program(
        "OrderLast",
        "var out: P = P(a: 0, b: 0)\n",
        "    out = P(a: n)",
    );
    must_agree("order-last", &src, &ticks(4));
}

/// `F(a: n)`: the left-out `b` is declared first, so it bumps `n` before
/// `a` reads it.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_record_default_before_a_written_field_runs_before_its_read() {
    let src = program(
        "OrderFirst",
        "var out: F = F(a: 0, b: 0)\n",
        "    out = F(a: n)",
    );
    must_agree("order-first", &src, &ticks(4));
}

/// A nested construction's default, after a written field of the outer.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_nested_constructions_default_runs_after_the_earlier_field() {
    let src = program(
        "OrderNested",
        "record R { a: u8, q: Q }\nvar out: R = R(a: 0, q: Q(b: 0))\n",
        "    out = R(a: n, q: Q())",
    );
    must_agree("order-nested", &src, &ticks(4));
}

/// A sum whose right side's construction bumps its left side's source.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_sums_right_side_default_runs_after_its_left_is_read() {
    let src = program("OrderSum", "", "    o1 = n + Q().b");
    must_agree("order-sum", &src, &ticks(4));
}

/// A `fn`'s and a proc's arguments: the first reads `n`, the second's
/// construction bumps it.
#[test]
fn a_calls_later_arguments_default_runs_after_the_earlier_argument() {
    let src = program(
        "OrderArgs",
        "fn pick(a: u8, q: Q) -> u8 {\n  return a\n}\nproc put(a: u8, q: Q) {\n  o2 = a\n}\n",
        "    o1 = pick(n, Q())\n    put(n, Q())",
    );
    must_agree("order-args", &src, &ticks(4));
}

/// A spawn's arguments: `a` reads `n`, then `q`'s construction bumps it.
/// Into a pool that fills at tick 4, where the interpreter evaluates no
/// argument (no bump) and the ROM evaluated them before it looked:
/// refused by name.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_spawns_effectful_arguments_into_a_pool_that_fills_are_refused() {
    let src = program(
        "OrderSpawn",
        "actor K 8x8 {\n  a: u8 = 0\n  q: Q = Q(b: 0)\n}\npool ks: K[3]\n",
        "    spawn K(a: n, q: Q()) in ks",
    );
    agrees_or_is_refused(
        "order-spawn",
        &src,
        &ticks(6),
        "a spawn into a pool that can be full whose arguments run a proc",
    );
}

/// The same where the kind's own defaults are code, so its spawn evaluates
/// the arguments late, only once it has found a slot (spawn_args.rs): the
/// full pool evaluates none, as in the interpreter, so it is not refused.
#[test]
fn a_late_spawns_effectful_arguments_into_a_pool_that_fills_agree() {
    let src = program(
        "OrderSpawnLate",
        "actor K 8x8 {\n  a: u8 = 0\n  q: Q = Q(b: 0)\n  c: u8 = bump()\n}\npool ks: K[3]\n",
        "    spawn K(a: n, q: Q()) in ks",
    );
    must_agree("order-spawn-late", &src, &ticks(6));
}

/// The same into a `recycle` pool, which never refuses: the replacement,
/// then the arguments in order (recycles.rs).
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_recycling_spawns_later_arguments_default_runs_after_the_earlier_argument() {
    let src = program(
        "OrderSpawnRecycle",
        "actor K 8x8 {\n  a: u8 = 0\n  q: Q = Q(b: 0)\n}\npool ks: K[3] recycle\n",
        "    spawn K(a: n, q: Q()) in ks",
    );
    must_agree("order-spawn-recycle", &src, &ticks(6));
}

/// `n += Q().b`: the right side's construction bumps `n`, the compound
/// assignment's own source.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_compound_assignments_right_side_default_and_its_place() {
    let src = program("OrderCompound", "", "    n += Q().b");
    must_agree("order-compound", &src, &ticks(4));
}

/// A condition's compare, whose right side's
/// construction bumps the left's source.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_conditions_later_default_runs_after_the_earlier_read() {
    let src = program("OrderCond", "", "    if n == Q().b { o1 += 1 }");
    must_agree("order-cond", &src, &ticks(5));
}

/// A `for`'s range, whose end's construction bumps its start's source: the
/// ROM lowers no range `for` yet, and once it does its bounds are pinned.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_for_ranges_end_default_runs_after_its_start_is_read() {
    let src = program("OrderFor", "", "    for i in n..Q().b { o1 += 1 }");
    agrees_or_is_refused("order-for", &src, &ticks(4), "this `for`");
}

/// A task's arguments: the first reads `n`, the second's construction
/// bumps it.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_tasks_later_arguments_default_runs_after_the_earlier_argument() {
    let src = format!(
        "game OrderTask {{ target: dmg, edition: 1 }}\n{HEAD}task keep(a: u8, q: Q) {{\n  wait 1\n  o1 = a\n  o2 = q.b\n}}\nscene S {{\n  await keep(n, Q())\n  loop {{ yield }}\n}}\nstart S\n"
    );
    must_agree("order-task", &src, &ticks(4));
}
