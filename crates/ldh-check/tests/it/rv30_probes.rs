//! Review rv30's probes of commit e8aa7a7: the shifted-literal rule
//! (literal_shift.rs) and D-BREAK-OUTSIDE-LOOP (loop_exits.rs). A probe
//! marked `#[ignore = "rv30 F<n>: …"]` asserts the correct behavior and
//! fails today; the rest pin what was checked and found sound.

fn parse_ok(src: &str) -> ldh_syntax::Parse {
    let parse = ldh_syntax::check("t.ldh", src);
    assert!(parse.errors().is_empty(), "{src}\n{:?}", parse.errors());
    parse
}

/// Each diagnostic as `CODE :line message | remedy`.
fn report(src: &str) -> Vec<String> {
    ldh_check::check(&[parse_ok(src)])
        .diagnostics
        .iter()
        .map(|d| {
            format!(
                "{} :{} {} | {}",
                d.code.name(),
                d.primary.line,
                d.message,
                d.remedy.as_deref().unwrap_or("")
            )
        })
        .collect()
}

/// Each diagnostic's code.
fn codes(src: &str) -> Vec<String> {
    ldh_check::check(&[parse_ok(src)])
        .diagnostics
        .iter()
        .map(|d| d.code.name().to_owned())
        .collect()
}

const GLOBALS: &str = "var g8: u8 = 0\nvar g16: u16 = 0\nvar gi: i16 = 0\nvar gs: i8 = 0\nvar f: fx = 0\nvar p: px = 0\nlet SH: u8 = 3\nlet ONE = 1\n";

/// `body` inside `proc pr(n: u8)` after the globals; first line 10.
fn in_proc(body: &str) -> String {
    format!("{GLOBALS}proc pr(n: u8) {{\n{body}}}\n")
}

#[track_caller]
fn clean(src: &str) {
    assert_eq!(report(src), Vec::<String>::new(), "{src}");
}

/// The remedy's written shift, from the one D-ANNOTATION-NEEDED `body`
/// draws.
#[track_caller]
fn written(body: &str) -> String {
    let got = report(&in_proc(body));
    assert_eq!(got.len(), 1, "{got:#?}");
    assert!(got[0].starts_with("D-ANNOTATION-NEEDED"), "{got:#?}");
    let remedy = got[0].split(" | ").nth(1).expect("a remedy");
    remedy
        .strip_prefix("write the literal's type: ")
        .and_then(|r| r.split(';').next())
        .unwrap_or_else(|| panic!("{remedy}"))
        .to_owned()
}

// ---- F1: `~` on a literal is a literal the rule misses ---------------------------

/// `~0 >> n` is a literal (`~0`, the checker folds `~` on a literal to a
/// literal, 04 ▸ 6) shifted by a count that is no constant, so it is
/// D-ANNOTATION-NEEDED as `-1 << n` is. It checks clean: the checker types
/// `~0` Unknown and const_values.rs ▸ fold has no `~` arm, so
/// literal_shift.rs ▸ shifted_literal finds no literal; the interpreter
/// then stops the accepted program with LITERAL_SHIFT (rv30/mod.rs ▸
/// a_complemented_literal_shifted_by_a_variable_runs_or_is_refused).
#[test]
fn a_complemented_literal_shifted_by_a_variable_is_refused() {
    for body in ["  g8 = ~0 >> n\n", "  g8 = ~1 << n\n", "  g8 = ~ONE << n\n"] {
        assert_eq!(codes(&in_proc(body)), ["D-ANNOTATION-NEEDED"], "{body}");
    }
}

/// rv30 F1, the same gap through an `if` expression of literal arms: the
/// checker types it Unknown, so it is no literal to literal_shift.rs and
/// the shift checks clean; the interpreter evaluates it to a literal and
/// stops with LITERAL_SHIFT. Some error is owed (which one is the fixer's
/// call: this rule's, or an annotation on the `if`).
#[test]
fn an_if_of_literal_arms_shifted_by_a_variable_is_refused() {
    let src = in_proc("  let ok: bool = n > 1\n  g8 = (if ok { 1 } else { 2 }) << n\n");
    assert!(!codes(&src).is_empty(), "{src}");
}

// ---- F2: an event binder no `emit` types ------------------------------------------

/// A binder whose every `emit` passes a literal is Unknown in the checker
/// (event_types.rs: "a literal types nothing"), and the interpreter holds
/// it as that literal (scheduler.rs ▸ payload passes a value whose binder
/// type is Unknown as it is). `v << n` is then a literal shifted by a
/// variable count, accepted, and the run stops with LITERAL_SHIFT
/// (rv30/mod.rs ▸ an_untyped_binder_shifted_by_a_variable_runs_or_is_refused).
/// Either the checker refuses it or the binder has a type; today neither.
///
/// Changed (leaf `n3OK3g`, the walk's typing deleted): an event is
/// declared with a type per value now, so `ping` here names nothing, and
/// its D-UNKNOWN-NAME refuses the program. The walk's D-ANNOTATION-NEEDED
/// at `v`, untyped by that fault, was its second report (one fault, one
/// error), and went with the walk.
#[test]
fn an_untyped_binder_shifted_by_a_variable_is_refused() {
    let src = "var n: u8 = 2\nvar y: u8 = 9\nscene S {\n  on ping(v) {\n    y = v << n\n  }\n  emit ping(3)\n  loop { yield }\n}\n";
    assert!(
        codes(src).iter().any(|c| c == "D-UNKNOWN-NAME"),
        "{:#?}",
        report(src)
    );
}

// ---- F4: remedies that do not check once written ----------------------------------

/// An unparenthesized literal sum on the left, `300 - 100 << n`, is spliced
/// into `(300 - 100 as u8) << n`, which reads `300 - (100 as u8)` since
/// `as` binds tighter than `-`: an `i16` shift and D-NARROWING into `g8`.
/// The remedy must parenthesize the operand: `((300 - 100) as u8) << n`.
#[test]
fn the_remedy_for_a_literal_sum_casts_the_whole_sum() {
    for (body, shift) in [
        ("  g8 = 300 - 100 << n\n", "300 - 100 << n"),
        ("  g8 = 256 / 2 << n\n", "256 / 2 << n"),
    ] {
        let w = written(body);
        clean(&in_proc(&body.replacen(shift, &w, 1)));
    }
}

/// A parenthesized fixed-point literal past `fx`'s range, `(200.0) << n`,
/// gets the remedy `((200.0) as fx) << n`: literal_shift.rs ▸ fixed_type
/// parses the operand's text, `(200.0)`, which is no number, and falls back
/// to `fx`, while `200.0 << n` unparenthesized names `px`. Written, the
/// remedy checks clean and the interpreter stops on `200.0 as fx`
/// (rv30/mod.rs ▸ the_parenthesized_fixed_remedy_runs).
#[test]
fn the_remedy_for_a_parenthesized_fixed_literal_names_px() {
    assert_eq!(written("  p = 200.0 << n\n"), "(200.0 as px) << n");
    assert_eq!(written("  p = (200.0) << n\n"), "((200.0) as px) << n");
}

/// Sound: a parenthesized or negated literal, a hex or binary one, a named
/// untyped constant, and nested and chained shifts, each with its remedy
/// written in place, check clean; the nested shift reports once.
#[test]
fn remedies_check_once_written_for_the_literal_forms() {
    for (body, shift) in [
        ("  g8 = (255) << n\n", "(255) << n"),
        ("  g8 = 0b1 << n\n", "0b1 << n"),
        ("  g8 = 0xFF >> n\n", "0xFF >> n"),
        ("  gi = -(1) << n\n", "-(1) << n"),
        ("  gi = -ONE << n\n", "-ONE << n"),
        ("  g8 = 1 << n << n\n", "1 << n"),
        ("  g8 = (1 << n) << 2\n", "1 << n"),
        ("  g8 = 1 << n + 1\n", "1 << n + 1"),
        ("  g8 = 255 << n // the mask\n", "255 << n"),
        ("  g8 = (1 + 2) << n\n", "(1 + 2) << n"),
    ] {
        let w = written(body);
        clean(&in_proc(&body.replacen(shift, &w, 1)));
    }
}

/// Sound: a count that folds is constant (a typed constant in an
/// expression, an untyped one), so the shift is exact; a count with any
/// variable in it, a loop binder included, is not.
#[test]
fn constant_and_variable_counts() {
    clean(&in_proc(
        "  g8 = 1 << (SH + 1)\n  g8 = 1 << (ONE + 1)\n  g8 = 1 << ONE\n",
    ));
    assert_eq!(
        codes(&in_proc("  g8 = 1 << SH * n\n")),
        ["D-ANNOTATION-NEEDED"]
    );
    assert_eq!(
        codes(&in_proc("  for i in 0..4 {\n    g8 = 1 << i\n  }\n")),
        ["D-ANNOTATION-NEEDED"]
    );
}

/// A shift whose value goes straight into an integer place names the
/// place's type (rulings ▸ Fifty-second round 5, from this probe's
/// SUSPECTED: `(1 as u8) << n` into an `i8` drew D-NARROWING once
/// written), through parentheses and in a typed `let` too; a literal the place does not hold, and a place of no
/// integer type, keep the smallest type the literal fits. Under a `*` the
/// shift's value is no place's, so the smallest type stays; it was a
/// second mistake once written (D-NARROWING) until the hard line (question
/// 384 (1), rulings ▸ Fifty-second round 1) made `u8 * u8` a `u8`, and now
/// checks clean.
#[test]
fn the_remedy_names_the_places_type_when_the_shift_goes_straight_into_it() {
    assert_eq!(written("  gs = 1 << n\n"), "(1 as i8) << n");
    clean(&in_proc("  gs = (1 as i8) << n\n"));
    assert_eq!(written("  gs = (1 << n)\n"), "(1 as i8) << n");
    assert_eq!(written("  let y: u16 = 1 << n\n"), "(1 as u16) << n");
    assert_eq!(written("  gi = ~0 >> n\n"), "(~0 as i16) >> n");
    assert_eq!(written("  g8 = ~0 >> n\n"), "(~0 as u8) >> n");
    clean(&in_proc("  g8 = (~0 as u8) >> n\n"));
    assert_eq!(written("  gs = 200 << n\n"), "(200 as u8) << n");
    assert_eq!(written("  g8 = -1 << n\n"), "(-1 as i8) << n");
    // Into an fx or px place the cast names it: no integer goes into fixed
    // point implicitly (rulings ▸ Fifty-ninth round 2), so `(1 as u8) << n`
    // is refused at the cut-over, and both checkers name the place's type.
    assert_eq!(written("  f = 1 << n\n"), "(1 as fx) << n");
    clean(&in_proc("  f = (1 as fx) << n\n"));
    assert_eq!(written("  p = 1 << n\n"), "(1 as px) << n");
    clean(&in_proc("  p = (1 as px) << n\n"));
    // A literal the place cannot hold falls back to the smallest integer.
    assert_eq!(written("  f = 200 << n\n"), "(200 as u8) << n");
    assert_eq!(written("  g8 = 2 * (1 << n)\n"), "(1 as u8) << n");
    clean(&in_proc("  g8 = 2 * ((1 as u8) << n)\n"));
}

// ---- D-BREAK-OUTSIDE-LOOP ---------------------------------------------------------

/// `body` as a scene's script after `var m: u8 = 0`.
fn scene(body: &str) -> String {
    format!("var m: u8 = 0\nscene S {{\n{body}  loop {{ yield }}\n}}\n")
}

/// Sound: an outer race without a `finally` whose branch holds an inner
/// race with one is not a `finally` itself (finally_block reads the race's
/// own tokens), so a `break` in that branch leaves the loop.
#[test]
fn a_break_beside_an_inner_finally_is_legal() {
    clean(&scene(
        "  loop {\n    race {\n      wait 1\n    } with {\n      race {\n        wait 1\n      } with {\n        wait 2\n      } finally {\n        m = 1\n      }\n      break\n    }\n  }\n",
    ));
}

/// Sound: a race inside a `finally`, inside a loop around the outer race:
/// a `break` in the inner race's branch would still leave the `finally`.
#[test]
fn a_break_in_a_race_branch_inside_a_finally_is_refused() {
    let got = codes(&scene(
        "  loop {\n    race {\n      wait 1\n    } with {\n      wait 2\n    } finally {\n      race {\n        wait 1\n      } with {\n        break\n      }\n    }\n  }\n",
    ));
    assert!(got.contains(&"D-BREAK-OUTSIDE-LOOP".to_owned()), "{got:?}");
}

/// Sound: `guard … else { break }`, `match` arms, `while` and `for`
/// loops, a `test` block's `repeat`, and a `fn`'s loop.
#[test]
fn breaks_in_other_bodies_inside_loops_are_legal() {
    clean(&scene(
        "  for i in 0..3 {\n    guard m < 9 else {\n      break\n    }\n    match m {\n      1 => { continue }\n      _ => { m += 1 }\n    }\n  }\n",
    ));
    clean(
        "fn f(x: u8) -> u8 {\n  var a: u8 = x\n  while a < 9 max 9 {\n    a += 1\n    if a == 4 {\n      break\n    }\n  }\n  return a\n}\n",
    );
}

/// Sound: a `break` in a `fn` with no loop, and in a handler of an owner
/// whose main script loops, is refused.
#[test]
fn a_break_in_a_fn_or_a_handler_with_no_loop_is_refused() {
    assert_eq!(
        codes("fn f(x: u8) -> u8 {\n  if x > 1 {\n    break\n  }\n  return x\n}\n"),
        ["D-BREAK-OUTSIDE-LOOP"]
    );
    assert_eq!(
        codes(
            "var m: u8 = 0\nscene S {\n  on press a {\n    break\n  }\n  loop {\n    yield\n  }\n}\n"
        ),
        ["D-BREAK-OUTSIDE-LOOP"]
    );
}
