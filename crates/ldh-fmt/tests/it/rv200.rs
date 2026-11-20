//! Review rv200's probes of `ldh fmt` (commit c68bebe5).

use crate::support::{fmt, root};

/// The first line that differs between two texts.
fn diff(a: &str, b: &str) -> String {
    for (i, (x, y)) in a.lines().zip(b.lines()).enumerate() {
        if x != y {
            return format!("line {}:\n  - {x}\n  + {y}", i + 1);
        }
    }
    "lengths differ".into()
}

/// A wrapped line's first part that still does not fit (layout.rs
/// `wrap_point`: "or the first if none does") is written too long, and
/// only the rest is wrapped again; the next run wraps that first part, so
/// fmt(fmt(x)) != fmt(x) and `fmt --check` fails right after `fmt`.
#[test]
#[ignore = "red probe: a too-long first part of a wrapped line is not wrapped again (idempotence)"]
fn rv200_wrap_first_part_too_long_is_not_idempotent() {
    let b = "b".repeat(60);
    let c = "c".repeat(40);
    let src = format!("scene S {{\n  f(a, g({b}, {c}), d)\n}}\n");
    let once = fmt(&src);
    let twice = fmt(&once);
    assert_eq!(twice, once, "\n--- once ---\n{once}--- twice ---\n{twice}");
}

/// The same defect in a program in the repository, which the corpus test
/// does not reach (it reads no folder under crates/*/tests).
#[test]
#[ignore = "red probe: crates/ldh-std/tests/sequencer_sound.ldh does not format idempotently"]
fn rv200_sequencer_sound_is_not_idempotent() {
    let src =
        std::fs::read_to_string(root().join("crates/ldh-std/tests/sequencer_sound.ldh")).unwrap();
    let once = fmt(&src);
    let twice = fmt(&once);
    assert!(twice == once, "{}", diff(&once, &twice));
}

/// A long one-line list costs cubic time: `wrap_point` renders (and
/// lexes each token pair of) every candidate's prefix, and runs again on
/// each rest. Measured in release: 500 items 73 ms, 1000 526 ms, 2000
/// 4.5 s (x8 per doubling).
#[test]
#[ignore = "red probe: wrapping a long line is cubic in its tokens"]
fn rv200_timing_long_list_line_wraps_in_near_linear_time() {
    let time = |n: usize| {
        let items: Vec<String> = (0..n).map(|i| i.to_string()).collect();
        let src = format!("scene S {{\n  let xs = [{}]\n}}\n", items.join(", "));
        let t = std::time::Instant::now();
        fmt(&src);
        t.elapsed().as_secs_f64()
    };
    let (small, large) = (time(400), time(800));
    assert!(
        large < small * 3.0,
        "doubling the line took {:.1}x as long ({small:.3}s -> {large:.3}s)",
        large / small
    );
}
