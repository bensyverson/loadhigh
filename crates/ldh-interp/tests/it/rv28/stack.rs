//! The depth weights after `Fault::Stopped` (depth.rs; review rv28's second
//! priority). The programs nest each recursion path at the checker's
//! limits, and the new stop's unwinding at the guard's: each must run or
//! stop with `Limit::Depth` on the 2 MiB test thread, never overflow (an
//! overflow aborts the binary with no FAILED line; grep for `has
//! overflowed`).
//!
//! `measure` is a tool, not a test: it checks the program `RV28_CASE` names
//! on a 256 MiB thread, then runs the checker again (`RV28_PHASE=check`) or
//! the interpreter on a thread of `RV28_STACK` bytes, so a bisection over
//! `RV28_STACK` (one process a try, since an overflow aborts) finds what
//! each needs on its own.

use ldh_interp::{Limit, RunError};
use ldh_ir::Button::A;

use super::outcome;
use crate::support::{input, parse_clean};

const HEAD: &str = super::HEAD;

/// 255 nested calls of a `fn`, one short of the checker's limit (rv22 ▸
/// limits ▸ nested_calls_one_short_of_the_checkers_limit_run).
fn nested_calls() -> String {
    format!(
        "fn g(v: i8) -> i8 {{ return v }}\nvar a: i8 = 1\nvar x: i8 = 0\nscene S {{\n  x = {}a{}\n  loop {{ yield }}\n}}\nstart S\n",
        "g(".repeat(255),
        ")".repeat(255)
    )
}

/// An actor whose press handler starts `levels` nested `emit`s, the last
/// handler running `last`; `on boom` kills the actor.
fn actor_emit_chain(levels: usize, last: &str, procs: &str) -> String {
    let mut handlers = String::new();
    for i in 0..levels {
        handlers.push_str(&format!("  on e{i} {{\n    emit e{}\n  }}\n", i + 1));
    }
    handlers.push_str(&format!("  on e{levels} {{\n{last}\n  }}\n"));
    format!(
        "fn g(v: i8) -> i8 {{ return v }}\nvar v: i8 = 0\nvar x: i8 = 0\nvar fin: u8 = 0\n{procs}actor E 8x8 {{\n  on press a {{\n    emit e0\n  }}\n  on boom {{\n    kill\n  }}\n{handlers}  loop {{ yield }}\n}}\nscene S {{\n  spawn E\n  loop {{ yield }}\n}}\nstart S\n"
    )
}

const FIRE: &str = "proc fire() -> i8 {\n  emit boom\n  return 1\n}\n";

/// 62 nested `emit`s (the proc's own is the 64th, the run-time bound),
/// then a race whose branch calls a proc in an expression whose `emit`
/// kills the actor: the stop unwinds through the branch, its `finally`
/// runs, then every `emit` level above stops.
fn emit_chain_stop_in_race() -> String {
    emit_chain_stop_in_race_at(62)
}

fn emit_chain_stop_in_race_at(levels: usize) -> String {
    actor_emit_chain(
        levels,
        "    race {\n      v = fire()\n      x = 2\n      wait 5\n    } with {\n      wait 9\n    } finally {\n      fin = 1\n    }",
        FIRE,
    )
}

/// 63 nested `emit`s, then 255 nested calls.
fn emit_chain_deep_calls() -> String {
    actor_emit_chain(
        63,
        &format!("    x = {}v{}", "g(".repeat(255), ")".repeat(255)),
        "",
    )
}

/// A chain of `n` procs, each calling the next in an expression (`v =
/// p{i+1}()`) or as a statement, from an actor's press handler; the last
/// kills the actor, so the stop unwinds through every level.
fn stop_chain(n: usize, expr: bool) -> String {
    let mut src = String::new();
    for i in 0..n {
        let call = if expr {
            format!("  v = p{}()\n  x = 1\n  return 1", i + 1)
        } else {
            format!("  q{}()\n  x = 1", i + 1)
        };
        if expr {
            src.push_str(&format!("proc p{i}() -> i8 {{\n{call}\n}}\n"));
        } else {
            src.push_str(&format!("proc q{i}() {{\n{call}\n}}\n"));
        }
    }
    if expr {
        src.push_str(&format!("proc p{n}() -> i8 {{\n  kill\n  return 1\n}}\n"));
    } else {
        src.push_str(&format!("proc q{n}() {{\n  kill\n}}\n"));
    }
    let first = if expr { "v = p0()" } else { "q0()" };
    format!(
        "var v: i8 = 0\nvar x: i8 = 0\nvar after: i8 = 0\n{src}actor E 8x8 {{\n  on press a {{\n    {first}\n    after = 1\n  }}\n  loop {{ yield }}\n}}\nscene S {{\n  spawn E\n  loop {{ yield }}\n}}\nstart S\n"
    )
}

/// The scene programs of rv25/stack.rs and rv22/limits.rs, for `measure`
/// only: a scene with 63 nested `emit`s, the last evaluating `expr`.
fn scene_emit_chain(expr: &str) -> String {
    let mut handlers = String::new();
    for i in 0..63 {
        handlers.push_str(&format!("  on e{i} {{\n    emit e{}\n  }}\n", i + 1));
    }
    handlers.push_str(&format!("  on e63 {{\n    x = {expr}\n  }}\n"));
    format!(
        "fn g(v: i8) -> i8 {{ return v }}\nvar v: i8 = 0\nvar x: i8 = 0\nscene S {{\n  on press a {{\n    emit e0\n  }}\n{handlers}  loop {{ yield }}\n}}\nstart S\n"
    )
}

fn nested_finally(n: usize) -> String {
    let mut body = String::from("x = 1");
    for _ in 0..n {
        body = format!("race {{\ngoto T\n}} with {{\nwait 9\n}} finally {{\n{body}\n}}");
    }
    format!(
        "var x: u8 = 0\nscene S {{\n{body}\nloop {{ yield }}\n}}\nscene T {{\nloop {{ yield }}\n}}\nstart S\n"
    )
}

fn spawn_chain(n: usize) -> String {
    let mut src = String::new();
    for i in 0..n {
        src.push_str(&format!(
            "proc mk{i}() -> u8 {{\n  spawn K{i}\n  return 1\n}}\nactor K{i} 8x8 {{\n  w: u8 = mk{}()\n  loop {{ yield }}\n}}\n",
            i + 1
        ));
    }
    src.push_str(&format!(
        "proc mk{n}() -> u8 {{\n  return 1\n}}\nscene S {{\n  spawn K0\n  loop {{ yield }}\n}}\nstart S\n"
    ));
    src
}

fn emit_then_abort(levels: usize, races: usize) -> String {
    let mut body = String::from("wait 50");
    for _ in 0..races {
        body = format!("race {{\n{body}\n}} with {{\nwait 60\n}} finally {{\nx = 1\n}}");
    }
    let mut handlers = String::new();
    for i in 0..levels {
        handlers.push_str(&format!("  on e{i} {{\n    emit e{}\n  }}\n", i + 1));
    }
    handlers.push_str(&format!(
        "  on e{levels} {{\n    race {{\n{body}\n    }} with {{\n      goto T\n    }}\n  }}\n"
    ));
    format!(
        "var x: u8 = 0\nscene S {{\n  on press a {{\n    emit e0\n  }}\n{handlers}  loop {{ yield }}\n}}\nscene T {{\n  loop {{ yield }}\n}}\nstart S\n"
    )
}

fn nested_races(n: usize) -> String {
    let mut body = String::from("wait 5");
    for _ in 0..n {
        body = format!("race {{\n{body}\n}} with {{\nwait 9\n}}");
    }
    format!("var x: u8 = 0\nscene S {{\n{body}\nloop {{ yield }}\n}}\nstart S\n")
}

fn fn_chain(n: usize) -> String {
    let mut src = String::new();
    for i in 0..n {
        src.push_str(&format!(
            "fn f{i}(v: i8) -> i8 {{ return f{}(v) }}\n",
            i + 1
        ));
    }
    src.push_str(&format!(
        "fn f{n}(v: i8) -> i8 {{ return v }}\nvar a: i8 = 1\nvar x: i8 = 0\nscene S {{\n  x = f0(a)\n  loop {{ yield }}\n}}\nstart S\n"
    ));
    src
}

/// The body (after the head) of the case `name`, and its ticks.
fn case(name: &str) -> (String, u32) {
    match name {
        "calls" => (nested_calls(), 1),
        "scene_emit_calls" => (
            scene_emit_chain(&format!("{}v{}", "g(".repeat(255), ")".repeat(255))),
            3,
        ),
        "scene_emit_rsum" => (
            scene_emit_chain(&format!("{}v{}", "v + (".repeat(125), ")".repeat(125))),
            3,
        ),
        "scene_emit_casts" => (
            scene_emit_chain(&format!("{}v{}", "(".repeat(125), " as i8)".repeat(125))),
            3,
        ),
        "scene_emit_min" => (
            scene_emit_chain(&format!("{}v{}", "min(".repeat(250), ", v)".repeat(250))),
            3,
        ),
        "finally_250" => (nested_finally(250), 2),
        "spawn_300" => (spawn_chain(300), 1),
        "emit_abort" => (emit_then_abort(60, 150), 3),
        "races_256" => (nested_races(256), 8),
        "fn_chain_300" => (fn_chain(300), 1),
        "fn_chain_150" => (fn_chain(150), 1),
        "fn_chain_50" => (fn_chain(50), 1),
        "stop_chain_expr_50" => (stop_chain(50, true), 3),
        "stop_chain_stmt_50" => (stop_chain(50, false), 3),
        "races_50" => (nested_races(50), 8),
        "races_150" => (nested_races(150), 8),
        "finally_50" => (nested_finally(50), 2),
        "finally_150" => (nested_finally(150), 2),
        "spawn_30" => (spawn_chain(30), 1),
        "spawn_90" => (spawn_chain(90), 1),
        "emit_10" => (actor_emit_chain(10, "    x = 1", ""), 3),
        "emit_60" => (actor_emit_chain(60, "    x = 1", ""), 3),
        "emit_stop_10" => (emit_chain_stop_in_race_at(10), 3),
        "emit_calls" => (emit_chain_deep_calls(), 3),
        "emit_stop_race" => (emit_chain_stop_in_race(), 3),
        "stop_chain_expr_150" => (stop_chain(150, true), 3),
        "stop_chain_expr_300" => (stop_chain(300, true), 3),
        "stop_chain_stmt_180" => (stop_chain(180, false), 3),
        "stop_chain_stmt_300" => (stop_chain(300, false), 3),
        "const_50" => (const_chain(50), 1),
        "const_100" => (const_chain(100), 1),
        // A place's start at its type's defaults, `n` records deep
        // (start.rs ▸ start_image; depth.rs ▸ NEST_WEIGHT), and with no
        // default (`Storage::zero`); a copy and a comparison of one.
        "nest_start_50" => (nested_place(50, true, ""), 1),
        "nest_start_250" => (nested_place(250, true, ""), 1),
        "nest_zero_50" => (nested_place(50, false, ""), 1),
        "nest_zero_250" => (nested_place(250, false, ""), 1),
        "nest_copy_50" => (nested_place(50, false, "  h = g\n  b = g == h\n"), 1),
        "nest_copy_250" => (nested_place(250, false, "  h = g\n  b = g == h\n"), 1),
        // Leaf iwIdHS's report: past depth.rs ▸ MAX_NESTING, so the run
        // stops before power-on; `RV28_PHASE=check` measures the checker.
        "nest_2500" => (nested_place(2_500, false, ""), 1),
        // A stored text shown through `n` texts, each naming the one before
        // as an element of a top-level array (text.rs ▸ render; depth.rs ▸
        // TEXT_WEIGHT).
        "text_chain_100" => (text_chain(100), 1),
        "text_chain_500" => (text_chain(500), 1),
        other => panic!("no case {other}"),
    }
}

/// See the module's comment. Run as `RV28_CASE=calls RV28_STACK=2000000
/// cargo test -p ldh-interp --test it -- --ignored rv28::stack::measure
/// --exact`.
#[test]
#[ignore = "a measuring tool, driven by RV28_CASE and RV28_STACK"]
fn measure() {
    let name = std::env::var("RV28_CASE").expect("RV28_CASE");
    let stack: usize = std::env::var("RV28_STACK")
        .expect("RV28_STACK")
        .parse()
        .expect("a byte count");
    let phase = std::env::var("RV28_PHASE").unwrap_or_default();
    let (body, ticks) = case(&name);
    let src = format!("{HEAD}{body}");
    let keys: &[(u32, &[ldh_ir::Button])] = &[(1, &[A])];
    let inp = input(ticks, keys);
    let files = std::thread::scope(|s| {
        std::thread::Builder::new()
            .stack_size(256 << 20)
            .spawn_scoped(s, || parse_clean("t.ldh", &src))
            .expect("thread")
            .join()
            .expect("parse")
    });
    if phase == "check" {
        std::thread::scope(|s| {
            std::thread::Builder::new()
                .stack_size(stack)
                .spawn_scoped(s, || ldh_check::check(&files).diagnostics.len())
                .expect("thread")
                .join()
                .expect("check")
        });
        return;
    }
    let checked = std::thread::scope(|s| {
        std::thread::Builder::new()
            .stack_size(256 << 20)
            .spawn_scoped(s, || ldh_check::check(&files))
            .expect("thread")
            .join()
            .expect("check")
    });
    let out = std::thread::scope(|s| {
        std::thread::Builder::new()
            .stack_size(stack)
            .spawn_scoped(s, || ldh_interp::trace(&checked, &inp).map(|r| r.len()))
            .expect("thread")
            .join()
            .expect("trace")
    });
    eprintln!("RV28 {name} at {stack}: {out:?}");
}

fn runs_or_stops_at_the_guard(body: &str, ticks: u32) {
    match outcome(body, ticks, &[(1, &[A])]) {
        Ok(_)
        | Err(RunError::Limit {
            limit: Limit::Depth,
            ..
        }) => {}
        Err(e) => panic!("{e:?}"),
    }
}

#[test]
fn a_stop_through_a_race_at_the_bottom_of_an_emit_chain_does_not_overflow() {
    let r = outcome(&emit_chain_stop_in_race(), 3, &[(1, &[A])]).expect("the run");
    assert_eq!(super::var(&r, "fin"), [0, 1, 1]);
    assert_eq!(super::var(&r, "x"), [0, 0, 0]);
    assert!(r[2].actors.is_empty());
}

#[test]
fn deep_calls_at_the_bottom_of_an_actors_emit_chain_do_not_overflow() {
    runs_or_stops_at_the_guard(&emit_chain_deep_calls(), 3);
}

/// Chains of stopping procs below and past the guard: below it the stop
/// unwinds every level and nothing after any call runs; past it the guard
/// stops the run by name.
#[test]
fn stop_chains_unwind_or_stop_at_the_guard() {
    for (n, expr) in [(150, true), (180, false)] {
        let r = outcome(&stop_chain(n, expr), 3, &[(1, &[A])]).expect("the run");
        assert_eq!(super::var(&r, "x"), [0, 0, 0], "{n}");
        assert_eq!(super::var(&r, "after"), [0, 0, 0], "{n}");
        assert!(r[2].actors.is_empty(), "{n}");
    }
    for expr in [true, false] {
        runs_or_stops_at_the_guard(&stop_chain(300, expr), 3);
    }
}

/// `n` constants, each defined by a `fn` that returns the next, read from a
/// scene: depth.rs ▸ CONST_WEIGHT's chain (as rv27_probes.rs ▸
/// const_fn_chain).
/// `levels + 1` nested records, `var g` and `var h` of the outermost, and
/// a scene running `body` once.
fn nested_place(levels: usize, default: bool, body: &str) -> String {
    let mut src = String::new();
    for i in 0..levels {
        src.push_str(&format!("record N{i} {{ n: N{} }}\n", i + 1));
    }
    let d = if default { " = 1" } else { "" };
    src.push_str(&format!(
        "record N{levels} {{ v: u8{d} }}\nvar g: N0\nvar h: N0\nvar b: bool = false\nscene S {{\n{body}  loop {{ yield }}\n}}\nstart S\n"
    ));
    src
}

/// `n` texts in a top-level array, each a template naming the one before,
/// the last shown.
fn text_chain(n: usize) -> String {
    format!(
        "var ts: text[{n}]\nscene S {{\n  ts[0] = \"x\"\n  for i in 1..{n} {{\n    let j = i - 1\n    ts[i] = \"{{ts[j]}}\"\n  }}\n  text ts[{}] at (0, 0)\n  loop {{ yield }}\n}}\nstart S\n",
        n - 1
    )
}

fn const_chain(n: usize) -> String {
    let mut src = String::new();
    for i in 0..n {
        src.push_str(&format!(
            "let K{i}: u8 = f{i}()\nfn f{i}() -> u8 {{\n  return K{}\n}}\n",
            i + 1
        ));
    }
    src.push_str(&format!(
        "let K{n}: u8 = 1\nvar x: u8 = 0\nscene S {{\n  x = K0\n  loop {{ yield }}\n}}\nstart S\n"
    ));
    src
}
