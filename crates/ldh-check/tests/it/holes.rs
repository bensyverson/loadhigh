//! A template hole is checked as any expression (03 ▸ Templates, Revision
//! 36; rulings ▸ Forty-second round 5, question 133): every rule fires in
//! a hole once, at its place inside the string, and a hole's format is one
//! 03 defines and fits its value's type (D-HOLE-FORMAT).

use ldh_diag::Diagnostic;

fn checked(src: &str) -> Vec<Diagnostic> {
    let parse = ldh_syntax::check("t.ldh", src);
    assert!(parse.errors().is_empty(), "{src}\n{:?}", parse.errors());
    let parses = [parse];
    ldh_check::check(&parses)
        .diagnostics
        .into_iter()
        // D-CHECKER-GAP stays filtered for a_format_on_an_unknown_value_is_not_judged: std.topdown,
        // which ldh-std does not embed, leaves its members untyped, so fail-closed refuses them
        // (part 12 Revision 65; 03 Revision 136, the backlog). These tests ask about the other codes.
        .filter(|d| d.code != ldh_diag::Code::CheckerGap)
        .collect::<Vec<_>>()
}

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

/// The column, from 1, of the first `needle` on line `line` of `src`.
fn col(src: &str, line: usize, needle: &str) -> usize {
    let l = src.lines().nth(line - 1).expect("the line");
    l.find(needle).expect("the needle on the line") + 1
}

/// Asserts `src` gives exactly one diagnostic, `code` at `line` and the
/// column of `needle` there, and returns it.
#[track_caller]
fn one(src: &str, code: &str, line: usize, needle: &str) -> Diagnostic {
    let ds = checked(src);
    assert_eq!(ds.len(), 1, "want one {code}, got {:#?}\n{src}", all(src));
    let d = ds.into_iter().next().unwrap();
    assert_eq!(d.code.name(), code, "{:#?}", all(src));
    assert_eq!(
        (d.primary.line as usize, d.primary.col as usize),
        (line, col(src, line, needle)),
        "{:#?}",
        all(src)
    );
    d
}

#[track_caller]
fn clean(src: &str) {
    let got = all(src);
    assert!(got.is_empty(), "want nothing, got {got:#?}\n{src}");
}

fn show(decls: &str, template: &str) -> String {
    format!("{decls}proc show() {{\n  text \"{template}\" at (0, 0)\n}}\n")
}

// ---- every rule in a hole, once, inside the string --------------------------

#[test]
fn a_mismatched_argument_in_a_hole_is_a_type_mismatch_at_the_argument() {
    let decls = "fn dbl(x: u8) -> u8 {\n  return x * 2\n}\n";
    let src = show(decls, "{dbl(true)}");
    one(&src, "D-TYPE-MISMATCH", 5, "true");
}

#[test]
fn an_unknown_name_past_a_holes_head_is_reported_there() {
    let src = show("var hp: u8 = 3\n", "{hp + nope}");
    let d = one(&src, "D-UNKNOWN-NAME", 3, "nope");
    assert!(
        d.message.starts_with("nope is not declared"),
        "{}",
        d.message
    );
}

#[test]
fn an_unknown_simple_hole_is_reported_once() {
    let src = show("", "{nope}");
    one(&src, "D-UNKNOWN-NAME", 2, "nope");
}

#[test]
fn a_type_named_alone_in_a_hole_is_type_as_value_once() {
    let src = show("enum Mood { calm, cross }\n", "{Mood}");
    one(&src, "D-TYPE-AS-VALUE", 3, "Mood}");
}

#[test]
fn an_implicit_member_alone_in_a_hole_needs_its_type() {
    let src = show("enum Mood { calm, cross }\n", "{.calm}");
    one(&src, "D-ANNOTATION-NEEDED", 3, ".calm");
}

#[test]
fn a_bare_member_compared_in_a_hole_is_bare_member() {
    let src = show(
        "enum Mood { calm, cross }\nvar m: Mood = .calm\n",
        "{m == cross}",
    );
    let ds: Vec<_> = checked(&src)
        .into_iter()
        .filter(|d| d.code.name() == "D-BARE-MEMBER")
        .collect();
    assert_eq!(ds.len(), 1, "{:#?}", all(&src));
}

#[test]
fn a_task_called_in_a_hole_is_task_without_await_without_a_fix() {
    let decls = "task t() -> u8 {\n  yield\n  return 1\n}\n";
    let src = show(decls, "{t()}");
    let d = one(&src, "D-TASK-WITHOUT-AWAIT", 6, "t()");
    assert!(d.fixes.is_empty(), "{:?}", d.fixes);
}

/// The lexing this replaced looked only at bare names (rulings ▸
/// Thirty-eighth round 1: "does not yet look at qualified calls").
/// `sound.master` has no result, so the hole holds no value (D-NO-RESULT,
/// rulings ▸ Forty-sixth round 9), and that is its one diagnostic: a call
/// with no result is not D-PROC-IN-EXPRESSION as well (rulings ▸
/// Forty-seventh round 1; this expected both before).
#[test]
fn a_qualified_no_result_proc_call_in_a_hole_is_no_result_alone() {
    let src = show("use std.sound\n", "{sound.master(1, 2)}");
    let d = one(&src, "D-NO-RESULT", 3, "sound.master");
    assert!(d.fixes.is_empty(), "{:?}", d.fixes);
}

/// The effect rules read a hole's names: a killable reference read in a
/// hole after a wait is held across it.
#[test]
fn a_reference_read_in_a_hole_after_a_wait_is_ref_across_wait() {
    let src = "actor B 8x8 {\n  on press a { kill }\n}\npool bs: B[2]\nscene S {\n  let b = spawn B() in bs else { goto S }\n  wait 3\n  text \"{b.pos.x}\" at (0, 0)\n}\n";
    let ds: Vec<_> = checked(src)
        .into_iter()
        .filter(|d| d.code.name() == "D-REF-ACROSS-WAIT")
        .collect();
    assert_eq!(ds.len(), 1, "{:#?}", all(src));
    assert_eq!(
        (ds[0].primary.line, ds[0].primary.col as usize),
        (8, col(src, 8, "b.pos")),
        "{:#?}",
        all(src)
    );
}

#[test]
fn holes_that_read_names_fields_and_calls_are_clean() {
    clean(&show(
        "record S { x: u8 }\nvar s: S = S(x: 0)\nvar hp: u8 = 3\nfn dbl(x: u8) -> u8 {\n  return x * 2\n}\n",
        "{hp} {s.x} {dbl(hp) + 1} {if hp > 1 { 1 } else { 2 }}",
    ));
}

#[test]
fn a_local_read_in_a_hole_is_its_local() {
    clean("proc show() {\n  let n: u8 = 4\n  text \"{n} {n + 1}\" at (0, 0)\n}\n");
}

#[test]
fn a_proc_outside_a_hole_keeps_its_fix_beside_one_inside() {
    let src = "var n: u8 = 0\nproc twice(x: u8) -> u8 {\n  n = x\n  return x\n}\nproc show() {\n  let s = \"{twice(1)}\"\n  let v = twice(2) + 1\n}\n";
    let ds: Vec<_> = checked(src)
        .into_iter()
        .filter(|d| d.code.name() == "D-PROC-IN-EXPRESSION")
        .collect();
    assert_eq!(ds.len(), 2, "{:#?}", all(src));
    assert!(ds[0].fixes.is_empty(), "the hole's call: {:?}", ds[0].fixes);
    assert!(!ds[1].fixes.is_empty(), "the outer call keeps its fix");
}

// ---- formats ----------------------------------------------------------------

#[test]
fn the_formats_03_defines_are_clean_where_they_fit() {
    clean(&show(
        "var n: u8 = 3\nvar d: i8 = -1\nvar x: fx = 1.5\n",
        "{n:3} {n:03} {d:+} {x:.1} {n} {x:4} {n:+}",
    ));
}

/// Question 789: `.N` (N from 0 to 8) on a fixed-point value, a width, a
/// zero-padded width and `+` on one, and a bare `bool`.
#[test]
fn points_widths_and_signs_fit_a_fixed_point_value_and_a_bool_is_bare() {
    clean(&show(
        "var x: fx = 1.5\nvar p: px = 2\nvar b: bool = true\n",
        "{x:.0} {x:.1} {p:.2} {x:.8} {x} {p} {x:6} {p:07} {x:+} {b} {1.5:.1}",
    ));
}

#[test]
fn a_point_on_an_integer_is_hole_format() {
    let src = show("var n: u8 = 3\n", "{n:.1}");
    let d = one(&src, "D-HOLE-FORMAT", 3, ".1}");
    assert_eq!(
        d.message,
        "{n:.1} formats a u8 value with .1, which takes an fx or px value"
    );
    assert_eq!(
        d.remedy.as_deref(),
        Some("write {n:3}, {n:03}, {n:+} or {n}")
    );
    assert!(d.fixes.is_empty(), "{d:?}");
}

/// Past eight places every digit is 0, and a point needs one digit after
/// it and nothing before it.
#[test]
fn a_point_format_past_eight_or_misshapen_is_not_defined() {
    for f in [".9", ".10", "1.2", ".", "..1", ".1.", "0.5", ".x"] {
        let hole = format!("{{x:{f}}}");
        let src = show("var x: fx = 1.5\n", &hole);
        let d = one(&src, "D-HOLE-FORMAT", 3, &format!("{f}}}"));
        assert_eq!(
            d.message,
            format!("{hole} has the format {f}, which no template defines")
        );
        assert_eq!(
            d.remedy.as_deref(),
            Some("write {x:.1}, {x:3}, {x:03}, {x:+} or {x}")
        );
    }
}

/// `{x:fx}` is retired (question 789): refused, with a fix to `{x:.1}` on
/// a fixed-point value. The fix rounds where the old wording named no
/// rounding, but `fx` never ran on either executor, so no program's
/// output changes (08 rule 5).
#[test]
fn fx_is_retired_with_a_fix_to_one_decimal() {
    let src = show("var x: fx = 1.5\n", "{x:fx}");
    let d = one(&src, "D-HOLE-FORMAT", 3, "fx}");
    assert_eq!(
        d.message,
        "{x:fx} has the retired format fx; .1 shows one decimal"
    );
    assert_eq!(
        d.remedy.as_deref(),
        Some("write {x:.1}, {x:3}, {x:03}, {x:+} or {x}")
    );
    assert_eq!(d.fixes.len(), 1, "{d:?}");
    assert_eq!(
        (d.fixes[0].old.as_str(), d.fixes[0].replacement.as_str()),
        ("fx", ".1")
    );
    let at = src.find("fx}").unwrap();
    assert_eq!((d.fixes[0].span.start, d.fixes[0].span.end), (at, at + 2));
}

/// On a `px` and a fixed-point literal too; on an integer, and on a value
/// whose type is not known, the fix would not fit, so there is none.
#[test]
fn fx_is_fixed_only_where_a_point_fits() {
    for (decl, hole, fixed) in [
        ("var p: px = 2\n", "{p:fx}", true),
        ("", "{1.5:fx}", true),
        ("var n: u8 = 3\n", "{n:fx}", false),
        ("use std.topdown\n", "{topdown.x:fx}", false),
    ] {
        let src = show(decl, hole);
        let ds: Vec<_> = checked(&src)
            .into_iter()
            .filter(|d| d.code.name() == "D-HOLE-FORMAT")
            .collect();
        assert_eq!(ds.len(), 1, "{hole}: {:#?}", all(&src));
        assert!(
            ds[0].message.contains("retired format fx"),
            "{}",
            ds[0].message
        );
        assert_eq!(!ds[0].fixes.is_empty(), fixed, "{hole}: {:?}", ds[0].fixes);
    }
}

#[test]
fn a_format_03_does_not_define_is_hole_format_at_the_format() {
    let src = show("var n: u8 = 3\n", "{n:02x}");
    let d = one(&src, "D-HOLE-FORMAT", 3, "02x");
    assert_eq!(
        d.message,
        "{n:02x} has the format 02x, which no template defines"
    );
    assert_eq!(
        d.remedy.as_deref(),
        Some("write {n:3}, {n:03}, {n:+} or {n}")
    );
}

#[test]
fn an_undefined_format_is_refused_where_the_type_is_not_known() {
    let src = show("", "{f():x}");
    let ds: Vec<_> = checked(&src)
        .into_iter()
        .filter(|d| d.code.name() == "D-HOLE-FORMAT")
        .collect();
    assert_eq!(ds.len(), 1, "{:#?}", all(&src));
}

#[test]
fn a_combined_or_zero_width_format_is_not_defined() {
    let src = show("var n: u8 = 3\n", "{n:+3} {n:0} {n:fx3}");
    let ds = checked(&src);
    assert_eq!(ds.len(), 3, "{:#?}", all(&src));
    assert!(ds.iter().all(|d| d.code.name() == "D-HOLE-FORMAT"));
}

#[test]
fn a_width_on_text_is_hole_format() {
    let src = show("var name: text = \"Ann\"\n", "{name:5}");
    let d = one(&src, "D-HOLE-FORMAT", 3, "5}");
    assert_eq!(
        d.message,
        "{name:5} formats a text value with 5, which takes a number"
    );
    assert_eq!(d.remedy.as_deref(), Some("write {name}"));
}

#[test]
fn a_format_on_an_unknown_value_is_not_judged() {
    // An unembedded module's member is the unknown value.
    clean(&show(
        "use std.topdown\nvar hp: u8 = 3\n",
        "{hp:3} {topdown.x:+}",
    ));
}

// ---- strings read from the tree ----------------------------------------------

/// D-UNKNOWN-DECOMPOSED names the unit before an unjoined mark: after a
/// hole whose expression holds braces, that is the whole hole, which the
/// parser ends at its matching `}`, not at the first.
#[test]
fn a_mark_after_a_hole_with_braces_names_the_whole_hole() {
    let src = "var c: bool = true\nproc show() {\n  text \"{if c { 1 } else { 2 }}\\u{0331}\" at (0, 0)\n}\n";
    let d = one(src, "D-UNKNOWN-DECOMPOSED", 3, "\\u{0331}");
    assert!(
        d.message
            .contains("{if c { 1 } else { 2 }} followed by U+0331"),
        "{}",
        d.message
    );
}
