//! Probes from the independent review rv29 (leaf `Sz1FbC`) of c96c0d1 (the
//! rv28 fixes in ldh-check: a `finally` walked from every way out, named
//! constants, the trail's own `kill` in the effects CFG, the annotation
//! example rewritten in place, signed shift counts). Each asserts what the
//! rulings and the design state; the ones under a finding's heading are red
//! and ignored with their finding. The rest pin what was checked and found
//! sound.

use std::time::{Duration, Instant};

use ldh_diag::Diagnostic;

fn checked(src: &str) -> Vec<Diagnostic> {
    let p = ldh_syntax::check("t.ldh", src);
    assert!(p.errors().is_empty(), "{src}\n{:?}", p.errors());
    ldh_check::check(&[p])
        .diagnostics
        .into_iter()
        // D-CHECKER-GAP stays filtered for a_statement_after_kill_self_in_a_proc_is_unreachable:
        // `self` in a top-level proc names nothing (02 ▸ built-in names), which today's walk
        // passes and the elaborator refuses (question 432). These tests ask about the other codes.
        .filter(|d| d.code != ldh_diag::Code::CheckerGap)
        .collect::<Vec<_>>()
}

/// Each diagnostic as `CODE :line:col message | remedy`.
fn all(src: &str) -> Vec<String> {
    checked(src)
        .iter()
        .map(|d| {
            format!(
                "{} :{}:{} {} | {}",
                d.code.name(),
                d.primary.line,
                d.primary.col,
                d.message,
                d.remedy.as_deref().unwrap_or("")
            )
        })
        .collect()
}

/// Each diagnostic as `CODE :line`.
fn codes(src: &str) -> Vec<String> {
    checked(src)
        .iter()
        .map(|d| format!("{} :{}", d.code.name(), d.primary.line))
        .collect()
}

#[track_caller]
fn clean(src: &str) {
    assert_eq!(all(src), Vec::<String>::new(), "{src}");
}

/// The remedy of the one diagnostic `src` draws.
#[track_caller]
fn one_remedy(src: &str) -> String {
    let got = checked(src);
    assert_eq!(got.len(), 1, "{:#?}", all(src));
    got[0].remedy.clone().unwrap_or_default()
}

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
    let a = a.max(Duration::from_millis(2));
    assert!(
        b.as_secs_f64() <= a.as_secs_f64() * factor,
        "{a:?} then {b:?}"
    );
}

const BALL: &str = "actor Ball 8x8 {\n  vx: i8 = 0\n}\n";

/// A kind some `kill` names, so a wait ends a `Ball?`'s narrowing.
const KILLED_BALL: &str = "actor Ball 8x8 {\n  vx: i8 = 0\n}\nproc k(b: Ball) {\n  kill b\n}\n";

/// A table of two rows (lines 1 to 5).
const FOES: &str = "record Foe { hp: u8 }\ntable foes: Foe (hp) {\n  A: 1\n  B: 2\n}\n";

// ---- F1: a `break` out of a race branch skips what its `finally` did --------

/// 04 §4 ▸ `finally` (Revision 48): a `break` in a race branch aborts the
/// statement, its `finally` runs, then the loop is left. So `c = none` in
/// the `finally` holds after the loop. The flow walk records the `break`'s
/// state before the `finally` (optional_stmts.rs ▸ leaves pushes it onto
/// `breaks`; optional_finally.rs ▸ finally_block never reaches it), so the
/// access after the loop reads `c` as still narrowed.
#[test]
fn a_break_through_a_finally_that_clears_the_value_is_judged_after_the_loop() {
    assert_eq!(
        codes(&format!(
            "{BALL}task t(b: Ball) {{\n  var c: Ball? = b\n  loop {{\n    if c == none {{ return }}\n    race {{\n      break\n    }} with {{\n      wait 2\n    }} finally {{\n      c = none\n    }}\n    wait 1\n  }}\n  c.vx = 1\n}}\n"
        )),
        ["D-OPTIONAL-UNCHECKED :17"]
    );
}

/// The same seam the other way: the `finally` sets `c`, the `break` leaves
/// through it, so `c` existed after the loop until rulings ▸ Seventy-sixth
/// round 1, since when an assignment narrows nothing.
#[test]
fn a_break_through_a_finally_that_sets_the_value_no_longer_narrows_after_the_loop() {
    assert_eq!(
        codes(&format!(
            "{BALL}task t(b: Ball) {{\n  var c: Ball? = none\n  loop {{\n    race {{\n      break\n    }} with {{\n      wait 2\n    }} finally {{\n      c = b\n    }}\n    wait 1\n  }}\n  c.vx = 1\n}}\n"
        )),
        ["D-OPTIONAL-UNCHECKED :16"]
    );
}

// ---- F2: the constant fold ignores the declared type's wrapping -------------

/// 04 §6: `u8 + literal` is a `u8` and integer overflow wraps (ruling 3), so
/// `S` is (250 + 10) mod 256 = 4, a legal count, and `Y` is 0. const_values.rs
/// ▸ fold folds every `let` exactly, as literals alone are (ty.rs ▸ arith on
/// `IntLit`), whatever type the `let` declares: `w << S` is a false
/// D-LITERAL-RANGE, and `w / Y` and `wait Y` divide and wait by a constant 0
/// unrefused (Fiftieth round 8; 04 §4).
///
/// Since question 401 (provisional, the hard line) the overflow is itself
/// D-LITERAL-RANGE at `S`'s initializer; the count it folds to is still
/// not a second, false D-LITERAL-RANGE at the shift.
#[test]
fn a_wrapping_typed_constant_is_out_of_range_at_its_let_only() {
    assert_eq!(
        codes("let Z: u8 = 250\nlet S: u8 = Z + 10\nproc p(w: u8) {\n  let a: u8 = w << S\n}\n"),
        ["D-LITERAL-RANGE :2"]
    );
}

#[test]
fn a_typed_constant_that_wraps_to_zero_is_refused_at_its_let_only() {
    assert_eq!(
        codes(
            "let Z: u8 = 250\nlet Y: u8 = Z + 6\nproc p(w: u8) {\n  let a: u8 = w / Y\n}\nscene M {\n  wait Y\n  yield\n}\n"
        ),
        // Since leaf `cl5jx3` the overflow is refused at the `let` (question
        // 401), and an overflowed value is no constant its uses judge by.
        ["D-LITERAL-RANGE :2"]
    );
}

// ---- F3: the signed-count remedy does not parenthesize its count ------------

/// 08's style guide: a remedy must check once written. constant_ops.rs ▸
/// signed_shift_count writes `({text} as u8)`, and `as` binds tighter than
/// `+`, so `w << (n + 1 as u8)` is `w << (n + (1 as u8))`, an `i16` count,
/// D-TYPE-MISMATCH again.
#[test]
fn the_signed_count_remedy_for_a_binary_count_checks_once_written() {
    let src = "proc p(w: u8, n: i8) {\n  let a: u8 = w << n + 1\n}\n";
    let remedy = one_remedy(src);
    let written = remedy.split(" (interpreter-checked)").next().unwrap_or("");
    clean(&src.replace("w << n + 1", written));
    // The splice copies the source between the operator and the count, a
    // line break and a comment included, into a one-line remedy, where the
    // comment would swallow the count.
    let remedy = one_remedy("proc p(w: u8, n: i8) {\n  let a: u8 = w << // why\n    n\n}\n");
    assert!(!remedy.contains("//"), "{remedy}");
}

// ---- F4: the row-literal remedy's number form past the row integer ----------

/// literal_compared.rs ▸ row_literal_remedy offers `r as u8 == 300` and
/// `r as u8 < 300`; each is D-LITERAL-RANGE (300 does not fit a `u8`).
#[test]
fn the_row_literal_number_remedy_checks_for_a_literal_past_u8() {
    for test in ["r == 300", "r < 300"] {
        let src = format!("{FOES}proc q(r: foes.Row) {{\n  if {test} {{ }}\n}}\n");
        let remedy = one_remedy(&src);
        let number = remedy
            .rsplit_once("the number")
            .map(|(_, n)| {
                n.trim_start_matches([',', ':', ' '])
                    .trim_end_matches(['.'])
            })
            .unwrap_or("")
            .to_owned();
        clean(&src.replace(test, &number));
    }
}

// ---- F5: a constant cycle through a whole row read -------------------------

/// A row name stands for its record (rulings ▸ Forty-ninth round 20), so
/// `let A: Foe = foes.X` reads every cell of row X, and cell `X.hp` reads
/// `A`: a cycle, as `foes.X.hp` is (review rv28 F6). const_cycles.rs ▸
/// cell_named follows only the three-segment form.
#[test]
fn a_cycle_through_a_whole_row_read_is_refused() {
    let got = codes(
        "record Foe { hp: u8 }\nlet A: Foe = foes.X\ntable foes: Foe (hp) {\n  X: A.hp\n}\nscene Main {\n  yield\n}\n",
    );
    assert_eq!(got, ["D-RECURSION :2"]);
}

// ---- F6: a let of a fixed-point zero is no constant zero -------------------

/// Fiftieth round 8: a division by a constant zero is a compile error, and
/// is_zero takes the literal `0.0`; const_values.rs folds integers only, so
/// `let ZF = 0.0` then `f / ZF` passes (a `let ZX: fx = 0` is refused).
#[test]
fn a_let_of_a_fixed_point_zero_is_a_constant_zero() {
    assert_eq!(
        codes("let ZF = 0.0\nproc p(f: fx) {\n  let b: fx = f / ZF\n}\n"),
        ["D-DIVIDE-BY-ZERO :3"]
    );
}

// ---- F7: D-FINALLY-EFFECT and a waiting finally are not built --------------

/// 04 §3 ▸ Lifecycle: a `finally` body is a proc body and may not `goto`,
/// `emit`, `spawn` or `kill` (D-FINALLY-EFFECT); 04 §4: it must not wait
/// (checked: it is a proc body). Nothing in crates/ldh-check/src reports
/// D-FINALLY-EFFECT (only ldh-diag's catalog names it), and a `wait` in a
/// `finally` draws nothing; question 365's text says the direct forms are
/// refused.
#[test]
fn a_kill_written_in_a_finally_is_refused() {
    let got = codes(
        "actor Hunter 8x8 {\n  hp: u8 = 1\n  race {\n    wait 1\n  } with {\n    wait 2\n  } finally {\n    kill self\n  }\n  yield\n}\n",
    );
    assert!(got.contains(&"D-FINALLY-EFFECT :8".to_owned()), "{got:#?}");
}

#[test]
fn a_wait_in_a_finally_is_refused() {
    let got = codes(
        "scene S {\n  race {\n    wait 1\n  } with {\n    wait 2\n  } finally {\n    wait 3\n  }\n  loop { yield }\n}\nstart S\n",
    );
    assert!(!got.is_empty(), "a finally may not wait (04 §4)");
}

// ---- F8: a call or an emit that stops the trail is no way out to the finally --

/// 04 §3 (Revision 72, Fiftieth round 1): a proc whose body stops its
/// caller's trail by a bare `kill` or a `goto`, and an `emit` whose handler
/// kills the emitting slot, stop the trail at that statement, its `finally`
/// bodies running there. At `die()` and at `emit ping`, `c` is still none.
/// optional_finally.rs ▸ way_out is called from waits and `leaves` only, so
/// the `finally` is walked from states that all hold `c` (a `Ball` nothing
/// kills keeps its narrowing across the waits).
#[test]
fn a_call_or_emit_that_stops_the_trail_reaches_the_finally() {
    let src = |stop: &str| {
        format!(
            "{BALL}actor Hunter 8x8 {{\n  on ping {{\n    kill\n  }}\n  yield\n}}\nvar hp: u8 = 0\nproc die() {{\n  kill\n}}\ntask t(b: Ball) {{\n  var c: Ball? = none\n  race {{\n    if hp == 0 {{\n      {stop}\n    }}\n    c = b\n    wait 1\n  }} with {{\n    c = b\n    wait 2\n  }} finally {{\n    c.vx = 1\n  }}\n}}\n"
        )
    };
    assert_eq!(codes(&src("die()")), ["D-OPTIONAL-UNCHECKED :26"]);
    assert_eq!(codes(&src("emit ping")), ["D-OPTIONAL-UNCHECKED :26"]);
}

// ---- F9: a literal-only local lent to an `inout` bool --------------------------

/// 03 ▸ `let` and `var`: "There is no promotion across kinds: `var speed =
/// 0` then `speed = 1.5` keeps `speed: u8`", so the write is a mismatch, as
/// `c = true` on a `var c: u8` is. Both check clean on a literal-only local,
/// and so does `&c` against `inout x: bool` (question 210 promotes as an
/// assignment does), after which `c` reads as a `bool` and a `u8` alike.
/// Predates c96c0d1.
#[test]
fn a_write_of_another_kind_to_a_literal_only_local_is_a_mismatch() {
    assert_eq!(
        codes("proc s() {\n  var c = 0\n  c = true\n  let k: u8 = c\n}\n"),
        ["D-TYPE-MISMATCH :3"]
    );
    let got = codes(
        "proc tw(inout x: bool) {\n  x = true\n}\nproc s() {\n  var c = 0\n  tw(&c)\n  let k: u8 = c\n}\n",
    );
    assert!(got.contains(&"D-TYPE-MISMATCH :6".to_owned()), "{got:#?}");
}

/// The fixed-point half of F9: a fixed-point value in an integer place is
/// silent everywhere, `var x: u8 = 0; x = 1.5` too, which question 213
/// (ruled, not built) refuses; leaf `6BdOqA` builds it, and this with it.
#[test]
#[ignore = "rv29 F9: a fixed-point literal in an integer place is question 213's (leaf 6BdOqA)"]
fn a_fixed_point_write_to_a_literal_only_integer_local_is_a_mismatch() {
    assert_eq!(
        codes("proc s() {\n  var speed = 0\n  speed = 1.5\n}\n"),
        ["D-TYPE-MISMATCH :3"]
    );
}

// ---- S1 (question 368's family): a shift count that is no integer -----------

/// 04 §6 ▸ Shifts: "the count is any unsigned integer". A signed count is
/// D-TYPE-MISMATCH since c96c0d1; a `bool`, an `fx` or a fixed-point literal
/// count checks clean (the pair has no row, which is silent: question 368,
/// ruled (a) after a survey, not built).
#[test]
#[ignore = "rv29 S1: a bool or fx shift count is silent (question 368, not built)"]
fn a_shift_count_that_is_no_integer_is_refused() {
    let got = codes(
        "proc p(w: u8, f: fx, q: bool) {\n  let a: u8 = w << f\n  let b: u8 = w >> q\n  let c: u8 = w << 1.5\n}\n",
    );
    assert_eq!(
        got,
        [
            "D-TYPE-MISMATCH :2",
            "D-TYPE-MISMATCH :3",
            "D-TYPE-MISMATCH :4"
        ]
    );
}

// ---- sound: what a finally sees narrowed --------------------------------------

/// A value nothing kills stays narrowed in a `finally` and after it, across
/// nested races and their waits; so does a `Dir?`; a `par` the same; a
/// `guard let` narrows the optional too; a `finally` that tests first.
#[test]
fn what_nothing_kills_stays_narrowed_in_and_after_nested_finallys() {
    clean(&format!(
        "{BALL}task t(b: Ball?, d: Dir?) {{\n  guard let b else {{ return }}\n  guard let d else {{ return }}\n  race {{\n    wait 1\n    race {{\n      wait 3\n    }} with {{\n      wait 4\n    }} finally {{\n      b.vx = 2\n      var e: Dir = d\n    }}\n  }} with {{\n    wait 2\n  }} finally {{\n    b.vx = 1\n    var f: Dir = d\n  }}\n  b.vx = 3\n  var g: Dir = d\n  wait 1\n}}\ntask u(b: Ball?) {{\n  guard let b else {{ return }}\n  par {{\n    wait 1\n  }} with {{\n    wait 2\n  }} finally {{\n    b.vx = 1\n  }}\n  b.vx = 2\n}}\ntask w(b: Ball?) {{\n  race {{\n    guard let b else {{ return }}\n    wait 1\n    b.vx = 1\n  }} with {{\n    wait 2\n  }} finally {{\n    if let b {{\n      b.vx = 1\n    }}\n  }}\n}}\n"
    ));
}

/// A killable value narrowed after each branch's last wait was narrowed
/// after the statement when the `finally` left it alone, while a test in a
/// branch narrowed; since rulings ▸ Seventy-sixth round 1 a branch's
/// `guard let` ends with its block, so the read after is unchecked. It is
/// judged in the `finally` itself, which a wait may reach.
#[test]
fn a_narrowing_made_after_the_last_wait_of_each_branch_ends_with_the_branch() {
    assert_eq!(
        codes(&format!(
            "{KILLED_BALL}task u(b: Ball?) {{\n  race {{\n    wait 1\n    guard let b else {{ return }}\n  }} with {{\n    wait 2\n    guard let b else {{ return }}\n  }} finally {{\n  }}\n  b.vx = 1\n}}\n"
        )),
        ["D-OPTIONAL-UNCHECKED :16"]
    );
    assert_eq!(
        codes(&format!(
            "{KILLED_BALL}task u(b: Ball?) {{\n  guard let b else {{ return }}\n  race {{\n    wait 1\n  }} with {{\n    wait 2\n  }} finally {{\n    b.vx = 1\n  }}\n}}\n"
        )),
        ["D-OPTIONAL-UNCHECKED :14"]
    );
}

/// What a `finally` ends in a nested block of its own stays ended after the
/// statement; what it ends by `&` too.
#[test]
fn what_a_finally_ends_in_a_nested_block_or_by_a_loan_stays_ended() {
    assert_eq!(
        codes(&format!(
            "{KILLED_BALL}var flag: bool = false\ntask u(b: Ball?) {{\n  var c: Ball? = none\n  race {{\n    wait 1\n    c = b\n    if c == none {{ return }}\n  }} with {{\n    wait 2\n    c = b\n    if c == none {{ return }}\n  }} finally {{\n    if flag {{\n      if flag {{ c = none }}\n    }}\n  }}\n  c.vx = 1\n}}\n"
        )),
        ["D-OPTIONAL-UNCHECKED :23"]
    );
    assert_eq!(
        codes(&format!(
            "{KILLED_BALL}proc clear(inout x: Ball?) {{\n  x = none\n}}\ntask u(b: Ball?) {{\n  var c: Ball? = none\n  race {{\n    wait 1\n    c = b\n    if c == none {{ return }}\n  }} with {{\n    wait 2\n    c = b\n    if c == none {{ return }}\n  }} finally {{\n    clear(&c)\n  }}\n  c.vx = 1\n}}\n"
        )),
        ["D-OPTIONAL-UNCHECKED :23"]
    );
}

// ---- sound: named constants --------------------------------------------------

/// Hex, negated zero, a typed `fx` zero, parenthesized arithmetic of lets,
/// and a let folded through others: each a constant to the zero and count
/// rules; a parameter, a field and a binder named like the let are not.
#[test]
fn each_spelling_of_a_named_constant_is_followed() {
    assert_eq!(
        codes(
            "let Z0 = 0x0\nlet ZX: fx = 0\nlet ZN = -0\nlet ZP = (3 - 3) * 7\nlet SH: u8 = 0x8\nlet A = 2\nlet B = A * A * 2\nproc p(w: u8, f: fx) {\n  let a: u8 = w / Z0\n  let c: fx = f / ZX\n  let d: u8 = w % ZN\n  let g: u8 = w / ZP\n  let h: u8 = w << SH\n  let i: u8 = w >> B\n}\n"
        ),
        [
            "D-DIVIDE-BY-ZERO :9",
            "D-DIVIDE-BY-ZERO :10",
            "D-DIVIDE-BY-ZERO :11",
            "D-DIVIDE-BY-ZERO :12",
            "D-LITERAL-RANGE :13",
            "D-LITERAL-RANGE :14"
        ]
    );
    clean(
        "let Z = 0\nactor Hero 8x8 {\n  K: u8 = 1\n  var w: u8 = 4\n  w = w / K\n  yield\n}\nproc p(w: u8, arr: u8[2]) {\n  for Q in arr {\n    let a: u8 = w / Q\n  }\n}\n",
    );
}

/// A long chain of lets folds without stack, and a cycle has no value and
/// one D-RECURSION.
#[test]
fn a_long_chain_of_lets_folds_and_a_cycle_has_no_value() {
    let mut src = String::from("let C0 = 0\n");
    for i in 1..3000 {
        src.push_str(&format!("let C{i} = C{}\n", i - 1));
    }
    src.push_str("proc p(w: u8) {\n  let a: u8 = w / C2999\n}\n");
    assert_eq!(codes(&src), ["D-DIVIDE-BY-ZERO :3002"]);
    let got = codes("let A = B\nlet B = A\nproc p(w: u8) {\n  let a: u8 = w / A\n}\n");
    assert_eq!(got, ["D-RECURSION :1"]);
}

/// `wait 0` beside the count's other rules is one diagnostic: a signed
/// named zero, in a race branch, in a loop, in a handler. Under the
/// elaborator a signed count is its own fault beside the zero (rulings ▸
/// Fiftieth round 7; part 12 ▸ Positions: `wait n` is `Unsigned`), as
/// round51_shifts has it for a shift's count; today's checker gives the
/// zero alone until the cut-over.
#[test]
fn a_named_or_written_zero_wait_is_one_diagnostic_wherever_it_stands() {
    assert_eq!(
        codes(
            "let Z: i8 = 0\nscene M {\n  on press a {\n    wait 0\n  }\n  race {\n    wait Z\n  } with {\n    wait 1\n  }\n  loop {\n    wait Z\n  }\n}\nstart M\n"
        ),
        vec![
            "D-WAIT-ZERO :4",
            "D-WAIT-ZERO :7",
            "D-TYPE-MISMATCH :7",
            "D-WAIT-ZERO :12",
            "D-TYPE-MISMATCH :12",
        ]
    );
}

/// A shift count deep in parentheses, at the leaf of a deep expression,
/// folds without overflowing the stack.
#[test]
fn a_deeply_parenthesized_named_divisor_is_followed() {
    let open = "(".repeat(120);
    let close = ")".repeat(120);
    assert_eq!(
        codes(&format!(
            "let Z = 0\nproc p(w: u8) {{\n  let a: u8 = w / {open}Z{close}\n}}\n"
        )),
        ["D-DIVIDE-BY-ZERO :3"]
    );
}

/// The named-constant rules and the signed-count remedy at the leaf of the
/// deepest nested calls the parser accepts, and past it (recovered trees):
/// no stack overflow (tests/it/depth.rs's shapes).
#[test]
fn the_constant_rules_at_the_leaf_of_the_deepest_nested_calls_check() {
    let make = |n: usize, leaf: &str| {
        format!(
            "let Z = 0\nlet SH = 9\nfn g(x: u8) -> u8 {{ return x }}\nproc f(a: u8, k: i8) {{\n  let x = {}{leaf}{}\n}}\n",
            "g(".repeat(n),
            ")".repeat(n)
        )
    };
    for leaf in ["a / Z", "a << SH", "a << k", "a / ((((Z))))"] {
        let ok = |n: usize| {
            ldh_syntax::check("t.ldh", &make(n, leaf))
                .errors()
                .is_empty()
        };
        let mut n = 200;
        while ok(n + 1) && n < 2000 {
            n += 1;
        }
        for depth in [n, 600, 10000] {
            let parses = [ldh_syntax::check("t.ldh", &make(depth, leaf))];
            let _ = ldh_check::check(&parses);
        }
    }
}

// ---- sound: the trail's own kill ---------------------------------------------

/// A `kill self` in a proc stops the caller's trail (04 §3 Revision 72), so
/// what follows it in the proc never runs.
#[test]
fn a_statement_after_kill_self_in_a_proc_is_unreachable() {
    assert_eq!(
        codes("var x: u8 = 0\nproc die() {\n  kill self\n  x = 1\n  x = 2\n}\n"),
        ["W-UNREACHABLE :4"]
    );
}

// ---- sound: the annotation example --------------------------------------------

/// After three widenings, and after an `&` widening, the example names the
/// type every write needs and checks once written.
#[test]
fn the_annotation_example_after_several_widenings_checks_once_written() {
    for src in [
        "proc p(w: u16, s: i8, t: i16) {\n  var c = 0\n  let n: i32 = c\n  c = s\n  c = w\n  c = t\n}\n",
        "proc twice(inout x: i32) {\n  x = 300\n}\nproc q(w: u16) {\n  var c = 0\n  let n: i32 = c\n  twice(&c)\n}\n",
        "proc twice(inout x: i32) {\n  x = 300\n}\nproc r(w: u16) {\n  var c = 0\n  let n: i32 = c\n  c = w\n  twice(&c)\n}\n",
    ] {
        let remedy = one_remedy(src);
        let example = remedy.strip_prefix("write the type: ").unwrap_or(&remedy);
        clean(&src.replace("var c = 0", example));
    }
}

// ---- pre-release: costs ---------------------------------------------------------

#[test]
#[ignore = "pre-release: a timing bound, which needs a quiet core"]
fn prerelease_a_finally_of_many_writes_after_many_narrowings_is_linear() {
    let mk = |n: usize| {
        let mut s = format!("{BALL}var flag: bool = false\ntask t(b: Ball) {{\n");
        for i in 0..n {
            s.push_str(&format!("  var c{i}: Ball? = b\n"));
        }
        s.push_str("  race {\n    wait 1\n  } with {\n    wait 2\n  } finally {\n");
        for i in 0..n {
            s.push_str(&format!("    flag = c{i} == none\n    flag = true\n"));
        }
        s.push_str("  }\n");
        for i in 0..n {
            s.push_str(&format!("  c{i}.vx = 1\n"));
        }
        s.push_str("}\n");
        s
    };
    grows_at_most(&mk(400), &mk(1600), 8.0);
}

#[test]
#[ignore = "pre-release: a timing bound, which needs a quiet core"]
fn prerelease_many_small_races_with_finallys_are_linear() {
    let mk = |n: usize| {
        let mut s = format!("{KILLED_BALL}var x: u8 = 0\ntask t(b: Ball?) {{\n");
        for _ in 0..n {
            s.push_str(
                "  if b == none { return }\n  race {\n    wait 1\n  } with {\n    wait 2\n  } finally {\n    x = 1\n  }\n",
            );
        }
        s.push_str("}\n");
        s
    };
    grows_at_most(&mk(500), &mk(2000), 8.0);
}

#[test]
#[ignore = "pre-release: a timing bound, which needs a quiet core"]
fn prerelease_lets_each_reading_the_last_few_are_linear() {
    let mk = |n: usize| {
        let mut s = String::from("let C0 = 1\nlet C1 = 1\nlet C2 = 1\n");
        for i in 3..n {
            s.push_str(&format!(
                "let C{i} = C{} + C{} - C{}\n",
                i - 1,
                i - 2,
                i - 3
            ));
        }
        s.push_str("scene M {\n  yield\n}\n");
        s
    };
    grows_at_most(&mk(2000), &mk(8000), 8.0);
}

#[test]
#[ignore = "pre-release: a timing bound, which needs a quiet core"]
fn prerelease_table_cells_read_by_lets_are_linear() {
    let mk = |n: usize| {
        let mut s = String::from("record Foe { hp: u8, atk: u8 }\nlet K: u8 = 1\n");
        for i in 0..n {
            s.push_str(&format!("let L{i}: u8 = foes.R{i}.hp + foes.R{i}.atk\n"));
        }
        s.push_str("table foes: Foe (hp, atk) {\n");
        for i in 0..n {
            s.push_str(&format!("  R{i}: K K\n"));
        }
        s.push_str("}\nscene M {\n  yield\n}\n");
        s
    };
    grows_at_most(&mk(250), &mk(1000), 8.0);
}
