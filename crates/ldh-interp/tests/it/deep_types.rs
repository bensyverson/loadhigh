//! Record and union types nested deep (leaf iwIdHS; review rv105 F1): a
//! program the checker accepts runs, or stops with `Limit::Depth`, and
//! never overflows the 2 MiB thread the depth guard is sized for. The
//! interpreter runs types nested at most 256 levels (depth.rs ▸
//! MAX_NESTING); past that a run stops at power-on.
//!
//! Each probe checks on a large thread and runs on a 2 MiB one, as
//! rv28/stack.rs ▸ measure does. An overflow aborts the whole binary, so a
//! red probe stays ignored.

use ldh_interp::{Limit, RunError};
use ldh_ir::TraceRecord;

use crate::support::{input, parse_clean};

const HEAD: &str = "game T { target: dmg, edition: 1 }\n";

/// The interpreter's bound on nesting (depth.rs ▸ MAX_NESTING).
const MAX_NESTING: usize = 256;

/// `levels` records `N0` … `N{levels-1}`, each holding the next in field
/// `n`, over `N{levels}`, which holds a `u8` (with a default when
/// `default`): `N0` nests `levels + 1` records deep.
fn nested_records(levels: usize, default: bool) -> String {
    let mut src = String::new();
    for i in 0..levels {
        src.push_str(&format!("record N{i} {{ n: N{} }}\n", i + 1));
    }
    let d = if default { " = 1" } else { "" };
    src.push_str(&format!("record N{levels} {{ v: u8{d} }}\n"));
    src
}

/// `levels` unions, each with one variant holding the next.
fn nested_unions(levels: usize) -> String {
    let mut src = String::new();
    for i in 0..levels {
        src.push_str(&format!("union U{i} {{ A(u: U{}) }}\n", i + 1));
    }
    src.push_str(&format!("union U{levels} {{ B(v: u8 = 1) }}\n"));
    src
}

fn on_threads(body: &str, ticks: u32, stack: usize) -> Result<Vec<TraceRecord>, RunError> {
    let src = format!("{HEAD}{body}");
    let files = std::thread::scope(|s| {
        std::thread::Builder::new()
            .stack_size(256 << 20)
            .spawn_scoped(s, || parse_clean("t.ldh", &src))
            .expect("thread")
            .join()
            .expect("parse")
    });
    let checked = std::thread::scope(|s| {
        std::thread::Builder::new()
            .stack_size(256 << 20)
            .spawn_scoped(s, || ldh_check::check(&files))
            .expect("thread")
            .join()
            .expect("check")
    });
    assert!(
        !checked
            .diagnostics
            .iter()
            .any(|d| d.severity == ldh_diag::Severity::Error),
        "{:?}",
        checked.diagnostics
    );
    let inp = input(ticks, &[]);
    std::thread::scope(|s| {
        std::thread::Builder::new()
            .stack_size(stack)
            .spawn_scoped(s, || ldh_interp::trace(&checked, &inp))
            .expect("thread")
            .join()
            .expect("run")
    })
}

fn on_2mib(body: &str, ticks: u32) -> Result<Vec<TraceRecord>, RunError> {
    on_threads(body, ticks, 2 << 20)
}

fn is_depth(r: &Result<Vec<TraceRecord>, RunError>) -> bool {
    matches!(
        r,
        Err(RunError::Limit {
            limit: Limit::Depth,
            ..
        })
    )
}

const SCENE: &str = "scene S {\n  loop { yield }\n}\nstart S\n";

#[test]
fn a_record_nested_to_the_limit_starts_at_its_default() {
    let body = format!(
        "{}var g: N0\n{SCENE}",
        nested_records(MAX_NESTING - 1, true)
    );
    let r = on_2mib(&body, 1).expect("the run");
    let name = format!("g.{}v", "n.".repeat(MAX_NESTING - 1));
    assert_eq!(r[0].vars[&name], 1);
}

#[test]
fn a_record_nested_one_past_the_limit_stops_at_power_on() {
    for default in [false, true] {
        let body = format!("{}var g: N0\n{SCENE}", nested_records(MAX_NESTING, default));
        let r = on_2mib(&body, 1);
        assert!(is_depth(&r), "{r:?}");
    }
}

/// A deep type stops the run even when no place holds it: a value of it
/// could still be made (`N0()`), and every walk over a value recurses as
/// deep as its type.
#[test]
fn a_record_nested_past_the_limit_stops_even_when_unused() {
    let body = format!("{}{SCENE}", nested_records(MAX_NESTING, true));
    let r = on_2mib(&body, 1);
    assert!(is_depth(&r), "{r:?}");
}

#[test]
fn an_array_counts_as_a_level() {
    // N0 holds an array of N1: `levels + 2` levels.
    let mut body = nested_records(MAX_NESTING - 1, true);
    body = body.replace("record N0 { n: N1 }", "record N0 { n: N1[1] }");
    body.push_str(&format!("var g: N0\n{SCENE}"));
    assert!(is_depth(&on_2mib(&body, 1)));
    let mut body = nested_records(MAX_NESTING - 2, true);
    body = body.replace("record N0 { n: N1 }", "record N0 { n: N1[1] }");
    body.push_str(&format!("var g: N0\n{SCENE}"));
    assert!(on_2mib(&body, 1).is_ok());
}

#[test]
fn a_union_nested_past_the_limit_stops_at_power_on() {
    let body = format!("{}var g: U0\n{SCENE}", nested_unions(MAX_NESTING));
    assert!(is_depth(&on_2mib(&body, 1)));
    let body = format!("{}var g: U0\n{SCENE}", nested_unions(MAX_NESTING - 1));
    assert!(on_2mib(&body, 1).is_ok());
}

/// The leaf's own report: about 2,500 nested record types overflowed the
/// `ldh run` path, in `Storage::within` at model build.
#[test]
fn a_chain_of_2500_records_stops_at_power_on() {
    for default in [false, true] {
        let body = format!("{}var g: N0\n{SCENE}", nested_records(2_500, default));
        let r = on_2mib(&body, 1);
        assert!(is_depth(&r), "{r:?}");
    }
}

/// rv28/stack.rs ▸ spawn_chain of `n` actors, each spawning the next from a
/// field default, the deepest also holding `last`'s fields.
fn spawn_chain_with(n: usize, types: &str, globals: &str, last: &str) -> String {
    let mut src = format!("{types}{globals}");
    for i in 0..n {
        let extra = if i + 1 == n { last } else { "" };
        src.push_str(&format!(
            "proc mk{i}() -> u8 {{\n  spawn K{i}\n  return 1\n}}\nactor K{i} 8x8 {{\n  w: u8 = mk{}()\n{extra}  loop {{ yield }}\n}}\n",
            i + 1
        ));
    }
    src.push_str(&format!(
        "proc mk{n}() -> u8 {{\n  return 1\n}}\nscene S {{\n  spawn K0\n  loop {{ yield }}\n}}\nstart S\n"
    ));
    src
}

/// A value of a type nested to the limit, made, copied, compared, stored,
/// returned and traced at the top of the deepest spawn chains the guard
/// lets run: each step's walk over the value is uncharged, so the guard's
/// margin must hold `MAX_NESTING` levels of it. Measured 2026-11-15: every
/// case runs at every chain length, 109 included.
#[test]
fn a_value_nested_to_the_limit_at_the_top_of_a_spawn_chain_stops_or_runs() {
    value_nested_to_the_limit_under_spawn_chains(&[109]);
}

/// The same at every fourth chain length from 70.
#[test]
#[ignore = "pre-release: 84 runs take about 5 s"]
fn prerelease_a_value_nested_to_the_limit_under_every_spawn_chain_stops_or_runs() {
    value_nested_to_the_limit_under_spawn_chains(&[
        70, 74, 78, 82, 86, 90, 94, 98, 102, 106, 108, 109,
    ]);
}

fn value_nested_to_the_limit_under_spawn_chains(lengths: &[usize]) {
    let types = format!(
        "{}{}fn id(x: N0) -> N0 {{ return x }}\n",
        nested_records(MAX_NESTING - 1, true),
        nested_records(MAX_NESTING - 1, false).replace('N', "Z")
    );
    let globals = "var g: N0\nvar h: N0\n";
    let lasts = [
        "  r: N0\n",
        "  r: N0 = g\n",
        "  b: bool = g == h\n",
        "  r: N0 = id(g)\n",
        "  r: N0 = N0(n: g.n)\n",
        "  r: N1[2]\n",
        "  z: Z0\n",
    ];
    for last in lasts {
        for &n in lengths {
            let r = on_2mib(&spawn_chain_with(n, &types, globals, last), 1);
            assert!(r.is_ok() || is_depth(&r), "{n} {last}: {r:?}");
        }
    }
}

/// rv105's shape without defaults: the old `Storage::zero` path, which
/// overflowed at 500 levels under a 109-deep spawn chain.
#[test]
fn a_zeroed_record_past_the_limit_under_a_spawn_chain_stops() {
    let src = spawn_chain_with(109, &nested_records(500, false), "", "  r: N0\n");
    assert!(is_depth(&on_2mib(&src, 1)));
}
