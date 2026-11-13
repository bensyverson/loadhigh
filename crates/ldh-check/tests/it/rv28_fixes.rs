//! The fixes of review rv28's findings (leaf `6NHnRu`): the cases each
//! probe in rv28_probes.rs does not cover, the other spelling, the compound
//! form, and the true error beside each false one, which must stay.

use ldh_diag::Diagnostic;

use super::shadow::until_cut_over;

fn checked(src: &str) -> Vec<Diagnostic> {
    let p = ldh_syntax::check("t.ldh", src);
    assert!(p.errors().is_empty(), "{src}\n{:?}", p.errors());
    ldh_check::check(&[p]).diagnostics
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

const BALL: &str = "actor Ball 8x8 {\n  vx: i8 = 0\n}\n";

/// A table of two rows (lines 1 to 5).
const FOES: &str = "record Foe { hp: u8 }\ntable foes: Foe (hp) {\n  A: 1\n  B: 2\n}\n";

// ---- F1: the trail's own kill ends it in the effects CFG ---------------------

#[test]
fn a_parenthesized_kill_self_ends_a_loops_path() {
    clean(
        "actor Hunter 8x8 {\n  hp: u8 = 1\n  loop {\n    if hp == 0 {\n      kill (self)\n    } else {\n      yield\n    }\n  }\n}\n",
    );
}

#[test]
fn a_kill_of_another_actor_does_not_end_a_loops_path() {
    let got = codes(&format!(
        "{BALL}task t(b: Ball) {{\n  loop {{\n    if b.vx == 0 {{\n      kill b\n    }} else {{\n      yield\n    }}\n  }}\n}}\n"
    ));
    assert!(
        got.contains(&"D-LOOP-WITHOUT-WAIT :5".to_owned()),
        "{got:#?}"
    );
}

#[test]
fn a_loop_whose_kill_has_no_else_still_needs_a_wait() {
    assert_eq!(
        codes(
            "enum St { go, done }\nactor Hunter 8x8 {\n  st: St = .go\n  loop {\n    if st == .done {\n      kill\n    }\n  }\n}\n"
        ),
        ["D-LOOP-WITHOUT-WAIT :4"]
    );
}

#[test]
fn a_statement_after_a_bare_kill_in_a_handler_is_unreachable() {
    assert_eq!(
        codes(
            "actor Hunter 8x8 {\n  hp: u8 = 1\n  on hit Hunter as o {\n    kill\n    hp = 2\n  }\n  yield\n}\n"
        ),
        ["W-UNREACHABLE :5"]
    );
}

#[test]
fn a_statement_after_a_kill_of_another_actor_runs() {
    clean(&format!(
        "{BALL}task t(b: Ball) {{\n  kill b\n  wait 1\n}}\n"
    ));
}

// ---- F2: a row match is total for the flow walk ------------------------------

#[test]
fn a_qualified_row_match_whose_arms_all_leave_leaves() {
    clean(&format!(
        "{FOES}{BALL}proc t(b: Ball?, r: foes.Row) {{\n  guard let b else {{\n    match r {{\n      foes.A => {{ return }}\n      foes.B => {{ return }}\n    }}\n  }}\n  b.vx = 1\n}}\n"
    ));
}

#[test]
fn a_row_match_with_an_arm_that_goes_on_leaves_the_access_judged() {
    assert_eq!(
        codes(&format!(
            "{FOES}{BALL}proc t(b: Ball?, r: foes.Row) {{\n  if b == none {{\n    match r {{\n      .A => {{ return }}\n      .B => {{ }}\n    }}\n  }}\n  b.vx = 1\n}}\n"
        )),
        ["D-OPTIONAL-UNCHECKED :16"]
    );
}

/// A row match missing a row is D-MATCH-NOT-EXHAUSTIVE, once: the flow
/// walk reads it as the enum's, total, so nothing after it adds a second.
#[test]
fn a_non_exhaustive_row_match_is_reported_once() {
    assert_eq!(
        codes(&format!(
            "{FOES}{BALL}proc t(b: Ball?, r: foes.Row) {{\n  guard let b else {{\n    match r {{\n      .A => {{ return }}\n    }}\n  }}\n  b.vx = 1\n}}\n"
        )),
        ["D-MATCH-NOT-EXHAUSTIVE :11"]
    );
}

// ---- F3: a finally is walked from every way out --------------------------------

#[test]
fn an_else_in_a_par_finally_after_branches_that_leave_is_judged() {
    let got = codes(&format!(
        "{BALL}var flag: bool = false\ntask t(b: Ball?) {{\n  par {{\n    return\n  }} with {{\n    return\n  }} finally {{\n    guard let c = b else {{ flag = true }}\n    c.vx = 1\n  }}\n  wait 1\n}}\n"
    ));
    assert!(
        got.contains(&"D-ELSE-MUST-LEAVE :11".to_owned()),
        "{got:#?}"
    );
}

/// A race may be aborted at any wait in its branches, and its `finally`
/// runs there: at `wait 1`, `c` is still none, though both branches end
/// with it set.
#[test]
fn a_finally_is_walked_from_each_wait_a_race_may_be_aborted_at() {
    assert_eq!(
        codes(&format!(
            "{BALL}task t(b: Ball) {{\n  var c: Ball? = none\n  race {{\n    wait 1\n    c = b\n    wait 5\n  }} with {{\n    wait 2\n    c = b\n    wait 3\n  }} finally {{\n    c.vx = 1\n  }}\n}}\n"
        )),
        ["D-OPTIONAL-UNCHECKED :15"]
    );
}

/// What the branches' normal ends narrowed held after the race (the way
/// out by `return` reaching the `finally`, not the statement after it)
/// while a test in a branch narrowed; since rulings ▸ Seventy-sixth round 1
/// only a `guard let` does, and its unwrapping ends with the branch's block
/// (03 ▸ Optional references: "to the end of the enclosing block"), so the
/// read after the race is unchecked.
#[test]
fn an_unwrap_in_a_branch_ends_with_its_block() {
    assert_eq!(
        codes(&format!(
            "{BALL}task t(b: Ball?) {{\n  race {{\n    guard let b else {{ return }}\n    wait 1\n  }} with {{\n    guard let b else {{ return }}\n    wait 2\n  }} finally {{\n  }}\n  b.vx = 1\n}}\n"
        )),
        ["D-OPTIONAL-UNCHECKED :13"]
    );
}

/// Races nested in `finally` bodies, each left by a `goto`: the walk takes
/// each `finally` once (a walk per way out doubled at each level and did
/// not end on ldh-interp's 250 of them, rv25::stack). Each inner race's
/// `goto` and waits are D-FINALLY-EFFECT since question 365 was built
/// (leaf `ItxAsF`), once each; the flow walk adds nothing.
#[test]
fn races_nested_in_finally_bodies_are_walked_once_each() {
    let mut body = String::from("x = 1");
    for _ in 0..200 {
        body = format!("race {{\ngoto T\n}} with {{\nwait 9\n}} finally {{\n{body}\n}}");
    }
    let got = codes(&format!(
        "var x: u8 = 0\nscene S {{\n{body}\nloop {{ yield }}\n}}\nscene T {{\nloop {{ yield }}\n}}\nstart S\n"
    ));
    assert_eq!(got.len(), 199 * 2, "{got:#?}");
    assert!(
        got.iter().all(|d| d.starts_with("D-FINALLY-EFFECT")),
        "{got:#?}"
    );
}

/// What the `finally` ends, it ends after the race too.
#[test]
fn what_a_finally_ends_stays_ended_after_the_race() {
    assert_eq!(
        codes(&format!(
            "{BALL}task t(b: Ball?) {{\n  var c: Ball? = b\n  if c == none {{ return }}\n  race {{\n    if b == none {{ return }}\n    wait 1\n  }} with {{\n    wait 2\n  }} finally {{\n    c = none\n  }}\n  c.vx = 1\n}}\n"
        )),
        ["D-OPTIONAL-UNCHECKED :15"]
    );
}

#[test]
fn a_narrowing_held_on_every_way_out_holds_in_the_finally() {
    clean(&format!(
        "{BALL}task t(b: Ball?) {{\n  guard let b else {{ return }}\n  race {{\n    return\n  }} with {{\n    wait 1\n  }} finally {{\n    b.vx = 1\n  }}\n}}\n"
    ));
}

// ---- F4: a named constant is followed --------------------------------------------

#[test]
fn a_named_zero_divides_by_zero_in_every_form() {
    assert_eq!(
        codes(
            "let Z = 0\nproc p(w: u8) {\n  let a: u8 = w % Z\n  var x: u8 = w\n  x /= Z\n  let b: u8 = w / (Z)\n}\n"
        ),
        [
            "D-DIVIDE-BY-ZERO :3",
            "D-DIVIDE-BY-ZERO :5",
            "D-DIVIDE-BY-ZERO :6"
        ]
    );
}

#[test]
fn a_constant_folded_from_other_constants_is_followed() {
    assert_eq!(
        codes("let A = 1\nlet Z = A - 1\nproc p(w: u8) {\n  let a: u8 = w / Z\n}\n"),
        ["D-DIVIDE-BY-ZERO :4"]
    );
    assert_eq!(
        codes("let SH: u8 = 4 + 4\nproc p(w: u8) {\n  var x: u8 = w\n  x <<= SH\n}\n"),
        ["D-LITERAL-RANGE :4"]
    );
}

/// A negative named count is out of range, once: not also a count of a
/// signed type.
#[test]
fn a_negative_named_count_is_out_of_range_once() {
    assert_eq!(
        codes("let N = -1\nproc p(w: u8) {\n  let a: u8 = w >> N\n}\n"),
        ["D-LITERAL-RANGE :3"]
    );
}

#[test]
fn a_named_zero_wait_in_its_other_spellings_is_refused() {
    assert_eq!(
        codes("let Z: u8 = 0\nscene Main {\n  wait Z\n  wait (0)\n  yield\n}\n"),
        ["D-WAIT-ZERO :3", "D-WAIT-ZERO :4"]
    );
}

/// What is not a constant zero stays clean: a nonzero constant, a
/// parameter named like one, and a value behind a `fn` call (leaf ei6pny).
#[test]
fn what_is_not_a_named_constant_zero_stays_clean() {
    clean("let Z = 1\nproc p(w: u8) {\n  let a: u8 = w / Z\n}\n");
    clean("let Z = 0\nfn g(w: u8, Z: u8) -> u8 {\n  return w / Z\n}\n");
    clean(
        "let Z: u8 = f()\nfn f() -> u8 {\n  return 0\n}\nproc p(w: u8) {\n  let a: u8 = w / Z\n}\n",
    );
}

// ---- F5: a fixed-point shift's raw width ------------------------------------------

#[test]
fn a_compound_shift_past_a_fixed_point_width_is_refused() {
    assert_eq!(
        codes(
            "proc p(f: fx, x: px) {\n  var a: fx = f\n  a <<= 16\n  var b: px = x\n  b >>= 24\n  let c: fx = f << 15\n  let d: px = x >> 23\n}\n"
        ),
        ["D-LITERAL-RANGE :3", "D-LITERAL-RANGE :5"]
    );
    assert_eq!(
        codes("let S = 16\nproc p(f: fx) {\n  let a: fx = f << S\n}\n"),
        ["D-LITERAL-RANGE :3"]
    );
}

#[test]
fn the_fixed_point_width_message_names_its_raw_bits() {
    assert_eq!(
        all("proc p(x: px) {\n  let b: px = x >> 24\n}\n"),
        [
            "D-LITERAL-RANGE :2:20 24 does not fit a shift count of px (max 23) in x >> 24 | use a count from 0 to 23: a shift by 24 or more leaves only the sign of a px"
        ]
    );
}

// ---- F6: a cycle through a table cell ------------------------------------------------

#[test]
fn a_cycle_through_a_cell_and_another_let_is_reported_once_naming_the_cell() {
    let got = all(
        "record Foe { hp: u8 }\nlet A: u8 = foes.X.hp\nlet B: u8 = A\ntable foes: Foe (hp) {\n  X: B\n}\nscene Main {\n  yield\n}\n",
    );
    assert_eq!(got.len(), 1, "{got:#?}");
    assert!(
        got[0].starts_with("D-RECURSION :2:5 let A reads itself via foes.X.hp"),
        "{got:#?}"
    );
}

/// A cell is its own value: a `let` reading one cell, named in another
/// cell or another column, is no cycle.
#[test]
fn a_let_named_in_another_cell_than_it_reads_is_no_cycle() {
    clean(
        "record Foe { hp: u8, atk: u8 }\nlet A: u8 = foes.X.hp\ntable foes: Foe (hp, atk) {\n  X: 1 A\n  Y: A 2\n}\nscene Main {\n  yield\n}\n",
    );
}

// ---- F7: a literal shifted by a negative literal ------------------------------------

#[test]
fn a_literal_shifted_by_any_negative_literal_is_refused() {
    assert_eq!(
        codes(
            "proc p() {\n  let a: u8 = 1 >> -1\n  let b: i32 = 4 << -2\n  let c: u8 = 1 << 0\n}\n"
        ),
        ["D-LITERAL-RANGE :2", "D-LITERAL-RANGE :3"]
    );
}

// ---- F8: a none arm on a value with no none ------------------------------------------

#[test]
fn a_none_arm_on_a_number_is_never_none_and_says_why() {
    assert_eq!(
        all("proc q(n: u8) {\n  match n {\n    none => { }\n    _ => { }\n  }\n}\n"),
        [
            "D-NEVER-NONE :3:5 n cannot be none here (its type is u8), so none => never matches | drop the none arm"
        ]
    );
}

/// This test was `a_none_arm_on_an_optional_stays_legal`. Rulings ▸
/// Sixty-first round 1 (03 Revision 104) refuses a `none =>` arm on any
/// optional: optionals keep one way to unwrap, `if let` and its kin.
/// Today's checker accepts it until the cut-over; the elaborator's `match`
/// typing refuses it at the pattern.
#[test]
fn a_none_arm_on_an_optional_is_refused() {
    let dir = "proc q(d: Dir?) {\n  match d {\n    none => { }\n    _ => { }\n  }\n}\n";
    let ball = format!(
        "{BALL}proc q(b: Ball?) {{\n  match b {{\n    none => {{ }}\n    _ => {{ }}\n  }}\n}}\n"
    );
    assert_eq!(
        codes(dir),
        until_cut_over(vec![], vec!["D-TYPE-MISMATCH :3".to_owned()])
    );
    assert_eq!(
        codes(&ball),
        until_cut_over(vec![], vec!["D-TYPE-MISMATCH :6".to_owned()])
    );
}

// ---- F9: the row-literal remedy keeps the comparison ---------------------------------

/// A row's number is its place in the table from 0 (`r as u8`; 03 ▸
/// Arrays, `t.Row`), so the literal 1 numbers the second row.
#[test]
fn the_row_literal_remedy_keeps_the_operator_and_the_order() {
    let q = |test: &str| {
        one_remedy(&format!(
            "{FOES}proc q(r: foes.Row) {{\n  if {test} {{ }}\n}}\n"
        ))
    };
    assert_eq!(
        q("r == 0"),
        "compare the number, r as u8 == 0, or the row it numbers, r == foes.A"
    );
    assert_eq!(
        q("1 != r"),
        "compare the number, 1 != r as u8, or the row it numbers, foes.B != r"
    );
    assert_eq!(q("r < 2"), "compare the number: r as u8 < 2");
    assert_eq!(
        q("2 != r"),
        "foes has no row 2: compare a row name, such as foes.A != r, or the number, 2 != r as u8"
    );
    assert_eq!(
        q("r == -1"),
        "a row's number is never negative: compare a row name, such as r == foes.A"
    );
}

/// Each remedy checks once written.
#[test]
fn the_row_literal_remedies_check_when_written() {
    for test in [
        "r as u8 != 1",
        "r != foes.B",
        "foes.B != r",
        "r as u8 < 2",
        "2 != r as u8",
    ] {
        clean(&format!(
            "{FOES}proc q(r: foes.Row) {{\n  if {test} {{ }}\n}}\n"
        ));
    }
}

// ---- F10: a wait keeps the narrowing of what no kill ends ----------------------------

#[test]
fn a_yield_keeps_the_narrowing_of_a_dir_optional() {
    assert_eq!(
        codes("task t(d: Dir?) {\n  guard let d else { return }\n  yield\n  if let d { }\n}\n"),
        ["D-NEVER-NONE :4"]
    );
}

// ---- F11: the annotation example names the type every write needs --------------------

#[test]
fn the_annotation_example_names_the_type_of_every_later_write() {
    let src = "proc p(w: u16, s: i8) {\n  var c = 0\n  let n: i32 = c\n  c = w\n  c = s\n}\n";
    let remedy = one_remedy(src);
    let example = remedy.strip_prefix("write the type: ").unwrap_or(&remedy);
    clean(&src.replace("var c = 0", example));
}

/// The true error beside the cascade: `&e` of an `i32` local against an
/// `inout u16` with no annotation needed is the mismatch it is.
#[test]
fn an_inout_mismatch_with_no_annotation_needed_is_still_reported() {
    assert_eq!(
        codes(
            "proc twice(inout x: u16) {\n  x = 300\n}\nproc p() {\n  var e = -1\n  twice(&e)\n}\n"
        ),
        ["W-WIDENED-LOCAL :5", "D-TYPE-MISMATCH :6"]
    );
}

// ---- F12: a shift count of a signed type -----------------------------------------------

#[test]
fn a_shift_count_of_a_signed_type_is_a_mismatch_in_every_form() {
    assert_eq!(
        codes(
            "proc p(w: u8, n: i8, m: i16) {\n  let a: u8 = w << n\n  var x: u8 = w\n  x <<= n\n  x >>= m\n  let b: u8 = 1 << n\n}\n"
        ),
        // Since rulings ▸ Fifty-first round 7 the literal shifted by a
        // count that is no constant is its own mistake too (round51_shifts.rs).
        [
            "D-TYPE-MISMATCH :2",
            "D-TYPE-MISMATCH :4",
            "D-TYPE-MISMATCH :5",
            "D-ANNOTATION-NEEDED :6",
            "D-TYPE-MISMATCH :6"
        ]
    );
}

#[test]
fn a_signed_shift_count_says_how_to_make_it_unsigned() {
    assert_eq!(
        all("proc p(w: u8, n: i8) {\n  let a: u8 = w << n\n}\n"),
        [
            "D-TYPE-MISMATCH :2:20 expected an unsigned integer in count of <<, found i8 (n) | w << (n as u8) (interpreter-checked), or make n unsigned"
        ]
    );
}

#[test]
fn an_unsigned_or_constant_shift_count_stays_clean() {
    clean(
        "proc p(w: u8, n: u8, m: u16) {\n  let a: u8 = w << n\n  let b: u8 = w >> m\n  let c: u8 = w << 3\n}\n",
    );
}
