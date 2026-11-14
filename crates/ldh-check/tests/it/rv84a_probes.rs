//! Review rv84a: probes of 71e28184 (seven checks moved out of the walk),
//! 30a4ed64 (question 432's wrong forms) and 0abcc79e (D-WAIT-ZERO's
//! wrapping fold). The old behavior was read from a worktree at
//! 71e28184^ with `ldh check`.

use std::time::Instant;

fn parses(src: &str) -> [ldh_syntax::Parse; 1] {
    let parse = ldh_syntax::check("t.ldh", src);
    assert!(parse.errors().is_empty(), "{src}\n{:?}", parse.errors());
    [parse]
}

/// Each diagnostic as `CODE [spanned text] message`, in the checker's
/// order.
fn shown(src: &str) -> Vec<String> {
    ldh_check::check(&parses(src))
        .diagnostics
        .iter()
        .map(|d| {
            format!(
                "{} [{}] {}",
                d.code.name(),
                &src[d.primary.start..d.primary.end],
                d.message
            )
        })
        .collect()
}

fn codes(src: &str, code: &str) -> Vec<String> {
    shown(src)
        .into_iter()
        .filter(|s| s.starts_with(&format!("{code} ")))
        .collect()
}

// ---- F1: D-WAIT-ZERO's fold passes an `as!` through unwrapped ----------

/// `(S as! u8) / 2` with `S: i16 = -1` is 255 / 2 = 127 on the target (an
/// `as!` takes the low bits, 03 ▸ Conversions), but constant_count.rs ▸
/// value_of passes a Convert through with the source's value, -1, and
/// -1 / 2 is 0: a false D-WAIT-ZERO refuses a legal program.
#[test]
#[ignore = "rv84a F1: D-WAIT-ZERO folds (S as! u8) / 2 with S = -1 as 0; the target computes 127"]
fn rv84a_a_wrapping_cast_in_a_wait_count_is_folded_as_the_target_computes_it() {
    let src = "let S: i16 = -1\ntask a() {\n  wait (S as! u8) / 2\n}\n";
    assert_eq!(codes(src, "D-WAIT-ZERO"), Vec::<String>::new(), "{src}");
    let src = "let S: i16 = -1\ntask a() {\n  wait (S as! u8) / 255\n}\n";
    assert_eq!(codes(src, "D-WAIT-ZERO"), Vec::<String>::new(), "{src}");
}

/// The other side of F1: `N as! u8` with `N: u16 = 256` is 0 on the
/// target, and `(N as! u8) / 2` with `N = 257` is 1 / 2 = 0; both are
/// missed (the fold keeps 256 and 257).
#[test]
#[ignore = "rv84a F1: wait N as! u8 with N: u16 = 256 waits 0 on the target and is not refused"]
fn rv84a_a_wrapping_cast_to_zero_in_a_wait_count_is_d_wait_zero() {
    for src in [
        "let N: u16 = 256\ntask a() {\n  wait N as! u8\n}\n",
        "let N: u16 = 257\ntask a() {\n  wait (N as! u8) / 2\n}\n",
    ] {
        assert_eq!(
            codes(src, "D-WAIT-ZERO").len(),
            1,
            "{src}\n{:?}",
            shown(src)
        );
    }
}

// ---- F2: the same fold refuses a shift count an `as!` brings in range --

/// `o << (N as! u8)` with `N: u16 = 257` shifts by 1 on the target, but
/// the shift-count rule reads constant_value, which passes the cast
/// through with 257: a false D-LITERAL-RANGE (it predates these commits;
/// the root is F1's).
#[test]
#[ignore = "rv84a F2: o << (N as! u8) with N = 257 is a false D-LITERAL-RANGE; the count is 1"]
fn rv84a_a_wrapping_cast_shift_count_is_its_low_bits() {
    let src = "let N: u16 = 257\nvar o: u8 = 1\nproc p() {\n  let x: u8 = o << (N as! u8)\n}\n";
    assert_eq!(shown(src), Vec::<String>::new(), "{src}");
}

// ---- F3: a parenthesized match arm's call lost D-NO-RESULT -------------

/// The walk typed a match arm's body as a statement only when it was the
/// call itself (statement_expr); `.a => (p())` went through
/// `Checker::expr` and drew D-NO-RESULT at `p()`. The moved check keys
/// the arm by its origin, which the Core paren shares with the call, so
/// the parenthesized arm now draws nothing.
#[test]
#[ignore = "rv84a F3: `.a => (p())` drew the walk's D-NO-RESULT at p(); the moved check gives none"]
fn rv84a_a_parenthesized_arm_call_is_still_no_value() {
    let src = "proc p() {\n}\nenum E { a, b }\nproc q(k: E) {\n  match k {\n    .a => (p())\n    .b => p()\n  }\n}\n";
    assert_eq!(
        codes(src, "D-NO-RESULT"),
        ["D-NO-RESULT [p()] p() has no result, so it is no value"],
        "{src}"
    );
}

// ---- F4: owners.rs ▸ merge is quadratic in the moved diagnostics -------

fn kill_selves(n: usize) -> String {
    (0..n)
        .map(|i| format!("proc p{i}() {{\n  kill self\n}}\n"))
        .collect()
}

fn check_time(src: &str) -> f64 {
    let files = parses(src);
    let t = Instant::now();
    let checked = ldh_check::check(&files);
    let secs = t.elapsed().as_secs_f64();
    assert!(!checked.diagnostics.is_empty());
    secs
}

/// Each `kill self` in a proc is a D-UNKNOWN-NAME through report_moved,
/// so it is in both the elaborator's list and `kept`, and merge filters
/// one by `kept.contains` per diagnostic: 16,000 such procs took 3.4 s
/// and 32,000 took 11.1 s with `ldh check` (debug build, load 5 to 8);
/// at 71e28184^ they were D-CHECKER-GAP, 1.8 s and 3.5 s. This probe saw
/// 1.43 s and 8.88 s (6.2x) at load 7; `sample` puts the time in merge's
/// filter closures calling `<[Diagnostic]>::contains`. A time-bound
/// probe: move it to the pre-release suite (prerelease_…) once fixed.
#[test]
#[ignore = "rv84a F4: owners.rs ▸ merge's kept.contains filters are quadratic in moved diagnostics"]
fn rv84a_many_moved_refusals_check_in_linear_time() {
    let small = check_time(&kill_selves(8000));
    let big = check_time(&kill_selves(32000));
    eprintln!("rv84a F4: {small:.2} s, {big:.2} s, {:.1}x", big / small);
    assert!(big < small * 6.0, "4x the input took {:.1}x", big / small);
}

// ---- F5: an array length past a u32 outside a declaration's type --------

/// 08 Revision 172 / question 432: an array length past a u32 is
/// D-LITERAL-RANGE. decl_types.rs reaches a global's, field's and
/// parameter's written type only: a local's annotation draws
/// D-ANNOTATION-NEEDED ("write the type", though it is written), a cast's
/// target D-CHECKER-GAP, and a length past a u64 D-CHECKER-GAP anywhere.
#[test]
#[ignore = "rv84a F5: an overlong array length in a local, a cast or past a u64 is no D-LITERAL-RANGE"]
fn rv84a_an_overlong_length_is_a_literal_range_wherever_it_is_written() {
    for src in [
        "proc q() {\n  let a: u8[5000000000] = [for i in 0..2: 0]\n}\n",
        "var g: u8[2] = [1, 2]\nproc q() {\n  let b = g as u8[5000000000]\n}\n",
        "var big: u8[99999999999999999999]\n",
    ] {
        let got = shown(src);
        assert!(
            got.len() == 1 && got[0].starts_with("D-LITERAL-RANGE "),
            "{src}\n{got:?}"
        );
    }
}

// ---- F6: an ambiguous element or row type is a checker gap --------------

/// D-AMBIGUOUS-NAME "at a written type" (part 12 Revision 83) misses a
/// name two modules bring in as an array's element type or a table's row
/// type: D-CHECKER-GAP instead (as at 71e28184^; the walk missed it too).
#[test]
#[ignore = "rv84a F6: an ambiguous array element or table row type is D-CHECKER-GAP, not D-AMBIGUOUS-NAME"]
fn rv84a_an_ambiguous_element_or_row_type_is_ambiguous() {
    const CELLS: &str = "use std.grid { Cell, Gridded }\nuse std.topdown { Cell, Gridded }\n";
    for body in [
        "var cs: Cell[4]\n",
        "proc p(xs: Cell[2]) {\n}\n",
        "table tb: Cell (a, b) {\n  X: 1 2\n}\n",
    ] {
        let src = format!("{CELLS}{body}");
        let got = shown(&src);
        assert!(
            !got.is_empty() && got.iter().all(|s| s.starts_with("D-AMBIGUOUS-NAME ")),
            "{src}\n{got:?}"
        );
    }
}

// ---- sound: what was checked and holds -----------------------------------

/// `self` in an actor's field default, handler, `every` and script is the
/// actor: no D-UNKNOWN-NAME.
#[test]
fn rv84a_self_in_each_actor_body_is_no_unknown_name() {
    let src = "proc zap(a: Ball) {\n  kill a\n}\nfn zf(a: Ball) -> u8 {\n  return 1\n}\nactor Ball 8x8 {\n  x: u8 = zf(self)\n  on go {\n    zap(self)\n  }\n  every 4 {\n    zap(self)\n  }\n  loop {\n    zap(self)\n    yield\n  }\n}\nevent go\n";
    assert_eq!(shown(src), Vec::<String>::new());
}

/// `let (a, b) = v` of a v2 with no written type, through a paren, a
/// call, an `if` and `pos`, is typed and runs.
#[test]
fn rv84a_vector_destructuring_with_no_type_is_typed_everywhere() {
    let src = "var v: v2 = (1, 2)\nfn mk() -> v2 {\n  return (3, 4)\n}\nactor A 8x8 {\n  loop {\n    let (px, py) = pos\n    yield\n  }\n}\nproc p() {\n  let (a, b) = v\n  let (_, _) = mk()\n  let (d, e) = (v)\n  let k: px = d\n  let (f, g) = (1, 2)\n  let h: v2 = (a, b)\n  let (i, j) = if true { v } else { mk() }\n}\n";
    let files = parses(src);
    let checked = ldh_check::check(&files);
    assert!(checked.diagnostics.is_empty(), "{:#?}", checked.diagnostics);
    assert!(checked.runnable().is_some());
}

/// The moved D-NO-RESULT reaches every value position the walk did,
/// once each, beside an unrelated error and beside D-FN-IMPURE at the
/// same start.
#[test]
fn rv84a_no_result_in_each_value_position_is_reported_once() {
    let src = "proc p() {\n}\nfn f(a: u8) -> u8 {\n  return a\n}\nevent Ev(n: u8)\nenum E { a, b }\ntask q(k: E) {\n  let bad: u8 = true\n  match k {\n    .a => f(p())\n    .b => p()\n  }\n  emit Ev(p())\n  wait p()\n  var z: u8 = 0\n  z = p()\n  z += p()\n  let s = [p(), 1]\n}\nfn g() -> u8 {\n  return p()\n}\n";
    let got = codes(src, "D-NO-RESULT");
    assert_eq!(got.len(), 7, "{:#?}", shown(src));
    assert!(codes(src, "D-FN-IMPURE").len() == 1, "{:#?}", shown(src));
}

/// A typed count that wraps through `+`, `*` and a widening `as` folds as
/// the target computes it.
#[test]
fn rv84a_wrapping_counts_through_widening_casts_are_zero() {
    for src in [
        "let W: u16 = 65535\ntask e() {\n  wait (W + 1) as u8\n}\n",
        "let T: u8 = 255\ntask f() {\n  wait (T + 1) as u16\n}\n",
        "let T: u8 = 255\ntask g() {\n  wait T * 0\n}\n",
    ] {
        assert_eq!(
            codes(src, "D-WAIT-ZERO").len(),
            1,
            "{src}\n{:?}",
            shown(src)
        );
    }
}
