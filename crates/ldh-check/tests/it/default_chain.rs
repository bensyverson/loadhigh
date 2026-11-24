//! The start walks over a chain of record defaults (review rv252 F4, leaf
//! `xTSdIy`): record `R<i>` defaults `a` to a call and `p` to an
//! `R<i-1>()`, and `var g<i>` starts at `R<i>`'s defaults, so `g<i>`'s
//! start reaches the calls of `R0` to `R<i>`. A proc there is
//! D-PROC-IN-EXPRESSION once per call, at the first start that reaches it
//! (it was once per start and call, `n²/2` reports), and the task calls
//! D-TASK-NEVER-WAITS reads keep their first start; the walks enter each
//! body once for the whole program, not once per start.
//! `scripts/default_chain.py` writes the same chain for `ldh check`.
//!
//! With `a` reading a `var` instead of calling (leaf `McuF5a`), each
//! `g<i>`'s start reaches the reads of `R0` to `R<i>`: one declared after
//! every `g<i>` is D-VAR-NOT-STARTED once per `var` and read (`n`
//! reports), and each start's walk stops at the bodies that reach no read
//! it has not reported (it walked all `i`, `n²/2` bodies).

use ldh_diag::{Code, Diagnostic};

use super::rv101_probes::diags_files;

/// A task, a `fn` and a proc, each giving a `u8`, and a scene. A test's
/// own declarations start on line 14.
const BASE: &str = "task t() -> u8 {\n  return 3\n}\nfn f() -> u8 {\n  return 3\n}\nvar cnt: u8 = 0\nproc p() -> u8 {\n  cnt += 1\n  return cnt\n}\nscene S {\n  loop { yield }\n}\nstart S\n";

/// The chain's records `R0` to `R<n-1>`, each calling `callee`.
fn records(n: usize, callee: &str) -> String {
    records_of(n, &format!("{callee}()"))
}

/// The chain's records `R0` to `R<n-1>`, each defaulting `a` to `expr`.
fn records_of(n: usize, expr: &str) -> String {
    let mut s = String::new();
    for i in 0..n {
        if i == 0 {
            s.push_str(&format!("record R0 {{\n  a: u8 = {expr}\n}}\n"));
        } else {
            s.push_str(&format!(
                "record R{i} {{\n  a: u8 = {expr},\n  p: R{} = R{}()\n}}\n",
                i - 1,
                i - 1
            ));
        }
    }
    s
}

/// The chain of depth `n` calling `callee`, with `var g<i>: R<i>` for
/// each `i`, after [`BASE`].
fn chain(n: usize, callee: &str) -> String {
    chain_of(n, &format!("{callee}()"))
}

/// The chain of depth `n` defaulting each `a` to `expr`, with
/// `var g<i>: R<i>` for each `i`, after [`BASE`].
fn chain_of(n: usize, expr: &str) -> String {
    let mut s = format!("{BASE}{}", records_of(n, expr));
    for i in 0..n {
        s.push_str(&format!("var g{i}: R{i}\n"));
    }
    s
}

/// The chain of depth `n` whose defaults read `var later`, declared last.
fn late_chain(n: usize) -> String {
    format!("{}var later: u8 = 3\n", chain_of(n, "later"))
}

/// The chain of depth `n` whose defaults read `var later`, declared last,
/// with `n` `var`s of its deepest record, so each start reaches all `n`
/// reads: the walk's share of the check grows fastest.
fn deep_late_chain(n: usize) -> String {
    let mut s = format!("{BASE}{}", records_of(n, "later"));
    for i in 0..n {
        s.push_str(&format!("var g{i}: R{}\n", n - 1));
    }
    s.push_str("var later: u8 = 3\n");
    s
}

/// The chain of depth `n` whose defaults read [`BASE`]'s `var cnt`,
/// declared first: clean.
fn early_chain(n: usize) -> String {
    chain_of(n, "cnt")
}

fn diags(src: &str) -> Vec<Diagnostic> {
    diags_files(&[("t.ldh", src)])
}

/// Each D-PROC-IN-EXPRESSION's message.
fn procs(src: &str) -> Vec<String> {
    diags(src)
        .into_iter()
        .filter(|d| d.code == Code::ProcInExpression)
        .map(|d| d.message)
        .collect()
}

fn power_on(record: usize, var: &str) -> String {
    format!(
        "p() in the default of R{record}.a would run at power-on, when var {var} starts, outside every trail"
    )
}

#[test]
fn a_proc_in_a_chain_of_record_defaults_is_reported_once_per_call() {
    let want: Vec<String> = (0..4).map(|i| power_on(i, &format!("g{i}"))).collect();
    assert_eq!(procs(&chain(4, "p")), want);
}

#[test]
fn two_vars_starting_one_proc_default_report_it_once_at_the_first() {
    let src = format!("{BASE}{}var a: R0\nvar b: R0\n", records(1, "p"));
    assert_eq!(procs(&src), [power_on(0, "a")]);
}

/// A call only a later start reaches is still reported, at that start,
/// though its walk passes a body an earlier start walked.
#[test]
fn a_later_start_reports_the_calls_no_earlier_start_reached() {
    let src = format!("{BASE}{}var a: R0\nvar b: R1\n", records(2, "p"));
    assert_eq!(procs(&src), [power_on(0, "a"), power_on(1, "b")]);
}

/// The first start is the first in source order, though a later one
/// reaches the call more directly.
#[test]
fn the_first_start_in_source_order_is_named() {
    let src = format!("{BASE}{}var b: R1\nvar a: R0\n", records(2, "p"));
    assert_eq!(procs(&src), [power_on(1, "b"), power_on(0, "b")]);
}

/// A raster band and a `var` are starts alike: the first in source order
/// reports the call, with its own wording.
#[test]
fn a_band_and_a_var_reaching_one_proc_default_report_it_once() {
    let band = "raster road scroll.x {\n  lines 0..16: R0().a + 1\n}\n";
    let in_band =
        "p() in the default of R0.a would run in a band of raster road, outside every trail";
    let records = records(1, "p");
    let src = format!("{BASE}{records}{band}var a: R0\n");
    assert_eq!(procs(&src), [in_band]);
    let src = format!("{BASE}{records}var a: R0\n{band}");
    assert_eq!(procs(&src), [power_on(0, "a")]);
}

/// D-TASK-NEVER-WAITS names the first start that runs the task's call,
/// through the chain.
#[test]
fn the_task_conversion_names_the_first_start_through_the_chain() {
    let src = format!("{BASE}{}var b: R1\nvar a: R0\n", records(2, "t"));
    let never: Vec<String> = diags(&src)
        .into_iter()
        .filter(|d| d.code == Code::TaskNeverWaits)
        .map(|d| d.message)
        .collect();
    assert_eq!(
        never,
        [
            "task t never reaches a wait on any path; not fixable: t() is called in the default of R0.a, which var b's start runs"
        ]
    );
}

/// Each D-VAR-NOT-STARTED's message and labels.
fn early_reads(src: &str) -> Vec<(String, Vec<String>)> {
    diags(src)
        .into_iter()
        .filter(|d| d.code == Code::VarNotStarted)
        .map(|d| {
            (
                d.message,
                d.secondary.into_iter().map(|l| l.message).collect(),
            )
        })
        .collect()
}

fn reads_later(var: &str, record: usize) -> (String, Vec<String>) {
    (
        format!(
            "the start of var {var} reads var later, which has not started: vars start in declaration order, and later is declared after {var}"
        ),
        vec![format!("the default of R{record}.a reads later")],
    )
}

#[test]
fn a_late_read_in_a_chain_of_record_defaults_is_reported_once_per_var() {
    let want: Vec<_> = (0..4).map(|i| reads_later(&format!("g{i}"), i)).collect();
    assert_eq!(early_reads(&late_chain(4)), want);
}

#[test]
fn a_chain_of_record_defaults_reading_an_earlier_var_is_clean() {
    assert_eq!(early_reads(&early_chain(4)), []);
    assert!(
        diags(&early_chain(4))
            .iter()
            .all(|d| d.code != Code::VarNotStarted)
    );
}

/// A body reaching a read the start already reported is still entered
/// when it also reaches one it has not.
#[test]
fn a_body_reaching_a_reported_read_and_a_new_one_is_still_walked() {
    let src = format!(
        "{BASE}record P {{\n  b: u8 = x,\n  c: u8 = y\n}}\nrecord Q {{\n  a: u8 = x,\n  p: P = P()\n}}\nvar g: Q\nvar x: u8 = 1\nvar y: u8 = 2\n"
    );
    let got: Vec<Vec<String>> = early_reads(&src).into_iter().map(|(_, l)| l).collect();
    assert_eq!(
        got,
        [
            ["the default of Q.a reads x"],
            ["the default of P.c reads y"]
        ]
    );
}

/// A body reaching more `var`s declared after the start than the walk
/// keeps track of per body, all of them reported by an earlier body but
/// the earliest declared, is still entered for it.
#[test]
fn a_body_reaching_many_late_vars_is_walked_for_the_one_not_yet_reported() {
    let names: Vec<String> = (0..9).map(|k| format!("y{k}")).collect();
    let sum = |from: usize| names[from..].join(" + ");
    let mut src = format!(
        "{BASE}fn f1() -> u8 {{\n  return {}\n}}\nfn f2() -> u8 {{\n  return {}\n}}\nrecord Q {{\n  a: u8 = f1(),\n  b: u8 = f2()\n}}\nvar g: Q\n",
        sum(1),
        sum(0)
    );
    for n in &names {
        src.push_str(&format!("var {n}: u8 = 1\n"));
    }
    let got: Vec<Vec<String>> = early_reads(&src).into_iter().map(|(_, l)| l).collect();
    let mut want: Vec<Vec<String>> = names[1..]
        .iter()
        .map(|n| vec![format!("fn f1 reads {n}")])
        .collect();
    want.push(vec!["fn f2 reads y0".to_string()]);
    assert_eq!(got, want);
}

// ---- linearity ---------------------------------------------------------------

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

/// Eight times the depth checks in at most sixteen times as long (linear
/// with room); quadratic would be sixty-four.
fn grows_at_most_16x(callee: &str, small: usize) {
    grows_at_most_16x_of(callee, small, |n| chain(n, callee));
}

/// As [`grows_at_most_16x`], for the chain `make` writes, named `what`.
fn grows_at_most_16x_of(what: &str, small: usize, make: impl Fn(usize) -> String) {
    let (a, b) = (time(&make(small)), time(&make(small * 8)));
    let a = a.max(std::time::Duration::from_millis(2));
    eprintln!("{what}: depth {small} {a:?}, depth {} {b:?}", small * 8);
    assert!(
        b.as_secs_f64() <= a.as_secs_f64() * 16.0,
        "{a:?} then {b:?}"
    );
}

#[test]
#[ignore = "pre-release: a timing bound"]
fn prerelease_timing_a_chain_of_task_defaults_is_linear() {
    grows_at_most_16x("t", 200);
}

#[test]
#[ignore = "pre-release: a timing bound"]
fn prerelease_timing_a_chain_of_fn_defaults_is_linear() {
    grows_at_most_16x("f", 200);
}

#[test]
#[ignore = "pre-release: a timing bound"]
fn prerelease_timing_a_chain_of_proc_defaults_is_linear() {
    grows_at_most_16x("p", 100);
}

#[test]
#[ignore = "pre-release: a timing bound"]
fn prerelease_timing_a_chain_of_late_var_reads_is_linear() {
    grows_at_most_16x_of("later", 400, deep_late_chain);
}

#[test]
#[ignore = "pre-release: a timing bound"]
fn prerelease_timing_a_chain_of_early_var_reads_is_linear() {
    grows_at_most_16x_of("cnt", 400, early_chain);
}
