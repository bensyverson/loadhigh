//! Review rv114: probes of 1a60329a (review rv111's start-rule fixes:
//! default_cycles.rs, const_let.rs's memo and `cut`, start_walk.rs's
//! walk). A red probe is a finding.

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

/// `n` records whose default calls a fn that constructs the next record,
/// the last fn constructing the first (one cycle through every default,
/// refused once as D-RECURSION), and a `let` calling each fn.
fn let_cycle(n: usize) -> String {
    let mut s = String::from("scene S {\n  loop { yield }\n}\nstart S\n");
    for i in 0..n {
        let next = (i + 1) % n;
        s.push_str(&format!(
            "record R{i} {{ x: u8 = f{i}() }}\nfn f{i}() -> u8 {{\n  return R{next}().x\n}}\n"
        ));
    }
    for i in 0..n {
        s.push_str(&format!("let L{i}: u8 = f{i}()\n"));
    }
    s
}

/// const_let.rs's `cut` leaves every body on a cycle unmemoized, so each
/// `let` that reaches the cycle walks all of it again: n lets over a
/// cycle of n bodies cost n². Before 1a60329a every body was memoized
/// once (with a partial answer, rv111 F1). Measured 2026-11-15 with
/// `ldh check` (debug build, load ~6) on the same shape with a `var`
/// per fn as well: n = 125 / 250 / 500 at 0.22 / 0.66 / 2.33 s; without
/// the lets 0.23 s at 500; the acyclic chain 0.16 / 0.31 s at 250 / 500.
/// The program is refused, but the checker's time must stay linear on
/// every input (gotchas ▸ "A scan per form passes the warm suite and
/// goes quadratic").
#[test]
#[ignore = "red probe: rv114, const_let's cut is quadratic in lets over a cycle (measures time)"]
fn rv114_lets_over_a_cycle_through_defaults_are_linear() {
    let small = millis(&let_cycle(250)).max(20);
    let big = millis(&let_cycle(1000));
    eprintln!("let cycle 250: {small} ms, 1000: {big} ms");
    assert!(big <= small * 8, "250: {small} ms, 1000: {big} ms");
}

/// A chain of `n` fns, each calling the next, and a `let` of the first.
fn let_over_fn_chain(n: usize) -> String {
    let mut s = String::from("scene S {\n  loop { yield }\n}\nstart S\n");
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

/// const_let.rs ▸ Walk::run_time recurses through each `fn` body a `let`
/// calls (fn_body → run_time → the body's nodes → fn_body), so a long
/// acyclic chain overflows the stack: `ldh check` (debug, the main
/// thread's 8 MiB) aborts with "has overflowed its stack" at a 600-fn
/// chain under one `let` (300 passes); with `var`s instead of `let`s
/// a 1000-fn chain checks in 0.3 s, since start_walk.rs's walk keeps an
/// explicit stack. lldb puts the overflow in Walk::run_time. The
/// recursion predates 1a60329a, which kept it. An overflow aborts the
/// whole test binary with no FAILED line, so run this alone.
#[test]
#[ignore = "red probe: rv114, const_let's walk overflows the stack on a long fn chain (aborts the binary)"]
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
