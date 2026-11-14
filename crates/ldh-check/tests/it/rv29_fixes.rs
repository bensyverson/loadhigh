//! Tests written with the fixes of review rv29's findings in ldh-check
//! (leaf `ItxAsF`), beyond its probes (rv29_probes.rs).

use ldh_diag::Diagnostic;

fn checked(src: &str) -> Vec<Diagnostic> {
    let p = ldh_syntax::check("t.ldh", src);
    assert!(p.errors().is_empty(), "{src}\n{:?}", p.errors());
    ldh_check::check(&[p]).diagnostics
}

/// Each diagnostic as `CODE :line`.
fn codes(src: &str) -> Vec<String> {
    checked(src)
        .iter()
        .map(|d| format!("{} :{}", d.code.name(), d.primary.line))
        .collect()
}

const BALL: &str = "actor Ball 8x8 {\n  vx: i8 = 0\n}\n";

// ---- F1: a break leaves through every finally around it ---------------------

/// A `break` through two nested races runs both `finally` bodies before the
/// loop is left: the inner one's `c = none` holds after the loop, and the
/// outer one's `c = b` overrode it until rulings ▸ Seventy-sixth round 1,
/// since when an assignment narrows nothing and `c` is unchecked either way.
#[test]
fn a_break_through_two_finally_bodies_holds_what_both_did() {
    let src = |outer: &str| {
        format!(
            "{BALL}task t(b: Ball) {{\n  var c: Ball? = b\n  loop {{\n    race {{\n      race {{\n        break\n      }} with {{\n        wait 1\n      }} finally {{\n        c = none\n      }}\n    }} with {{\n      wait 2\n    }} finally {{\n      {outer}\n    }}\n    wait 1\n  }}\n  c.vx = 1\n}}\n"
        )
    };
    assert_eq!(codes(&src("b.vx = 0")), ["D-OPTIONAL-UNCHECKED :22"]);
    assert_eq!(codes(&src("c = b")), ["D-OPTIONAL-UNCHECKED :22"]);
}

/// A `break` of a loop inside the branch stays in the branch: what the
/// `finally` does is not on the way to that loop's end. (The `guard let`
/// was `var c: Ball? = b` narrowing `c` until rulings ▸ Seventy-sixth
/// round 1; the `finally`'s `c` is the `var`, out of the guard's block.)
#[test]
fn a_break_of_a_loop_inside_the_branch_does_not_run_the_finally() {
    assert_eq!(
        codes(&format!(
            "{BALL}task t(b: Ball?) {{\n  var c: Ball? = b\n  race {{\n    guard let c else {{ return }}\n    loop {{\n      break\n    }}\n    c.vx = 2\n    wait 1\n  }} with {{\n    wait 2\n  }} finally {{\n    c = none\n  }}\n}}\n"
        )),
        Vec::<String>::new()
    );
}

// ---- F8: what may stop the trail, and what may not ---------------------------

/// A proc that only writes, spawns or kills another actor does not stop its
/// caller's trail, so a call of it is no way out to the `finally`; one that
/// stops it through a callee is. Each branch's `c = b` made `c` exist
/// until rulings ▸ Seventy-sixth round 1; nothing in a branch can unwrap
/// for the `finally` now (an unwrap ends with its block), so every form
/// is unchecked and the way out is no longer seen through this code.
#[test]
fn only_a_call_that_may_stop_the_trail_reaches_the_finally() {
    let src = |stop: &str| {
        format!(
            "{BALL}actor Foe 8x8 {{\n  hp: u8 = 0\n}}\nvar hp: u8 = 0\nproc tidy() {{\n  hp = 1\n}}\nproc more() {{\n  spawn Ball\n}}\nproc other(o: Foe) {{\n  kill o\n}}\nproc die() {{\n  kill\n}}\nproc deep() {{\n  die()\n}}\ntask t(b: Ball, f: Foe) {{\n  var c: Ball? = none\n  race {{\n    {stop}\n    c = b\n    wait 1\n  }} with {{\n    c = b\n    wait 2\n  }} finally {{\n    c.vx = 1\n  }}\n}}\n"
        )
    };
    for quiet in ["tidy()", "more()", "other(f)"] {
        assert_eq!(codes(&src(quiet)), ["D-OPTIONAL-UNCHECKED :33"], "{quiet}");
    }
    assert_eq!(codes(&src("deep()")), ["D-OPTIONAL-UNCHECKED :33"]);
}

/// An `emit` whose handlers never kill is no way out. As above, `c = b`
/// narrows nothing since rulings ▸ Seventy-sixth round 1, so `c` is
/// unchecked in the `finally` whatever the `emit` is.
#[test]
fn an_emit_no_handler_of_which_kills_is_no_way_out() {
    assert_eq!(
        codes(&format!(
            "{BALL}var hp: u8 = 0\nactor Hunter 8x8 {{\n  on ping {{\n    hp = 1\n  }}\n  yield\n}}\ntask t(b: Ball) {{\n  var c: Ball? = none\n  race {{\n    emit ping\n    c = b\n    wait 1\n  }} with {{\n    c = b\n    wait 2\n  }} finally {{\n    c.vx = 1\n  }}\n}}\n"
        )),
        ["D-OPTIONAL-UNCHECKED :21"]
    );
}

// ---- F9: no promotion across kinds -------------------------------------------

/// A write of another kind leaves a literal-only local its literals' type,
/// read as that type after it, and a typed number of its kind is held to it
/// (rulings ▸ Eighty-first round 2: it promoted the local before).
#[test]
fn a_literal_only_local_keeps_its_type_after_a_write_of_another_kind() {
    assert_eq!(
        codes("proc s() {\n  var c = 0\n  c = true\n  let j: bool = c\n}\n"),
        ["D-TYPE-MISMATCH :3", "D-TYPE-MISMATCH :4"]
    );
    assert_eq!(
        codes("proc s(w: u16) {\n  var c = 0\n  c = true\n  c = w\n  let k: u16 = c\n}\n"),
        ["D-TYPE-MISMATCH :3", "D-NARROWING :4"]
    );
}

// ---- F2: typed folding ---------------------------------------------------------

/// Each operation is judged in its result type: a signed `let` past its
/// top, and a sum past its type before it is halved, are D-LITERAL-RANGE
/// at the initializer (question 401, provisional, the hard line; they
/// wrapped silently before), and a complement stays in its type.
#[test]
fn a_typed_constant_is_judged_in_its_type_at_each_operation() {
    assert_eq!(
        codes("let Z: i8 = 127\nlet W: i8 = Z + 1\n"),
        ["D-LITERAL-RANGE :2"]
    );
    assert_eq!(
        codes("let Z: u8 = 250\nlet H: u8 = (Z + 10) / 2\n"),
        ["D-LITERAL-RANGE :2"]
    );
    assert_eq!(
        codes("let Z: u8 = 250\nlet N: u8 = ~Z\nproc p(w: u8) {\n  let b: u8 = w >> N\n}\n"),
        Vec::<String>::new()
    );
}

// ---- F3, F4: remedies that check once written ---------------------------------

/// A called count is atomic and is not parenthesized again; a compound
/// assignment's remedy keeps its operator.
#[test]
fn the_signed_count_remedy_parenthesizes_only_what_needs_it() {
    let remedy = |src: &str| {
        let got = checked(src);
        assert_eq!(got.len(), 1, "{src}");
        got[0].remedy.clone().unwrap_or_default()
    };
    let r = remedy("fn g() -> i8 {\n  return 1\n}\nproc p(w: u8) {\n  let a: u8 = w << g()\n}\n");
    assert!(
        r.starts_with("w << (g() as u8) (interpreter-checked)"),
        "{r}"
    );
    let r = remedy("proc p(n: i8) {\n  var w: u8 = 1\n  w <<= n - 1\n}\n");
    assert!(
        r.starts_with("w <<= ((n - 1) as u8) (interpreter-checked)"),
        "{r}"
    );
}

/// A literal past `u16` asks for a `u32`.
#[test]
fn the_row_literal_number_remedy_widens_to_the_literal() {
    let src = "record Foe { hp: u8 }\ntable foes: Foe (hp) {\n  A: 1\n}\nproc q(r: foes.Row) {\n  if r < 70000 { }\n}\n";
    let got = checked(src);
    assert_eq!(got.len(), 1);
    assert_eq!(
        got[0].remedy.as_deref(),
        Some("compare the number: r as u32 < 70000")
    );
}

// ---- F5: a row read whole, and a cell read alone ----------------------------------

/// A cell read alone reads only that cell: the row's other cell may read
/// the `let` that reads it.
#[test]
fn a_cell_read_alone_is_no_cycle_with_its_rows_other_cells() {
    assert_eq!(
        codes(
            "record Foe { hp: u8, atk: u8 }\nlet A: u8 = foes.X.hp\ntable foes: Foe (hp, atk) {\n  X: 1 A\n}\nscene Main {\n  yield\n}\n"
        ),
        Vec::<String>::new()
    );
}
