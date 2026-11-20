//! The early-exit remedy's costs (early_exit.rs ▸ ExitIndex, leaf
//! `5phtAV`): whether a `guard let` at an exit would hold, and whether a
//! wait comes between an exit and an access, are asked of an index built
//! once per item, in both checkers, not of a walk of the item per exit or
//! per access.

use std::time::{Duration, Instant};

const KILLED_BALL: &str = "actor Ball 8x8 {\n  vx: i8 = 0\n}\nproc k(b: Ball) {\n  kill b\n}\n";

/// The best of three checks of `src`, which must parse.
fn time(src: &str) -> Duration {
    let parses = [ldh_syntax::check("t.ldh", src)];
    assert!(parses[0].errors().is_empty(), "{:?}", parses[0].errors());
    (0..3)
        .map(|_| {
            let t = Instant::now();
            let _ = ldh_check::check(&parses);
            t.elapsed()
        })
        .min()
        .expect("three runs")
}

fn grows_at_most(small: &str, large: &str, factor: f64) {
    let (a, b) = (time(small), time(large));
    let a = a.max(Duration::from_millis(2));
    eprintln!("small {a:?} large {b:?}");
    assert!(
        b.as_secs_f64() <= a.as_secs_f64() * factor,
        "{a:?} then {b:?}"
    );
}

/// Each access after an early exit asks whether a wait comes between them
/// (early_exit.rs ▸ ExitIndex::waits_between).
#[test]
#[ignore = "pre-release: a timing bound, which needs a quiet core"]
fn prerelease_timing_many_early_exits_each_followed_by_an_access_are_linear() {
    let mk = |n: usize| {
        let mut s = format!("{KILLED_BALL}task t(b: Ball?) {{\n");
        for _ in 0..n {
            s.push_str("  if b == none { return }\n  b.vx = 1\n");
        }
        s.push_str("}\n");
        s
    };
    grows_at_most(&mk(1000), &mk(4000), 8.0);
}
