//! D-INOUT-UNMARKED: an argument bound to an `inout` parameter is marked at
//! the call site (03 ▸ Parameters, `step(&body, …)`; part 12 ▸ Positions,
//! an `inout` argument). The elaborator refuses a value there, and its fix
//! writes the `&` where the value is a place. Today's checker accepts it
//! until the cut-over; shadow mode reports it (src/shadow.rs).

use super::core_elab_stmts::{refused, typed};

const BUMP: &str = "proc bump(inout n: u8) {\n  n += 1\n}\n";

fn call(args: &str) -> String {
    format!("{BUMP}proc go() {{\n  bump({args})\n}}")
}

#[test]
fn an_unmarked_variable_is_refused_and_the_fix_marks_it() {
    assert_eq!(
        refused(&call("x")),
        "D-INOUT-UNMARKED [x] bump takes inout n: u8; pass &x | write &x fix: &"
    );
}

#[test]
fn an_unmarked_field_or_element_is_refused_and_the_fix_marks_it() {
    let decls = "record R { a: u8 = 0 }\nvar r: R = R()\nvar xs: u8[4] = [0, 0, 0, 0]\n";
    assert_eq!(
        refused(&format!("{decls}{}", call("r.a"))),
        "D-INOUT-UNMARKED [r.a] bump takes inout n: u8; pass &r.a | write &r.a fix: &"
    );
    assert_eq!(
        refused(&format!("{decls}{}", call("xs[1]"))),
        "D-INOUT-UNMARKED [xs[1]] bump takes inout n: u8; pass &xs[1] | write &xs[1] fix: &"
    );
}

#[test]
fn a_labeled_unmarked_argument_is_marked_after_its_label() {
    assert_eq!(
        refused(&call("n: x")),
        "D-INOUT-UNMARKED [x] bump takes inout n: u8; pass &x | write &x fix: &"
    );
    // The fix applied checks clean.
    typed(&call("n: &x"));
}

#[test]
fn a_value_that_is_no_place_is_refused_without_a_fix() {
    assert_eq!(
        refused(&call("x + 1")),
        "D-INOUT-UNMARKED [x + 1] bump takes inout n: u8; x + 1 is a value, and inout takes a place \
         | keep the value in a var on the line before, var v = x + 1, and pass &v"
    );
    assert_eq!(
        refused(&call("3")),
        "D-INOUT-UNMARKED [3] bump takes inout n: u8; 3 is a value, and inout takes a place \
         | keep the value in a var on the line before, var v = 3, and pass &v"
    );
}

#[test]
fn an_unmarked_literal_only_local_is_one_error() {
    // The local's inference makes a quiet pass of the body; the refusal is
    // said once, by the loud one.
    assert_eq!(
        refused(&format!("{BUMP}proc go() {{\n  var k = 1\n  bump(k)\n}}")),
        "D-INOUT-UNMARKED [k] bump takes inout n: u8; pass &k | write &k fix: &"
    );
}

#[test]
fn the_second_of_two_inout_parameters_names_its_own() {
    let src = "proc swap(inout a: u8, inout b: u8) {\n  let t = a\n  a = b\n  b = t\n}\n\
               var y: u8 = 0\nproc go() {\n  swap(&x, y)\n}";
    assert_eq!(
        refused(src),
        "D-INOUT-UNMARKED [y] swap takes inout b: u8; pass &y | write &y fix: &"
    );
}

#[test]
fn shadow_mode_reports_it_and_todays_checker_does_not_yet() {
    let src = format!("var x: u8 = 0\n{}\n", call("x"));
    let parses = [ldh_syntax::check("t.ldh", &src)];
    let codes: Vec<&str> = ldh_check::check(&parses)
        .diagnostics
        .iter()
        .map(|d| d.code.name())
        .collect();
    if cfg!(feature = "core-typing") {
        assert_eq!(codes, ["D-INOUT-UNMARKED"]);
    } else {
        assert!(codes.is_empty(), "{codes:?}");
    }
}
