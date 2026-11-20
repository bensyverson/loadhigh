//! Probes from the independent review rv17 of `10f4324`: event binder
//! types to a fixed point (event_types.rs), `admit` (events.rs), holes in
//! a top-level `let` (const_let.rs) and the shared literal ranges
//! (write.rs). Each asserts the behavior the design states; the ignored
//! ones are red today, each with its reason.
//!
//! Its probes of the event payload inference went with the inference
//! (rulings ▸ Eighty-first round 1: a payload is declared).

use ldh_diag::Diagnostic;

fn checked(src: &str) -> Vec<Diagnostic> {
    let parse = ldh_syntax::check("t.ldh", src);
    assert!(parse.errors().is_empty(), "{src}\n{:?}", parse.errors());
    let parses = [parse];
    ldh_check::check(&parses).diagnostics
}

/// Each diagnostic as `CODE: message :line`.
fn all(src: &str) -> Vec<String> {
    checked(src)
        .iter()
        .map(|d| format!("{}: {} :{}", d.code.name(), d.message, d.primary.line))
        .collect()
}

fn of(src: &str, code: &str) -> Vec<Diagnostic> {
    checked(src)
        .into_iter()
        .filter(|d| d.code.name() == code)
        .collect()
}

// ---- the fixed point's give-up ---------------------------------------------

// ---- cost --------------------------------------------------------------------

fn time(src: &str) -> std::time::Duration {
    let parses = [ldh_syntax::check("t.ldh", src)];
    assert!(parses[0].errors().is_empty(), "{:?}", parses[0].errors());
    (0..3)
        .map(|_| {
            let t = std::time::Instant::now();
            let _ = ldh_check::check(&parses);
            t.elapsed()
        })
        .min()
        .expect("three runs")
}

// ---- admit: green coverage ---------------------------------------------------

// ---- holes in a top-level `let` ----------------------------------------------

/// 08 ▸ D-PROC-IN-EXPRESSION ▸ Revision 42: a qualified proc call in a hole
/// (`m.f()`) is refused, and it is in a body; Revision 45 then says the
/// top-level `let` case is "a bare-name call only", so this is a stated
/// limit, not a slip: const_let.rs:117-124 takes only a `NameRef` callee.
#[test]
fn a_qualified_proc_in_a_hole_of_a_top_level_let_is_refused() {
    // `sequencer.load` has no result: D-NO-RESULT, and not
    // D-PROC-IN-EXPRESSION as well (rulings ▸ Forty-seventh round 1; this
    // expected D-PROC-IN-EXPRESSION before), in a body and at top level.
    let body = "use std.sequencer\nproc q() {\n  text \"a {sequencer.load(1)}\" at (0, 0)\n}\n";
    assert_eq!(
        all(body),
        ["D-NO-RESULT: sequencer.load(1) has no result, so it is no value :3"]
    );
    let top = "use std.sequencer\nlet T: text = \"a {sequencer.load(1)}\"\n";
    assert_eq!(
        all(top),
        ["D-NO-RESULT: sequencer.load(1) has no result, so it is no value :2"]
    );
}

/// A top-level `var`'s template with a proc in a hole: a body would refuse
/// it (Revision 24) and a top-level `let` does now (Revision 45), but a
/// `var`'s initializer is neither, and it is silent.
#[test]
fn a_proc_in_a_hole_of_a_top_level_var_is_refused() {
    let src = "var T: text = \"{rand(0, 3)}\"\n";
    assert_eq!(of(src, "D-PROC-IN-EXPRESSION").len(), 1, "{:#?}", all(src));
}

#[test]
fn holes_in_a_top_level_let_are_judged_as_built() {
    // An imported proc by its bare name, a proc inside a fn's argument, two
    // holes: each call is reported once, and nothing else.
    // `load` has no result: D-NO-RESULT as well (Forty-sixth round 9).
    // A call with no result is that alone, not D-PROC-IN-EXPRESSION as well
    // (rulings ▸ Forty-seventh round 1; this expected both before).
    let src = "use std.sequencer { load }\nlet T: text = \"a {load(1)}\"\n";
    assert_eq!(
        all(src),
        ["D-NO-RESULT: load(1) has no result, so it is no value :2"],
    );
    let src =
        "fn f(x: u8) -> u8 {\n  return x\n}\nlet T: text = \"{f(rand(0, 3))} {rand(0, 3)}\"\n";
    let got = all(src);
    assert_eq!(got.len(), 2, "{got:#?}");
    assert!(
        got.iter().all(|d| d.starts_with("D-PROC-IN-EXPRESSION")),
        "{got:#?}"
    );
    // Run-time state in a hole is read where the template is shown.
    let src = "var n: u8 = 0\nlet T: text = \"{n} {held.a} {ticks}\"\n";
    assert_eq!(all(src), Vec::<String>::new());
    // Outside the hole it is still refused, once.
    let src = "var n: u8 = 0\nlet T: u8 = n + 1\nlet U: text = \"{n}\"\n";
    let got = all(src);
    assert_eq!(got.len(), 1, "{got:#?}");
    assert!(got[0].starts_with("D-LET-NOT-CONSTANT"), "{got:#?}");
}

/// Thousands of top-level lets with holes are linear.
#[test]
#[ignore = "pre-release: a timing bound, which needs a quiet core"]
fn prerelease_timing_many_top_level_lets_with_holes_are_linear() {
    let mk = |n: usize| {
        let mut s = String::from("var n: u8 = 0\n");
        for i in 0..n {
            s.push_str(&format!("let T{i}: text = \"hp {{n}} {{rand(0, 3)}}\"\n"));
        }
        s
    };
    let (a, b) = (time(&mk(1000)), time(&mk(8000)));
    eprintln!("1000: {a:?}  8000: {b:?}");
    assert!(
        b.as_secs_f64() <= a.as_secs_f64() * 16.0,
        "{a:?} then {b:?}"
    );
}
