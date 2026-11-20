//! Checking time is linear in program size (03 ▸ Inference: the checker
//! never searches). A generated program is doubled three times; the time to
//! check the largest must stay within a generous multiple of linear growth
//! from the smallest, far below the 64x a quadratic pass would take.

use std::time::{Duration, Instant};

/// One unit of the generated program: a record, a union, a `fn`, a `proc`
/// and a `task`, with arithmetic, a match, guards and calls. Each proc
/// passes an actor to the next one, which is declared after it, so a
/// fixed point over the call graph that walks callables in source order
/// needs one round per unit. The chained procs touch no global: each
/// callable's effect facts list every global it reaches transitively, so a
/// chain that touches a new global per link grows those facts
/// quadratically, which is their size, not a search.
fn unit(i: usize, last: bool) -> String {
    let next = if last {
        "  k.hp = d\n".to_owned()
    } else {
        format!("  p{}(k, d)\n", i + 1)
    };
    format!(
        "var g{i}: u8 = 0\n\
         record R{i} {{ a: u8 = 0, b: i16 = 0 }}\n\
         union U{i} {{ Hit{i}(d: u8), Miss{i} }}\n\
         fn h{i}(x: u8) -> u16 {{\n  return x * 2 + 1\n}}\n\
         proc p{i}(k: K, d: u8) {{\n\
         \x20 var r: R{i} = R{i}()\n\
         \x20 r.a = d\n\
         \x20 if d > 3 && r.a < 10 {{\n    r.a = (h{i}(r.a) / 2) as u8\n  }}\n\
         \x20 let s: i16 = r.b - 1\n\
         {next}}}\n\
         proc q{i}(u: U{i}) {{\n  match u {{\n    .Hit{i}(n) => {{ g{i} = n }}\n    .Miss{i} => {{ g{i} = 0 }}\n  }}\n}}\n\
         task t{i}() {{\n  while K.alive {{\n    K.hp = K.hp + 1\n    yield\n  }}\n}}\n"
    )
}

fn program(units: usize) -> String {
    let mut s = String::from("actor K 8x8 {\n  hp: u8 = 0\n}\n");
    for i in 0..units {
        s.push_str(&unit(i, i + 1 == units));
    }
    s
}

/// The fastest of a few checks of a program of `units` units.
fn time_check(units: usize) -> Duration {
    let parse = ldh_syntax::check("t.ldh", &program(units));
    assert!(parse.errors().is_empty(), "{:?}", parse.errors());
    let parses = [parse];
    (0..3)
        .map(|_| {
            let start = Instant::now();
            let checked = ldh_check::check(&parses);
            let took = start.elapsed();
            std::hint::black_box(checked);
            took
        })
        .min()
        .expect("three runs")
}

#[test]
fn the_generated_program_checks_clean() {
    let parse = ldh_syntax::check("t.ldh", &program(3));
    assert!(parse.errors().is_empty(), "{:?}", parse.errors());
    let parses = [parse];
    let got: Vec<String> = ldh_check::check(&parses)
        .diagnostics
        .iter()
        .map(|d| {
            format!(
                "{}:{} {} {}",
                d.primary.line,
                d.primary.col,
                d.code.name(),
                d.message
            )
        })
        .collect();
    assert!(got.is_empty(), "{got:#?}");
}

#[test]
#[ignore = "pre-release: a timing bound, which needs a quiet core"]
fn prerelease_timing_checking_time_grows_linearly() {
    const BASE: usize = 40;
    // Linear is 8x; quadratic would be 64x. 24x leaves room for noise and
    // cache effects without letting a quadratic pass through. Load on the
    // machine (parallel builds) only ever adds time, so a growth that is
    // truly linear passes on some attempt, and a quadratic passes on none.
    let mut attempts = Vec::new();
    for _ in 0..3 {
        let times: Vec<Duration> = (0..4).map(|k| time_check(BASE << k)).collect();
        let ratio = times[3].as_secs_f64() / times[0].as_secs_f64().max(1e-6);
        if ratio < 24.0 {
            return;
        }
        attempts.push(format!("{times:?}: {ratio:.1}x"));
    }
    panic!(
        "{BASE} to {} units grew more than 24x on every attempt: {attempts:#?}",
        BASE * 8
    );
}

/// A deep shape: functions whose one expression is a chain `x + x + … + x`
/// of `depth` links, a left-nested tree as deep as the chain is long. The
/// checker keys every node it types (`NodeKey::of`), so a key that costs the
/// node's subtree makes such a body quadratic in its depth.
fn deep_program(depth: usize) -> String {
    let mut s = String::new();
    for i in 0..20 {
        s.push_str(&format!(
            "fn f{i}(x: u16) -> u16 {{\n  return {}x\n}}\n",
            "x + ".repeat(depth)
        ));
    }
    s
}

fn time_deep(depth: usize) -> Duration {
    let parse = ldh_syntax::check("t.ldh", &deep_program(depth));
    assert!(parse.errors().is_empty(), "{:?}", parse.errors());
    let parses = [parse];
    (0..3)
        .map(|_| {
            let start = Instant::now();
            std::hint::black_box(ldh_check::check(&parses));
            start.elapsed()
        })
        .min()
        .expect("three runs")
}

#[test]
#[ignore = "pre-release: a timing bound, which needs a quiet core"]
fn prerelease_timing_checking_time_grows_linearly_with_depth() {
    // 100 to 800 links stays under the tree's depth limit of 1,024. The
    // bound is the same as the program test's: linear is 8x, quadratic 64x.
    const BASE: usize = 100;
    let mut attempts = Vec::new();
    for _ in 0..3 {
        let times: Vec<Duration> = (0..4).map(|k| time_deep(BASE << k)).collect();
        let ratio = times[3].as_secs_f64() / times[0].as_secs_f64().max(1e-6);
        if ratio < 24.0 {
            return;
        }
        attempts.push(format!("{times:?}: {ratio:.1}x"));
    }
    panic!(
        "depth {BASE} to {} grew more than 24x on every attempt: {attempts:#?}",
        BASE * 8
    );
}
