//! Review rv48's probes of the elaborator's literal-local inference
//! (commit 2c6b320) and its declaration facts (1ae4bbc), copied from the
//! review's probe file for the findings leaf `CwEQD3` fixes. Its probes of
//! the event payload inference went with the inference (rulings ▸
//! Eighty-first round 1).

use super::core_elab_stmts::{DECLS, probe};

/// Today's checker's error diagnostics.
fn old_diags(src: &str) -> Vec<String> {
    let src = format!("{DECLS}{src}\n");
    let p = ldh_syntax::check("t.ldh", &src);
    assert!(p.errors().is_empty(), "{:?}", p.errors());
    ldh_check::check(&[p])
        .diagnostics
        .iter()
        .filter(|d| d.code.name().starts_with("D-"))
        .map(|d| format!("{} {}", d.code.name(), d.message))
        .collect()
}

/// A literal-only local stepped by `k = k + 1` and then given a typed
/// value: part 12 Revision 14 recorded it as D-ANNOTATION-NEEDED in the
/// elaborator; since rulings ▸ Eighty-first round 2 the local is a `u8`
/// and the typed write is held to it, D-NARROWING.
#[test]
fn rv48_a_stepped_literal_local_then_a_typed_write_is_held_to_its_type() {
    let src = "proc p() {\n  var k = 0\n  k = k + 1\n  k = w\n}";
    // The checker refuses it since the cut-over (leaf kVipam).
    assert!(!old_diags(src).is_empty());
    let p = probe(src);
    assert!(
        p.diags.iter().any(|d| d.starts_with("D-NARROWING")),
        "{:?}",
        p.diags
    );
}

// ---- cost ------------------------------------------------------------------

/// Seconds `ldh_check::check` takes on `src` (best of three).
fn secs(src: &str) -> f64 {
    let p = ldh_syntax::check("t.ldh", src);
    assert!(p.errors().is_empty(), "{:?}", &p.errors()[..1]);
    let files = [p];
    (0..3)
        .map(|_| {
            let t = std::time::Instant::now();
            let c = ldh_check::check(&files);
            assert!(
                c.runnable().is_some(),
                "{:?}",
                c.diagnostics.iter().take(2).collect::<Vec<_>>()
            );
            t.elapsed().as_secs_f64()
        })
        .fold(f64::MAX, f64::min)
}

/// infer_locals.rs ▸ scan ended with `writes.retain(|s, _| decls.iter().any(
/// |d| d.slot == *s))`: for each local written, a scan of every
/// literal-only declaration, so a body of n literal-only locals each
/// written cost n². Measured as the time of a body of n such locals over
/// the time of a body of n locals never written (no retain work), at two
/// sizes: linear work keeps the excess per local flat.
#[test]
#[ignore = "pre-release: a timing probe"]
fn prerelease_timing_rv48_literal_locals_with_writes_stay_linear() {
    let body = |n: usize, written: bool| {
        let mut s = String::from("proc go() {\n");
        for i in 0..n {
            s.push_str(&format!("  var k{i} = 0\n"));
            if written {
                s.push_str(&format!("  k{i} = 1\n"));
            } else {
                s.push_str(&format!("  x = k{i}\n"));
            }
        }
        s.push_str("}\nvar x: u8 = 0\n");
        s
    };
    let excess = |n: usize| {
        let (w, r) = (secs(&body(n, true)), secs(&body(n, false)));
        eprintln!("n={n}: written {w:.3}s, read {r:.3}s");
        (w - r).max(0.0) / n as f64
    };
    let (small, big) = (excess(4000), excess(16000));
    eprintln!("excess per local: n=4000 {small:e}s, n=16000 {big:e}s");
    assert!(
        big < small * 2.0 + 1e-6,
        "n=4000 {small:e}, n=16000 {big:e}"
    );
}

/// program_facts.rs ▸ fact found each actor's kind with
/// `prog.kinds.iter_mut().find(|k| k.name == name)`, and every item of no
/// other case (procs, records, vars, assets…) its asset with
/// `prog.assets.iter_mut().find(…)`: items × kinds and items × assets.
/// Measured as the time per actor of a program of n actors at two sizes.
#[test]
#[ignore = "pre-release: a timing probe"]
fn prerelease_timing_rv48_many_actors_stay_linear() {
    let prog = |n: usize| {
        let mut s = String::new();
        for i in 0..n {
            s.push_str(&format!("actor A{i} 8x8 {{\n  loop {{ yield }}\n}}\n"));
        }
        s
    };
    let per = |n: usize| {
        let t = secs(&prog(n));
        eprintln!("n={n}: {t:.3}s");
        t / n as f64
    };
    let (small, big) = (per(2000), per(8000));
    assert!(big < small * 2.0, "n=2000 {small:e}, n=8000 {big:e}");
}
