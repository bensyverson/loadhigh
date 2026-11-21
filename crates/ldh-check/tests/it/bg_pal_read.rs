//! Rulings ▸ Hundred-twenty-sixth round 1 (question 992 (a)): a read of
//! `bg.pal` is D-PALETTE-WRITE-ONLY, wherever a value is read: a palette
//! the program writes is one it knows, so it keeps the palette in a `var`
//! of its own. A write stays legal, a test's `set` included.

use ldh_diag::Diagnostic;

const PALS: &str = "palette plain (white, lightgray, darkgray, black)\npalette inverted (black, darkgray, lightgray, white)\n";

const MESSAGE: &str = "bg.pal is write-only; a program knows the palette it sets";
const REMEDY: &str = "keep the palette you set in a var of its own";

fn diags(src: &str) -> Vec<Diagnostic> {
    let parses = [ldh_syntax::check("t.ldh", src)];
    assert!(
        parses[0].errors().is_empty(),
        "{:?}\n{src}",
        parses[0].errors()
    );
    ldh_check::check(&parses).diagnostics
}

/// Each as `line:col CODE message | remedy`.
fn shown(src: &str) -> Vec<String> {
    diags(src)
        .iter()
        .map(|d| {
            format!(
                "{}:{} {} {} | {}",
                d.primary.line,
                d.primary.col,
                d.code.name(),
                d.message,
                d.remedy.as_deref().unwrap_or("")
            )
        })
        .collect()
}

fn refusal(line: u32, col: u32) -> String {
    format!("{line}:{col} D-PALETTE-WRITE-ONLY {MESSAGE} | {REMEDY}")
}

/// `body` as a scene's script, after the two palettes and a palette var.
fn scene(body: &str) -> String {
    format!("{PALS}var keep: palette = plain\nscene Play {{\n{body}\n  wait 1\n}}\nstart Play\n")
}

/// Line 5 is the scene script's first line; `col` is where `bg.pal` starts.
#[track_caller]
fn refused_in_scene(stmt: &str) {
    let col = stmt.find("bg.pal").expect("a read of bg.pal") as u32 + 1;
    let src = scene(stmt);
    assert_eq!(shown(&src), vec![refusal(5, col)], "{src}");
}

#[test]
fn each_read_in_a_script_is_refused_at_the_read() {
    for stmt in [
        "  let was = bg.pal",
        "  let was: palette = bg.pal",
        "  keep = bg.pal",
        "  if bg.pal == inverted { keep = plain }",
        "  match bg.pal {\n    _ => { }\n  }",
        "  wait until bg.pal == plain",
        "  take(bg.pal)",
        "  lend(&bg.pal)",
    ] {
        let stmt_src = stmt.to_owned();
        let src = format!(
            "{PALS}var keep: palette = plain\nproc take(p: palette) {{ }}\nproc lend(inout p: palette) {{ p = plain }}\nscene Play {{\n{stmt_src}\n  wait 1\n}}\nstart Play\n"
        );
        let col = stmt.find("bg.pal").unwrap() as u32 + 1;
        assert_eq!(shown(&src), vec![refusal(7, col)], "{src}");
    }
}

/// `bg.pal = bg.pal` writes its left side and reads its right.
#[test]
fn the_right_side_of_its_own_write_is_a_read() {
    let src = scene("  bg.pal = bg.pal");
    assert_eq!(shown(&src), vec![refusal(5, 12)], "{src}");
}

/// The read's type is the one wanted, so it is no D-TYPE-MISMATCH; and
/// where another type is wanted, the read is refused alone (one fault,
/// one error).
#[test]
fn a_read_into_another_type_is_refused_once() {
    refused_in_scene("  let n: u8 = bg.pal");
}

#[test]
fn a_read_in_a_fn_is_refused() {
    let src = format!("{PALS}fn same() -> bool {{\n  return bg.pal == plain\n}}\n");
    assert_eq!(shown(&src), vec![refusal(4, 10)], "{src}");
}

#[test]
fn a_read_in_a_default_is_refused() {
    let src = format!("{PALS}record R {{ p: palette = bg.pal }}\n");
    assert_eq!(shown(&src), vec![refusal(3, 25)], "{src}");
}

#[test]
fn a_read_in_a_template_hole_is_refused() {
    let src = format!("{PALS}var t: text = \"{{bg.pal}}\"\n");
    assert_eq!(shown(&src), vec![refusal(3, 17)], "{src}");
}

/// A top-level `let` reading it was D-LET-NOT-CONSTANT, `bg` being
/// run-time state; the read is the one fault, so it is this code alone.
#[test]
fn a_top_level_let_reading_it_is_refused_once() {
    let src = format!("{PALS}let START: palette = bg.pal\n");
    assert_eq!(shown(&src), vec![refusal(3, 22)], "{src}");
}

#[test]
fn a_read_in_a_test_is_refused() {
    let src = format!(
        "{PALS}scene Play {{\n  bg.pal = plain\n  wait 1\n}}\nstart Play\ntest T1 \"t\" {{\n  tick 1\n  expect bg.pal == plain\n}}\n"
    );
    assert_eq!(shown(&src), vec![refusal(10, 10)], "{src}");
}

/// What must still work: every write, from a name, a parameter or a
/// `var`, in a script, a proc, a task and a test.
#[test]
fn writes_stay_legal() {
    let src = format!(
        "{PALS}var keep: palette = inverted\nproc set(p: palette) {{\n  bg.pal = p\n}}\ntask flash() {{\n  bg.pal = inverted\n  wait 4\n  bg.pal = keep\n}}\nscene Play {{\n  bg.pal = plain\n  set(inverted)\n  await flash()\n  wait 1\n}}\nstart Play\ntest T1 \"t\" {{\n  set bg.pal = plain\n  tick 1\n}}\n"
    );
    assert_eq!(shown(&src), Vec::<String>::new(), "{src}");
    let parses = [ldh_syntax::check("t.ldh", &src)];
    let checked = ldh_check::check(&parses);
    assert!(
        checked.typed.runnable(),
        "a program that only writes bg.pal is runnable"
    );
}

/// A member `bg` lacks is still D-UNKNOWN-NAME, not this code.
#[test]
fn another_member_of_bg_is_unknown() {
    let src = scene("  let x = bg.pall");
    let got = diags(&src);
    assert_eq!(
        got.iter().map(|d| d.code.name()).collect::<Vec<_>>(),
        vec!["D-UNKNOWN-NAME"],
        "{src}"
    );
}

/// Kept beside an error of a CST pass (owners.rs ▸ merge keeps an
/// elaborator diagnostic beside them only when its code is the
/// elaborator's own), and reported once per read.
#[test]
fn kept_beside_another_error_and_reported_once() {
    // D-LET-NOT-CONSTANT is const_let.rs's, a CST pass.
    let src = format!(
        "{PALS}let K: u32 = ticks\nscene Play {{\n  let was = bg.pal\n  wait 1\n}}\nstart Play\n"
    );
    let got = shown(&src);
    assert!(
        got.iter().any(|d| d.contains("D-LET-NOT-CONSTANT")),
        "the other error: {got:#?}"
    );
    assert_eq!(
        got.iter().filter(|d| **d == refusal(5, 13)).count(),
        1,
        "{got:#?}"
    );
    // Two reads in one expression: each once, at its own read.
    let src = scene("  if bg.pal == bg.pal { keep = plain }");
    let got = shown(&src);
    assert_eq!(got, vec![refusal(5, 6), refusal(5, 16)], "{src}");
}

/// `bg` alone is no value (D-TYPE-AS-VALUE); its remedy said "read its
/// palette, bg.pal", which now leads to this refusal. And a top-level
/// `let` of it is that one error, no longer D-LET-NOT-CONSTANT too.
#[test]
fn bg_as_a_value_points_at_no_read() {
    for src in [scene("  let x = bg"), format!("{PALS}let X = bg\n")] {
        let got = diags(&src);
        assert_eq!(
            got.iter().map(|d| d.code.name()).collect::<Vec<_>>(),
            vec!["D-TYPE-AS-VALUE"],
            "{src}"
        );
        assert_eq!(
            got[0].remedy.as_deref(),
            Some("set its palette, bg.pal = NAME, or clear it, clear(bg)"),
            "{src}"
        );
    }
}
