//! Leaf `D84rlV`, rulings ▸ Eighty-first round 2: a literal-only local
//! takes its literal's own type at its declaration, and no later line
//! widens it. `var k = 1` is a `u8`; a later `k = 300` is D-LITERAL-RANGE
//! at the write, whose remedy and fix write the declaration's type
//! (`var k: u16 = 1`). D-ANNOTATION-NEEDED loses every case a widening gave
//! it, and W-WIDENED-LOCAL is retired: a typed write is held to the local's
//! type as any write is (D-NARROWING), and so is `&k` against an `inout`.
//! The `pin_` tests passed before the rule was built: they hold what it
//! keeps (a declaration's own type, a typed local's remedy, literal fitting).

fn parse_ok(src: &str) -> ldh_syntax::Parse {
    let parse = ldh_syntax::check("t.ldh", src);
    assert!(parse.errors().is_empty(), "{src}\n{:?}", parse.errors());
    parse
}

/// `body` inside `proc p(w: u16, n: u8, s: i8, c: bool) { … }`; its first
/// line is 2.
fn in_proc(body: &str) -> String {
    format!("proc p(w: u16, n: u8, s: i8, c: bool) {{\n{body}}}\n")
}

/// Each diagnostic as `CODE :line:col message | remedy`.
fn report(src: &str) -> Vec<String> {
    ldh_check::check(&[parse_ok(src)])
        .diagnostics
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

/// Each fix's edits as `line:col "old" -> "new"`, by diagnostic.
fn fixes(src: &str) -> Vec<Vec<String>> {
    ldh_check::check(&[parse_ok(src)])
        .diagnostics
        .iter()
        .map(|d| {
            d.fixes
                .iter()
                .map(|e| {
                    format!(
                        "{}:{} {:?} -> {:?}",
                        e.span.line, e.span.col, e.old, e.replacement
                    )
                })
                .collect()
        })
        .collect()
}

#[track_caller]
fn clean(src: &str) {
    assert_eq!(report(src), Vec::<String>::new(), "{src}");
}

/// The one diagnostic `body` gives inside the proc.
#[track_caller]
fn one(body: &str) -> String {
    let src = in_proc(body);
    let r = report(&src);
    assert_eq!(r.len(), 1, "{src}\n{r:#?}");
    r[0].clone()
}

mod declaration {
    use super::*;

    /// `let t: bool = k` names the type `k` has.
    #[track_caller]
    fn type_of(decl: &str) -> String {
        let r = one(&format!("  {decl}\n  let t: bool = k\n"));
        let found = r.split("found ").nth(1).expect(&r);
        found.split(' ').next().expect(&r).to_owned()
    }

    #[test]
    fn pin_a_nonnegative_integer_that_fits_u8_is_a_u8() {
        assert_eq!(type_of("var k = 1"), "u8");
        assert_eq!(type_of("let k = 255"), "u8");
    }

    #[test]
    fn pin_a_literal_past_255_is_the_smallest_unsigned_type_holding_it() {
        assert_eq!(type_of("var k = 300"), "u16");
        assert_eq!(type_of("var k = 70000"), "u32");
    }

    #[test]
    fn pin_a_negative_literal_is_the_smallest_signed_type_holding_it() {
        assert_eq!(type_of("var k = -1"), "i8");
        assert_eq!(type_of("var k = -200"), "i16");
    }

    #[test]
    fn pin_literals_alone_fold_and_the_value_is_typed() {
        assert_eq!(type_of("var k = 2 + 3"), "u8");
        assert_eq!(type_of("var k = 200 + 100"), "u16");
        assert_eq!(type_of("var k = 0 - 1"), "i8");
    }

    #[test]
    fn pin_a_fixed_point_literal_is_fx_or_px_where_fx_does_not_hold_it() {
        assert_eq!(type_of("var k = 0.5"), "fx");
        assert_eq!(type_of("var k = 200.0"), "px");
    }

    #[test]
    fn pin_rand_of_literals_and_an_if_of_literals_hold_every_literal() {
        assert_eq!(type_of("var k = rand(0, 300)"), "u16");
        assert_eq!(type_of("var k = if c { 1 } else { 300 }"), "u16");
    }

    #[test]
    fn a_task_local_is_typed_the_same_way() {
        let src = "task t() {\n  var k = 1\n  k = 300\n  wait 1\n}\n";
        assert_eq!(
            report(src),
            [
                "D-LITERAL-RANGE :3:7 300 does not fit u8 (max 255) in k | write the type at :2: var k: u16 = 1 (ldh fix writes it), or use a smaller value"
            ]
        );
    }

    #[test]
    fn a_handler_and_a_script_type_their_locals_the_same_way() {
        let src = "actor A 8x8 {\n  on Hit {\n    var k = 1\n    k = 300\n  }\n  var j = 0\n  j = -1\n  emit Hit\n  loop { yield }\n}\n";
        assert_eq!(
            report(src),
            [
                "D-LITERAL-RANGE :4:9 300 does not fit u8 (max 255) in k | write the type at :3: var k: u16 = 1 (ldh fix writes it), or use a smaller value",
                "D-LITERAL-RANGE :7:7 -1 does not fit u8 (max 255) in j | write the type at :6: var j: i8 = 0 (ldh fix writes it), or use a smaller value",
            ]
        );
    }
}

mod literal_writes {
    use super::*;

    #[test]
    fn a_literal_the_local_does_not_hold_is_literal_range_at_the_write() {
        assert_eq!(
            one("  var k = 1\n  k = 300\n"),
            "D-LITERAL-RANGE :3:7 300 does not fit u8 (max 255) in k | write the type at :2: var k: u16 = 1 (ldh fix writes it), or use a smaller value"
        );
    }

    #[test]
    fn the_fix_writes_the_type_on_the_declaration() {
        let src = in_proc("  var k = 1\n  k = 300\n");
        assert_eq!(fixes(&src), [["2:8 \"\" -> \": u16\""]]);
    }

    #[test]
    fn a_negative_literal_names_the_smallest_signed_type_holding_both() {
        assert_eq!(
            one("  var k = 0\n  k = -1\n"),
            "D-LITERAL-RANGE :3:7 -1 does not fit u8 (max 255) in k | write the type at :2: var k: i8 = 0 (ldh fix writes it), or use a smaller value"
        );
        assert_eq!(
            one("  var k = 200\n  k = -1\n"),
            "D-LITERAL-RANGE :3:7 -1 does not fit u8 (max 255) in k | write the type at :2: var k: i16 = 200 (ldh fix writes it), or use a smaller value"
        );
    }

    #[test]
    fn a_fixed_point_local_names_px() {
        assert_eq!(
            one("  var f = 0.5\n  f = 200.0\n"),
            "D-LITERAL-RANGE :3:7 200.0 does not fit fx (max 127.996) in f | write the type at :2: var f: px = 0.5 (ldh fix writes it), or use a smaller value"
        );
    }

    #[test]
    fn a_literal_no_type_of_the_kind_holds_keeps_the_plain_remedy() {
        let r = one("  var f = 0.5\n  f = 40000.0\n");
        assert!(
            r.starts_with("D-LITERAL-RANGE :3:7 40000.0 does not fit fx"),
            "{r}"
        );
        assert!(!r.contains("write the type"), "{r}");
    }

    #[test]
    fn a_step_and_a_compound_assignment_of_literals_are_held_to_the_type() {
        assert_eq!(
            one("  var k = 0\n  k = k + 300\n"),
            "D-LITERAL-RANGE :3:11 300 does not fit u8 (max 255) in an operand of + | write the type at :2: var k: u16 = 0 (ldh fix writes it), or use a smaller value"
        );
        assert_eq!(
            one("  var k = 0\n  k += 300\n"),
            "D-LITERAL-RANGE :3:8 300 does not fit u8 (max 255) in an operand of += | write the type at :2: var k: u16 = 0 (ldh fix writes it), or use a smaller value"
        );
    }

    #[test]
    fn an_if_of_literals_written_to_the_local_names_the_type() {
        assert_eq!(
            one("  var k = 1\n  k = if c { 2 } else { 300 }\n"),
            "D-LITERAL-RANGE :3:25 300 does not fit u8 (max 255) in k | write the type at :2: var k: u16 = 1 (ldh fix writes it), or use a smaller value"
        );
    }

    #[test]
    fn the_remedy_names_the_declaration_the_write_reaches() {
        // Two locals of one name in sibling scopes: the second is written.
        let r = report(&in_proc(
            "  if c {\n    var k = 0\n    k = 1\n  } else {\n    var k = 200\n    k = 300\n  }\n",
        ));
        assert_eq!(
            r,
            [
                "D-LITERAL-RANGE :7:9 300 does not fit u8 (max 255) in k | write the type at :6: var k: u16 = 200 (ldh fix writes it), or use a smaller value"
            ]
        );
    }

    #[test]
    fn a_write_inside_a_loop_is_reported_once_at_the_write() {
        assert_eq!(
            one("  var k = 0\n  while c max 8 {\n    k = 300\n  }\n"),
            "D-LITERAL-RANGE :4:9 300 does not fit u8 (max 255) in k | write the type at :2: var k: u16 = 0 (ldh fix writes it), or use a smaller value"
        );
    }

    #[test]
    fn pin_a_literal_beside_another_typed_operand_keeps_its_own_remedy() {
        // `n * 300` is no step of k: 300 meets n, a typed u8.
        let r = one("  var k = 0\n  k = n * 300\n");
        assert_eq!(
            r,
            "D-LITERAL-RANGE :3:11 300 does not fit u8 (max 255) in an operand of * | use u16 for an operand of *, or write a value up to 255"
        );
    }

    #[test]
    fn pin_a_typed_local_keeps_its_own_remedy() {
        assert_eq!(
            one("  var k: u8 = 1\n  k = 300\n"),
            "D-LITERAL-RANGE :3:7 300 does not fit u8 (max 255) in k | use u16 for k, or write a value up to 255"
        );
    }
}

mod no_widening {
    use super::*;

    #[test]
    fn a_typed_write_is_held_to_the_local_type() {
        let r = one("  var k = 0\n  k = w\n");
        assert!(
            r.starts_with("D-NARROWING :3:3 assigning u16 (w) to u8 local k loses bits"),
            "{r}"
        );
    }

    #[test]
    fn a_use_before_a_typed_write_needs_no_annotation() {
        let r = report(&in_proc("  var k = 0\n  let m: u8 = k\n  k = w\n"));
        assert_eq!(r.len(), 1, "{r:#?}");
        assert!(r[0].starts_with("D-NARROWING :4:3"), "{r:#?}");
    }

    #[test]
    fn an_inout_argument_of_another_type_is_refused_as_for_a_typed_local() {
        let src =
            "proc twice(inout x: u16) {\n  x = 300\n}\nproc p() {\n  var k = 0\n  twice(&k)\n}\n";
        assert_eq!(
            report(src),
            [
                "D-TYPE-MISMATCH :6:10 expected u16 in argument x of twice, found u8 (&k) | pass a place of type u16: inout writes through it, so its type must be exactly the parameter's"
            ]
        );
    }

    #[test]
    fn steps_that_fit_keep_the_type_and_warn_nothing() {
        clean(&in_proc(
            "  var k = 0\n  k = k + 1\n  k -= 1\n  k = k * 2\n  let m: u8 = k\n",
        ));
    }

    #[test]
    fn pin_a_signed_local_takes_a_signed_typed_write() {
        clean(&in_proc("  var k = -1\n  k = s\n"));
    }

    #[test]
    fn pin_literal_fitting_and_typed_values_are_kept() {
        clean(&in_proc(
            "  var x: u8 = 0\n  x = 3\n  let y = w + 1\n  var z = 0\n  z = n\n",
        ));
    }

    #[test]
    fn a_let_literal_local_written_is_judged_as_a_typed_let_is() {
        // As `let k: u8 = 1` is: the write is refused, and its value is a
        // mistake of its own (stmts.rs ▸ refused_write_value); writing a
        // type would not fix the write, so the remedy names none.
        let both = |decl: &str| report(&in_proc(&format!("  {decl}\n  k = 300\n")));
        assert_eq!(
            both("let k = 1"),
            [
                "D-LET-REASSIGNED :3:3 k is a let constant; this assigns it | declare it with var at :2: var k = 1",
                "D-LITERAL-RANGE :3:7 300 does not fit u8 (max 255) in k | use u16 for k, or write a value up to 255",
            ]
        );
        // D-LET-REASSIGNED's remedy shows each declaration as written
        // (leaf `8nOxFM`); the rest is the same.
        let unshown = |ds: Vec<String>| -> Vec<String> {
            ds.iter()
                .map(|d| d.split(" at :2: ").next().unwrap_or(d).to_owned())
                .collect()
        };
        assert_eq!(unshown(both("let k = 1")), unshown(both("let k: u8 = 1")));
    }

    #[test]
    fn nothing_widened_is_ever_warned() {
        let src = in_proc("  var k = 0\n  k = 300\n  var j = 0\n  j = w\n");
        let r = report(&src);
        assert!(
            r.iter()
                .all(|d| !d.starts_with("W-") && !d.starts_with("D-ANNOTATION")),
            "{r:#?}"
        );
    }
}
