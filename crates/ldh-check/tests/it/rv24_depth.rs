//! Review rv24's depth and time probes of the flow-typing walk
//! (optional_flow.rs) and of the condition clauses: deep nests run on the
//! 2 MiB test thread in a debug build; the timing ones are pre-release.

const DECLS: &str = "actor Ball 8x8 {\n  vx: i8 = 0\n}\nvar flag: bool = false\n";

fn diags(src: &str) -> Vec<String> {
    let p = ldh_syntax::check("t.ldh", src);
    assert!(p.errors().is_empty(), "{:?}", &p.errors()[..1]);
    ldh_check::check(&[p])
        .diagnostics
        .iter()
        .map(|d| format!("{} :{}", d.code.name(), d.primary.line))
        .collect()
}

/// The largest `n` for which `make(n)` parses, as depth.rs finds it.
fn deepest_accepted(make: &dyn Fn(usize) -> String) -> usize {
    let ok = |n: usize| ldh_syntax::check("t.ldh", &make(n)).errors().is_empty();
    let (mut lo, mut hi) = (1, 2);
    while ok(hi) && hi < 2048 {
        (lo, hi) = (hi, hi * 2);
    }
    while hi - lo > 1 {
        let mid = (lo + hi) / 2;
        if ok(mid) {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    lo
}

fn nested_ifs(n: usize) -> String {
    format!(
        "{DECLS}proc f(b: Ball?) {{\n  {}b.vx = 1{}\n}}\n",
        "if b != none, flag { ".repeat(n),
        " } else { return }".repeat(n)
    )
}

fn nested_guards(n: usize) -> String {
    format!(
        "{DECLS}proc f(b: Ball?) {{\n  {}b.vx = 1{}\n}}\n",
        "if flag {\n guard let s = b, flag else { return }\n ".repeat(n),
        "\n }".repeat(n)
    )
}

/// Nested chained `if`s and guards at the parser's deepest and past it run
/// within the test thread's stack.
#[test]
fn nested_chains_and_guards_check_at_the_parsers_limit() {
    let shapes: [&dyn Fn(usize) -> String; 2] = [&nested_ifs, &nested_guards];
    for make in shapes {
        let n = deepest_accepted(make);
        assert!(n > 1, "{}", make(1));
        let _ = diags(&make(n));
        let p = ldh_syntax::check("t.ldh", &make(n + 50));
        let _ = ldh_check::check(&[p]);
    }
}

// The three shapes below tested `b` again after it was narrowed until leaf
// `VFAGKn` made that D-NEVER-NONE (rulings ▸ Forty-eighth round 26), and
// narrowed by a test until rulings ▸ Seventy-sixth round 1 made `let b`
// the one way: each now unwraps once, then reads, or ends the unwrapping
// before unwrapping again, so the walk still unwraps and reads at every
// step.

/// `let b`, then `2n` clauses, alternately a read through it and a test of
/// the flag.
fn clause_chain(n: usize) -> String {
    format!(
        "{DECLS}proc f(b: Ball?) {{\n  if let b, {}flag {{\n    b.vx = 1\n  }}\n}}\n",
        "b.vx > 0, flag, ".repeat(n)
    )
}

/// One `&&` chain of `2n` operands, alternately a read through an
/// unwrapped `b` and a test of the flag.
fn and_chain(n: usize) -> String {
    format!(
        "{DECLS}proc f(b: Ball?) {{\n  if let b {{\n    flag = {}flag\n  }}\n}}\n",
        "b.vx > 0 && flag && ".repeat(n)
    )
}

/// `n` statements of unwraps and reads, each assignment ending what the
/// one before unwrapped.
fn unwraps_and_clauses(n: usize) -> String {
    let mut s = format!("{DECLS}proc f(p: Ball?, c: Ball?) {{\n  var b: Ball? = p\n");
    for _ in 0..n {
        s.push_str("  if let b {\n    b.vx = 1\n  }\n  b = c\n  if flag, let c { c.vx = 1 }\n");
    }
    s.push_str("}\n");
    s
}

#[test]
fn long_chains_and_bodies_check_clean() {
    assert_eq!(diags(&clause_chain(500)), Vec::<String>::new());
    assert_eq!(diags(&and_chain(500)), Vec::<String>::new());
    assert_eq!(diags(&unwraps_and_clauses(500)), Vec::<String>::new());
}

/// The fastest of three checks of `src`.
fn time(src: &str) -> std::time::Duration {
    let parses = [ldh_syntax::check("t.ldh", src)];
    assert!(parses[0].errors().is_empty());
    (0..3)
        .map(|_| {
            let t = std::time::Instant::now();
            let _ = ldh_check::check(&parses);
            t.elapsed()
        })
        .min()
        .expect("three runs")
}

/// Four times the input must cost at most eight times the time (linear,
/// with room for noise; quadratic would be sixteen).
fn linear(make: &dyn Fn(usize) -> String, n: usize) {
    let (a, b) = (time(&make(n)), time(&make(4 * n)));
    let a = a.max(std::time::Duration::from_millis(2));
    assert!(b.as_secs_f64() <= a.as_secs_f64() * 8.0, "{a:?} then {b:?}");
}

#[test]
#[ignore = "pre-release: a timing bound, which needs a quiet core"]
fn prerelease_timing_a_long_clause_chain_is_linear() {
    linear(&clause_chain, 1000);
}

/// A long `&&` chain was superlinear in the checker before flow typing saw
/// it (rv24 measured `flag && flag && …`, 1,017 operands against 255:
/// 13 ms then 169 ms, debug build, so not this walk's; fixed in review
/// rv26 F8, rv26_probes.rs ▸ prerelease_timing_a_long_and_chain_is_linear), so
/// this bounds what the walk's tests and reads add: at most twice the
/// plain chain's time (rv24: 1.6 times).
#[test]
#[ignore = "pre-release: a timing bound, which needs a quiet core"]
fn prerelease_timing_a_long_and_chain_of_tests_costs_about_a_plain_one() {
    let plain = |n: usize| {
        format!(
            "{DECLS}proc f(b: Ball?) {{\n  flag = {}flag\n}}\n",
            "flag && flag && ".repeat(n)
        )
    };
    let n = deepest_accepted(&and_chain).min(deepest_accepted(&plain));
    assert!(n >= 200, "{n}");
    let (p, t) = (time(&plain(n)), time(&and_chain(n)));
    assert!(t.as_secs_f64() <= p.as_secs_f64() * 2.0, "{p:?} then {t:?}");
}

#[test]
#[ignore = "pre-release: a timing bound, which needs a quiet core"]
fn prerelease_timing_a_body_of_unwraps_and_clauses_is_linear() {
    linear(&unwraps_and_clauses, 1250);
}
