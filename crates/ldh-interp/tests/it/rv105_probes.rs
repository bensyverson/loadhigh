//! Review rv105's probe of aeb45755 (a place's start at its type's
//! defaults), green since leaf iwIdHS made start.rs ▸ start_image a
//! worklist (it overflowed, aborting the binary, before).

use ldh_ir::TraceRecord;

use crate::support::{input, parse_clean};

const HEAD: &str = "game T { target: dmg, edition: 1 }\n";

/// `levels` records, each holding the next, the last with a default, so a
/// place of `N0` starts through start.rs ▸ start_image `levels` deep.
fn nested_records(levels: usize) -> String {
    let mut src = String::new();
    for i in 0..levels {
        src.push_str(&format!("record N{i} {{ n: N{} }}\n", i + 1));
    }
    src.push_str(&format!("record N{levels} {{ v: u8 = 1 }}\n"));
    src
}

/// rv28/stack.rs ▸ spawn_chain of `n` actors, each spawning the next from a
/// field default, the deepest also holding a field of type `N0`.
fn spawn_chain_with_record(n: usize, levels: usize) -> String {
    let mut src = nested_records(levels);
    for i in 0..n {
        let extra = if i + 1 == n { "  r: N0\n" } else { "" };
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

/// Checks `body` on a large thread and runs it on a 2 MiB one, the stack
/// the depth guard is sized for (depth.rs), as rv28/stack.rs ▸ measure.
fn on_2mib(body: String, ticks: u32) -> Result<Vec<TraceRecord>, ldh_interp::RunError> {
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
    let inp = input(ticks, &[]);
    std::thread::scope(|s| {
        std::thread::Builder::new()
            .stack_size(2 << 20)
            .spawn_scoped(s, || ldh_interp::trace(&checked, &inp))
            .expect("thread")
            .join()
            .expect("run")
    })
}

/// A 109-actor spawn chain runs on 2 MiB (110 stops at the guard), and so
/// does a 250-deep record as a top-level `var` at power-on. Together, the
/// deepest actor's `r: N0` starts through start_image's 250 uncharged
/// levels on top of the chain, and the run overflows instead of running or
/// stopping with `Limit::Depth`. Measured 2026-11-15: 200 levels run, 250
/// overflow (frame #0 `Exec::start_image`, start.rs:61, under lldb); with
/// no default anywhere (`Init::Zero`, the old `Storage::zero` path, also
/// uncharged) 250 run and 500 overflow. Since leaf iwIdHS both walks are
/// worklists and the run goes on; 500 levels are past depth.rs ▸
/// MAX_NESTING (deep_types.rs).
#[test]
fn rv105_start_image_under_a_deep_spawn_chain_stops_or_runs() {
    let r = on_2mib(spawn_chain_with_record(109, 250), 1);
    assert!(
        r.is_ok()
            || matches!(
                r,
                Err(ldh_interp::RunError::Limit {
                    limit: ldh_interp::Limit::Depth,
                    ..
                })
            ),
        "{r:?}"
    );
}
