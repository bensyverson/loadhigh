//! Leaves `VwRbZE` (review rv79 F1) and `DLogYa`: the fix that writes a
//! literal-only local's type at its declaration (D-LITERAL-RANGE, and
//! D-NARROWING at a typed write) is one per declaration, and its type holds
//! every literal and every typed value written to the local anywhere in
//! its body. Where another use ties the local to a type that one would
//! break, the remedy still names it but no fix is offered (08 rule 5).
//! Each case applies every fix and checks the result again. The `pin_`
//! tests passed before: they hold what the change keeps.

fn parse_ok(src: &str) -> ldh_syntax::Parse {
    let parse = ldh_syntax::check("t.ldh", src);
    assert!(parse.errors().is_empty(), "{src}\n{:?}", parse.errors());
    parse
}

/// `body` inside a proc with typed parameters; its first line is 2.
fn in_proc(body: &str) -> String {
    format!("proc p(w: u16, n: u8, s: i8, c: bool, f: fx) {{\n{body}}}\n")
}

/// Each diagnostic as `CODE :line:col | remedy`.
fn report(src: &str) -> Vec<String> {
    ldh_check::check(&[parse_ok(src)])
        .diagnostics
        .iter()
        .map(|d| {
            format!(
                "{} :{}:{} | {}",
                d.code.name(),
                d.primary.line,
                d.primary.col,
                d.remedy.as_deref().unwrap_or("")
            )
        })
        .collect()
}

/// Every fix's edits, as `line:col "old" -> "new"`, over all diagnostics.
fn fixes(src: &str) -> Vec<String> {
    ldh_check::check(&[parse_ok(src)])
        .diagnostics
        .iter()
        .flat_map(|d| d.fixes.iter())
        .map(|e| {
            format!(
                "{}:{} {:?} -> {:?}",
                e.span.line, e.span.col, e.old, e.replacement
            )
        })
        .collect()
}

/// `src` with every fix of every diagnostic applied.
fn fixed(src: &str) -> String {
    let parses = [parse_ok(src)];
    let report = ldh_check::check(&parses);
    let mut edits: Vec<(usize, usize, String)> = Vec::new();
    for d in &report.diagnostics {
        for e in &d.fixes {
            let line_start: usize = src
                .split_inclusive('\n')
                .take(e.span.line as usize - 1)
                .map(str::len)
                .sum();
            let at = line_start + e.span.col as usize - 1;
            edits.push((at, e.old.len(), e.replacement.clone()));
        }
    }
    edits.sort_by_key(|a| std::cmp::Reverse(a.0));
    let mut out = src.to_owned();
    for (at, len, new) in edits {
        out.replace_range(at..at + len, &new);
    }
    out
}

/// `body`'s fixes are exactly `want`, and the fixed program is clean.
#[track_caller]
fn fixes_clean(body: &str, want: &[&str]) {
    let src = in_proc(body);
    assert_eq!(fixes(&src), want, "{src}\n{:#?}", report(&src));
    let after = fixed(&src);
    assert_eq!(report(&after), Vec::<String>::new(), "{after}");
}

/// `body` has diagnostics and no fix.
#[track_caller]
fn no_fix(body: &str) -> Vec<String> {
    let src = in_proc(body);
    let r = report(&src);
    assert!(!r.is_empty(), "{src}");
    assert_eq!(fixes(&src), Vec::<String>::new(), "{src}\n{r:#?}");
    r
}

mod one_fix_per_declaration {
    use super::*;

    #[test]
    fn two_refused_writes_get_one_fix_and_one_named_type() {
        let src = in_proc("  var k = 1\n  k = 300\n  k = 400\n");
        assert_eq!(
            report(&src),
            [
                "D-LITERAL-RANGE :3:7 | write the type at :2: var k: u16 = 1 (ldh fix writes it), or use a smaller value",
                "D-LITERAL-RANGE :4:7 | write the type at :2: var k: u16 = 1 (ldh fix writes it), or use a smaller value",
            ]
        );
        fixes_clean(
            "  var k = 1\n  k = 300\n  k = 400\n",
            &["2:8 \"\" -> \": u16\""],
        );
    }

    #[test]
    fn a_later_literal_widens_the_type_an_earlier_write_names() {
        let src = in_proc("  var k = 1\n  k = -1\n  k = 300\n");
        let r = report(&src);
        assert_eq!(r.len(), 2, "{r:#?}");
        for d in &r {
            assert!(d.contains("var k: i16 = 1 (ldh fix writes it)"), "{r:#?}");
        }
        fixes_clean(
            "  var k = 1\n  k = -1\n  k = 300\n",
            &["2:8 \"\" -> \": i16\""],
        );
    }

    #[test]
    fn a_literal_that_fits_is_held_by_the_fix() {
        fixes_clean(
            "  var k = 1\n  k = 200\n  k = -1\n",
            &["2:8 \"\" -> \": i16\""],
        );
    }

    #[test]
    fn writes_in_loops_and_nested_blocks_join_one_fix() {
        fixes_clean(
            "  var k = 0\n  while c max 8 {\n    if c {\n      k = -1\n    }\n  }\n  k = 300\n",
            &["2:8 \"\" -> \": i16\""],
        );
    }

    #[test]
    fn pin_sibling_locals_of_one_name_get_a_fix_each() {
        fixes_clean(
            "  if c {\n    var k = 0\n    k = 300\n  } else {\n    var k = 0\n    k = -1\n  }\n",
            &["3:10 \"\" -> \": u16\"", "6:10 \"\" -> \": i8\""],
        );
    }

    #[test]
    fn an_actor_script_and_a_handler_after_it_get_a_fix_each() {
        let src = "actor A 8x8 {\n  var j = 0\n  j = -1\n  on Hit {\n    var k = 1\n    k = 300\n  }\n  emit Hit\n  loop { yield }\n}\n";
        assert_eq!(
            fixes(src),
            ["2:8 \"\" -> \": i8\"", "5:10 \"\" -> \": u16\""],
            "{:#?}",
            report(src)
        );
        let after = fixed(src);
        assert_eq!(report(&after), Vec::<String>::new(), "{after}");
    }

    #[test]
    fn steps_and_compound_literals_join_the_fix() {
        fixes_clean(
            "  var k = 0\n  k += 1\n  k = k - 1\n  k = 300\n",
            &["2:8 \"\" -> \": u16\""],
        );
        fixes_clean(
            "  var k = 0\n  k = -1\n  k += 300\n",
            &["2:8 \"\" -> \": i16\""],
        );
    }

    #[test]
    fn rand_and_if_values_join_the_fix() {
        fixes_clean(
            "  var k = 0\n  k = rand(0, 300)\n",
            &["2:8 \"\" -> \": u16\""],
        );
        fixes_clean(
            "  var k = 0\n  k = if c { -1 } else { 2 }\n  k = 200\n",
            &["2:8 \"\" -> \": i16\""],
        );
    }

    #[test]
    fn a_built_in_call_the_checker_folds_names_the_type() {
        let src = in_proc("  var r = 1\n  r = abs(-300)\n");
        assert_eq!(
            report(&src),
            [
                "D-LITERAL-RANGE :3:7 | write the type at :2: var r: u16 = 1 (ldh fix writes it), or use a smaller value"
            ]
        );
        fixes_clean("  var r = 1\n  r = abs(-300)\n", &["2:8 \"\" -> \": u16\""]);
        fixes_clean(
            "  var g = 1\n  g = max(2, 300)\n  g = -1\n",
            &["2:8 \"\" -> \": i16\""],
        );
    }

    #[test]
    fn a_typed_write_the_join_holds_keeps_the_fix() {
        fixes_clean(
            "  var k = 0\n  k = n\n  k = -1\n",
            &["2:8 \"\" -> \": i16\""],
        );
    }

    #[test]
    fn pin_a_use_whose_type_holds_the_fix_keeps_it() {
        fixes_clean(
            "  var k = 0\n  k = 300\n  let m: u16 = k\n",
            &["2:8 \"\" -> \": u16\""],
        );
    }

    #[test]
    fn a_comparison_with_a_literal_keeps_the_fix_and_its_literal_joins() {
        fixes_clean(
            "  var k = 0\n  k = 300\n  if k < 10 {\n    k = 1\n  }\n",
            &["2:8 \"\" -> \": u16\""],
        );
        fixes_clean(
            "  var k = 1\n  k = -1\n  if k == 200 {\n    k = 2\n  }\n",
            &["2:8 \"\" -> \": i16\""],
        );
    }
}

mod tied {
    use super::*;

    #[test]
    fn a_use_the_fix_would_break_keeps_the_remedy_and_offers_no_fix() {
        let r = no_fix("  var k = 0\n  k = 300\n  let m: u8 = k\n");
        assert_eq!(
            r,
            ["D-LITERAL-RANGE :3:7 | write the type at :2: var k: u16 = 0, or use a smaller value"]
        );
    }

    #[test]
    fn an_inout_argument_ties_the_local() {
        let src = "proc twice(inout x: u8) {\n  x = 3\n}\nproc p() {\n  var k = 0\n  twice(&k)\n  k = 300\n}\n";
        assert!(!report(src).is_empty(), "{src}");
        assert_eq!(fixes(src), Vec::<String>::new(), "{src}");
    }

    #[test]
    fn a_typed_compound_write_ties_the_local() {
        no_fix("  var k = 0\n  k += n\n  k = 300\n");
    }

    #[test]
    fn a_read_in_arithmetic_beside_a_typed_value_ties_the_local() {
        no_fix("  var k = 0\n  k = 300\n  let m = k + n\n");
    }

    #[test]
    fn a_typed_write_of_another_kind_gives_no_fix() {
        no_fix("  var k = 0\n  k = f\n  k = 300\n");
    }
}

mod narrowing {
    use super::*;

    #[test]
    fn a_typed_write_names_the_declaration_and_fixes_it() {
        let src = in_proc("  var q = 0\n  q = w\n");
        assert_eq!(
            report(&src),
            [
                "D-NARROWING :3:3 | write the type at :2: var q: u16 = 0 (ldh fix writes it), or write as u8 (interpreter-checked) or as! u8 (wraps); clamp first if it may be out of range: min(w, 255) as u8"
            ]
        );
        fixes_clean("  var q = 0\n  q = w\n", &["2:8 \"\" -> \": u16\""]);
    }

    #[test]
    fn a_signed_typed_write_names_a_signed_type() {
        fixes_clean("  var q = 200\n  q = s\n", &["2:8 \"\" -> \": i16\""]);
    }

    #[test]
    fn a_typed_write_and_a_literal_share_one_fix() {
        fixes_clean(
            "  var q = 0\n  q = w\n  q = -1\n",
            &["2:8 \"\" -> \": i32\""],
        );
    }

    #[test]
    fn a_use_the_fix_would_break_names_the_type_with_no_fix() {
        let r = no_fix("  var q = 0\n  q = w\n  let m: u8 = q\n");
        assert_eq!(r.len(), 1, "{r:#?}");
        assert!(
            r[0].starts_with(
                "D-NARROWING :3:3 | write the type at :2: var q: u16 = 0, or write as u8"
            ),
            "{r:#?}"
        );
    }

    #[test]
    fn pin_a_typed_local_keeps_the_cast_remedy() {
        let r = no_fix("  var q: u8 = 0\n  q = w\n");
        assert!(r[0].starts_with("D-NARROWING :3:3 | write as u8"), "{r:#?}");
    }

    #[test]
    fn pin_a_let_literal_local_is_no_place_to_widen() {
        let r = report(&in_proc("  let q = 0\n  q = w\n"));
        assert!(r.iter().all(|d| !d.contains("write the type")), "{r:#?}");
    }
}

/// Leaf `RUD01U` (review rv80 F1): a step, a literal write or a
/// comparison whose value depends on the local's width (04 §6, Revision
/// 87: a wrap, a saturation, a complement, a shift, fixed-point `/` and
/// `%`) withholds the fix, since the wider type would change it. The
/// operators whose result is the same in any type holding it keep it.
mod width {
    use super::*;

    #[test]
    fn a_shift_step_withholds_the_fix() {
        for step in [
            "k = k << 1",
            "k <<= 1",
            "k = k >> 1",
            "k >>= 1",
            "k = 1 + (k << 2)",
        ] {
            no_fix(&format!("  var k = 128\n  {step}\n  k = 300\n"));
        }
    }

    #[test]
    fn a_complement_in_a_step_withholds_the_fix() {
        for step in ["k = ~k", "k = k | ~1", "k = ~k - 1"] {
            no_fix(&format!("  var k = 0\n  {step}\n  k = 300\n"));
        }
    }

    #[test]
    fn a_wrapping_or_saturating_step_withholds_the_fix() {
        for step in [
            "k +%= 1",
            "k = k -% 1",
            "k *%= 2",
            "k +|= 200",
            "k = k -| 1",
        ] {
            no_fix(&format!("  var k = 0\n  {step}\n  k = 300\n"));
        }
    }

    #[test]
    fn a_complemented_literal_written_withholds_the_fix() {
        no_fix("  var k = 0\n  k = ~0\n  k = 300\n");
    }

    #[test]
    fn a_comparison_with_a_complemented_literal_withholds_the_fix() {
        no_fix("  var k = 0\n  k = 300\n  if k == ~0 {\n    k = 1\n  }\n");
    }

    #[test]
    fn a_fixed_point_quotient_or_remainder_step_withholds_the_fix() {
        no_fix("  var g = 0.5\n  g = g / 2.0\n  g = 200.0\n");
        no_fix("  var g = 0.5\n  g = g % 2.0\n  g = 200.0\n");
    }

    #[test]
    fn pin_width_free_steps_keep_the_fix() {
        for step in [
            "k = k + 1",
            "k = k * 2",
            "k = k & 15",
            "k = k | 1",
            "k = k ^ 1",
            "k = k / 2",
            "k %= 3",
            "k = 2 * (k - 1)",
        ] {
            fixes_clean(
                &format!("  var k = 0\n  {step}\n  k = 300\n"),
                &["2:8 \"\" -> \": u16\""],
            );
        }
        fixes_clean(
            "  var k = -1\n  k = -k\n  k = 300\n",
            &["2:8 \"\" -> \": i16\""],
        );
        fixes_clean(
            "  var g = 0.5\n  g = g * 2.0\n  g = 200.0\n",
            &["2:8 \"\" -> \": px\""],
        );
    }
}

/// Leaf `RUD01U` (review rv80 F5): a handler's local in the script's slot
/// is another declaration's, and the script's own uses still count.
mod handlers {
    use super::*;

    #[test]
    fn pin_a_script_use_after_a_handler_still_ties_the_local() {
        let src = "actor A 8x8 {\n  var k = 0\n  k = 300\n  on Hit {\n    var k = 0\n    k = 1\n  }\n  let m: u8 = k\n  emit Hit\n  loop { yield }\n}\n";
        assert!(!report(src).is_empty(), "{src}");
        assert_eq!(fixes(src), Vec::<String>::new(), "{:#?}", report(src));
    }

    #[test]
    fn a_handlers_use_ties_only_its_own_local() {
        let src = "actor A 8x8 {\n  var k = 0\n  k = 300\n  on Hit {\n    var k = 0\n    k = 400\n    let m: u8 = k\n  }\n  emit Hit\n  loop { yield }\n}\n";
        assert_eq!(fixes(src), ["2:8 \"\" -> \": u16\""], "{:#?}", report(src));
        let after = fixed(src);
        assert_eq!(report(&after).len(), 1, "{after}");
    }
}
