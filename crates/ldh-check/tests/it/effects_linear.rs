//! The effect pass's cost grows with the program, not faster (03 ▸
//! Inference: checking is linear in program size). A test times one shape
//! at two sizes and bounds the ratio far under what the old cost gave:
//! D-REF-ACROSS-WAIT walked each loop's body twice, so nested loops cost
//! 2^depth. (A timing test of the closure's de-duplication was tried and
//! dropped: under parallel load its quadratic term stayed inside the noise.)

use std::time::{Duration, Instant};

/// The fastest of three checks of `src`.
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

#[track_caller]
fn grows_at_most(small: &str, large: &str, factor: f64) {
    let (a, b) = (time(small), time(large));
    // A floor, so timer noise on a tiny program cannot fail the test.
    let a = a.max(Duration::from_millis(2));
    assert!(
        b.as_secs_f64() <= a.as_secs_f64() * factor,
        "{a:?} then {b:?}"
    );
}

#[test]
#[ignore = "pre-release: a timing bound, which needs a quiet core"]
fn prerelease_timing_nested_whiles_holding_a_reference_are_linear() {
    // Each level doubled the walk before: 12 levels to 24 is 4096 times.
    let mk = |n: usize| {
        let open = "while c {\n".repeat(n);
        let close = "}\n".repeat(n);
        format!(
            "actor B 8x8 {{\n  on press a {{ kill }}\n}}\npool bs: B[2]\nvar c: bool = false\ntask t(b: B) {{\n{open}b.pos.x = 1\nwait 1\n{close}}}\n"
        )
    };
    grows_at_most(&mk(12), &mk(24), 8.0);
}
