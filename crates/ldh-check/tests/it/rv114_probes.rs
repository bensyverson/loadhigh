//! Review rv114: probes of 1a60329a (review rv111's start-rule fixes:
//! default_cycles.rs, const_let.rs's memo and `cut`, start_walk.rs's
//! walk). A red probe is a finding.

use super::rv101_probes::diags_files;

/// The check's time on a thread with a 256 MiB stack, so the walk's
/// recursion (the next probe's finding) cannot abort a timing.
fn millis(src: &str) -> u128 {
    let src = src.to_owned();
    std::thread::Builder::new()
        .stack_size(256 << 20)
        .spawn(move || {
            let parses = [ldh_syntax::check("t.ldh", &src)];
            let start = std::time::Instant::now();
            let _ = ldh_check::check(&parses);
            start.elapsed().as_millis()
        })
        .expect("a thread")
        .join()
        .expect("the check")
}

/// Each diagnostic's line, code and message.
fn show(src: &str) -> Vec<String> {
    diags_files(&[("t.ldh", src)])
        .iter()
        .map(|d| format!("{} {}: {}", d.primary.line, d.code.name(), d.message))
        .collect()
}

const SCENE: &str = "scene S {\n  loop { yield }\n}\nstart S\n";

/// `n` records whose default calls a fn that constructs the next record,
/// the last fn constructing the first (one cycle through every default,
/// refused once as D-RECURSION), and a `let` calling each fn. With
/// `read`, f0 reads `held` after its construction.
fn let_cycle_reading(n: usize, read: bool) -> String {
    let mut s = String::from(SCENE);
    for i in 0..n {
        let next = (i + 1) % n;
        let body = if read && i == 0 {
            format!("  let a = R{next}().x\n  if held.a {{\n    return a\n  }}\n  return 0\n")
        } else {
            format!("  return R{next}().x\n")
        };
        s.push_str(&format!(
            "record R{i} {{ x: u8 = f{i}() }}\nfn f{i}() -> u8 {{\n{body}}}\n"
        ));
    }
    for i in 0..n {
        s.push_str(&format!("let L{i}: u8 = f{i}()\n"));
    }
    s
}

fn let_cycle(n: usize) -> String {
    let_cycle_reading(n, false)
}

/// const_let.rs's `cut` left every body on a cycle unmemoized, so each
/// `let` that reaches the cycle walked all of it again: n lets over a
/// cycle of n bodies cost n². Before 1a60329a every body was memoized
/// once (with a partial answer, rv111 F1). Measured 2026-11-15 with
/// `ldh check` (debug build, load ~6) on the same shape with a `var`
/// per fn as well: n = 125 / 250 / 500 at 0.22 / 0.66 / 2.33 s; without
/// the lets 0.23 s at 500; the acyclic chain 0.16 / 0.31 s at 250 / 500.
/// The program is refused, but the checker's time must stay linear on
/// every input (gotchas ▸ "A scan per form passes the warm suite and
/// goes quadratic"). Fixed by solving each strongly connected component
/// of bodies once (const_let/reads.rs).
#[test]
#[ignore = "pre-release: measures time (a linearity probe)"]
fn prerelease_timing_rv114_lets_over_a_cycle_through_defaults_are_linear() {
    let small = millis(&let_cycle(250)).max(20);
    let big = millis(&let_cycle(1000));
    eprintln!("let cycle 250: {small} ms, 1000: {big} ms");
    assert!(big <= small * 8, "250: {small} ms, 1000: {big} ms");
}

/// The same with a read on the cycle, so every `let` is refused and each
/// names a read: the bodies whose calls lead round the cycle back to
/// themselves name the cycle's read, found once (quadratic at 1a60329a:
/// each `let`'s search walked the cycle to f0's read).
#[test]
#[ignore = "pre-release: measures time (a linearity probe)"]
fn prerelease_timing_rv114_lets_over_a_cycle_with_a_read_are_linear() {
    let small = millis(&let_cycle_reading(250, true)).max(20);
    let big = millis(&let_cycle_reading(1000, true));
    eprintln!("let cycle with a read 250: {small} ms, 1000: {big} ms");
    assert!(big <= small * 8, "250: {small} ms, 1000: {big} ms");
}

/// A cycle with no read refuses the cycle once, and no `let`.
#[test]
fn rv114_lets_over_a_cycle_with_no_read_are_constant() {
    let codes: Vec<String> = diags_files(&[("t.ldh", &let_cycle(3))])
        .iter()
        .map(|d| d.code.name().to_owned())
        .collect();
    assert_eq!(codes, ["D-RECURSION"]);
}

/// Every `let` over a cycle with one read names it, wherever the cycle is
/// entered.
#[test]
fn rv114_every_let_over_a_cycle_with_a_read_names_it() {
    let lets: Vec<String> = show(&let_cycle_reading(3, true))
        .into_iter()
        .filter(|d| d.contains("D-LET-NOT-CONSTANT"))
        .collect();
    assert_eq!(lets.len(), 3, "{lets:?}");
    assert!(
        lets.iter().all(|d| d.contains("cannot read held")),
        "{lets:?}"
    );
}

/// Two fns reaching each other through two records' defaults, each
/// reading a button after its construction.
const TWO_READS: &str = "record P { x: u8 = f(0) }\nrecord Q { x: u8 = g(0) }\nfn f(n: u8) -> u8 {\n  if n > 0 {\n    return Q().x\n  }\n  if held.a {\n    return 1\n  }\n  return 0\n}\nfn g(n: u8) -> u8 {\n  if n > 0 {\n    return P().x\n  }\n  if pressed.b {\n    return 1\n  }\n  return 0\n}\n";

/// A body whose first call leads round its cycle back to itself names
/// its own read; a body with none (a default here) names the cycle's
/// first read in source order. At 1a60329a each `let` named the read its
/// own search met first, which went round the cycle: K1 named g's
/// `pressed`, K2 f's `held`, K3 `pressed`. One answer per body is what
/// makes the search linear (review rv114 F4); every answer is a read the
/// `let` reaches, so no verdict changes.
#[test]
fn rv114_a_let_entering_a_cycle_names_its_entrys_own_read() {
    let src = format!("{SCENE}{TWO_READS}let K1: u8 = f(1)\nlet K2: u8 = g(1)\nlet K3: P = P()\n");
    assert_eq!(
        show(&src),
        [
            "7 D-RECURSION: fn f calls itself via the default of Q.x",
            "25 D-LET-NOT-CONSTANT: let K1 is evaluated at compile time, so it cannot read held (f(1))",
            "26 D-LET-NOT-CONSTANT: let K2 is evaluated at compile time, so it cannot read pressed (g(1))",
            "27 D-LET-NOT-CONSTANT: let K3 is evaluated at compile time, so it cannot read held (P())",
        ]
    );
}

/// A body whose first calls reach a read before any comes back names that
/// read, as each `let`'s own search did at 1a60329a.
#[test]
fn rv114_a_let_whose_first_calls_reach_a_read_names_that_read() {
    let src = format!(
        "{SCENE}record P {{ x: u8 = f(0) }}\nfn f(n: u8) -> u8 {{\n  if n > 0 {{\n    return g()\n  }}\n  if held.a {{\n    return 1\n  }}\n  return 0\n}}\nfn g() -> u8 {{\n  if pressed.b {{\n    return 1\n  }}\n  return P().x\n}}\nlet K1: u8 = f(1)\n"
    );
    let lets: Vec<String> = show(&src)
        .into_iter()
        .filter(|d| d.contains("D-LET-NOT-CONSTANT"))
        .collect();
    assert_eq!(
        lets,
        [
            "21 D-LET-NOT-CONSTANT: let K1 is evaluated at compile time, so it cannot read pressed (f(1))"
        ]
    );
}

/// A chain of `n` fns, each calling the next, and a `let` of the first.
fn let_over_fn_chain(n: usize) -> String {
    let mut s = String::from(SCENE);
    for i in 0..n {
        let body = if i + 1 < n {
            format!("f{}()", i + 1)
        } else {
            "1".to_owned()
        };
        s.push_str(&format!("fn f{i}() -> u8 {{\n  return {body}\n}}\n"));
    }
    s.push_str("let K: u8 = f0()\n");
    s
}

/// const_let.rs ▸ Walk::run_time recursed through each `fn` body a `let`
/// calls (fn_body → run_time → the body's nodes → fn_body), so a long
/// acyclic chain overflowed the stack: `ldh check` (debug, the main
/// thread's 8 MiB) aborted with "has overflowed its stack" at a 600-fn
/// chain under one `let` (300 passes); with `var`s instead of `let`s
/// a 1000-fn chain checks in 0.3 s, since start_walk.rs's walk keeps an
/// explicit stack. lldb put the overflow in Walk::run_time. The
/// recursion predated 1a60329a, which kept it. An overflow aborts the
/// whole test binary with no FAILED line.
#[test]
fn rv114_a_let_over_a_long_fn_chain_does_not_overflow() {
    let src = let_over_fn_chain(1000);
    let parses = [ldh_syntax::check("t.ldh", &src)];
    let checked = ldh_check::check(&parses);
    assert!(
        checked
            .diagnostics
            .iter()
            .all(|d| d.severity != ldh_diag::Severity::Error),
        "an acyclic chain is refused"
    );
}

/// The same chain through defaults: each fn constructs the next record,
/// whose default calls the next fn.
#[test]
fn rv114_a_let_over_a_long_default_chain_does_not_overflow() {
    let n = 1000;
    let mut src = String::from(SCENE);
    for i in 0..n {
        let body = if i + 1 < n {
            format!("R{}().x", i + 1)
        } else {
            "1".to_owned()
        };
        src.push_str(&format!(
            "record R{i} {{ x: u8 = f{i}() }}\nfn f{i}() -> u8 {{\n  return {body}\n}}\n"
        ));
    }
    src.push_str("let K: u8 = f0()\nlet K2: R0 = R0()\n");
    let parses = [ldh_syntax::check("t.ldh", &src)];
    let checked = ldh_check::check(&parses);
    let errors: Vec<_> = checked
        .diagnostics
        .iter()
        .filter(|d| d.severity == ldh_diag::Severity::Error)
        .map(|d| d.message.clone())
        .collect();
    assert!(errors.is_empty(), "an acyclic chain is refused: {errors:?}");
}
