//! ver217's verification of review rv217's findings' fixes (commit
//! 738512c7, leaf `gbAe6r`): one probe per finding, each written from the
//! finding's own reproduction and pinning the fixed behavior. Every probe
//! was shown red with the fix reverted in the worktree, then restored.

use ldh_diag::{Code, Severity};
use ldh_fix::{FixOptions, Kind, Skip};

use crate::support::{after, all, file, fix_one, vars};

fn report(text: &str) -> ldh_check::SourcesReport {
    ldh_interp::check_game(&[file("a.ldh", text)], &ldh_check::CheckOptions::default())
        .expect("the target settles")
}

/// The diagnostics of the one-file game `text`, as code and message.
fn codes(text: &str) -> Vec<String> {
    report(text)
        .diagnostics
        .iter()
        .map(|d| format!("{} {}", d.code.name(), d.message))
        .collect()
}

/// Whether the one-file game `text` checks with no error.
fn clean(text: &str) -> bool {
    !report(text)
        .diagnostics
        .iter()
        .any(|d| d.severity == Severity::Error)
}

/// `text` after `ldh fix` with no `--all`, asserting a fix of `code` was
/// made and the result checks with no error.
fn fixed(code: Code, text: &str) -> String {
    let r = fix_one(text, &FixOptions::default());
    assert!(
        r.applied.iter().any(|c| c.code == code),
        "no {} fix: applied {:?} skipped {:?}\n{:?}",
        code.name(),
        r.applied,
        r.skipped,
        codes(text)
    );
    let out = after(&r, "a.ldh").to_owned();
    assert!(clean(&out), "after:\n{out}\n{:?}", codes(&out));
    out
}

// ---- F1: a palette's rename captured by a word of the new spelling --------
//
// The rename is offered only when no word of the game is spelled like the
// lowercased name (08 Revision 1351), so a local, a parameter or a member
// cannot capture a renamed use.

const RED: &str = "palette Red (white, lightgray, darkgray, black)\n";
const BLUE: &str = "palette blue (black, darkgray, lightgray, white)\n";

/// A local `red` in the scene: were `Red` renamed, `cur = red` would read
/// the local, which holds `blue`, and the game would run differently.
///
/// The program with `palette Red` is itself an error (D-PALETTE-NAME), so
/// it cannot run; the run is taken of the same game with the palette's
/// name made legal, once renaming the local away (the meaning) and once
/// leaving it (the rename's harm).
#[test]
fn f1_a_local_of_the_new_name_takes_the_rename_and_left_alone_it_keeps_the_run() {
    let text = format!(
        "{RED}{BLUE}var cur: palette = Red\nvar n: u8 = 0\nscene Play {{\n  let red = blue\n  cur = Red\n  if cur == blue {{ n = 1 }}\n  wait 2\n}}\nstart Play\n"
    );
    let r = fix_one(&text, &FixOptions::default());
    assert!(
        r.applied.iter().all(|c| c.code != Code::PaletteName),
        "a rename would read the local: {:?}",
        r.applied
    );
    assert_eq!(after(&r, "a.ldh"), text, "the game is left as it was");
    // The meaning: `cur` holds Red, which is not blue.
    let meant = text
        .replace("Red", "red")
        .replace("let red = blue", "let other = blue");
    assert_eq!(vars(&meant, 3).unwrap()["n"], 0, "{meant}");
    // The harm the refusal avoids: `cur = red` reads the local, `blue`.
    let renamed = text.replace("Red", "red");
    assert_eq!(vars(&renamed, 3).unwrap()["n"], 1, "{renamed}");
}

/// A parameter `red` of the proc that sets the palette.
#[test]
fn f1_a_parameter_of_the_new_name_blocks_it_too() {
    let text = format!(
        "{RED}{BLUE}var cur: palette = Red\nvar n: u8 = 0\nproc paint(red: palette) {{\n  cur = Red\n  if cur == blue {{ n = 1 }}\n}}\nscene Play {{\n  paint(blue)\n  wait 2\n}}\nstart Play\n"
    );
    let r = fix_one(&text, &FixOptions::default());
    assert!(
        r.applied.iter().all(|c| c.code != Code::PaletteName),
        "a rename would read the parameter: {:?}",
        r.applied
    );
    assert_eq!(after(&r, "a.ldh"), text);
    let meant = text
        .replace("Red", "red")
        .replace("paint(red: palette)", "paint(other: palette)");
    assert_eq!(vars(&meant, 3).unwrap()["n"], 0, "{meant}");
    let renamed = text.replace("Red", "red");
    assert_eq!(vars(&renamed, 3).unwrap()["n"], 1, "{renamed}");
}

/// A member of that spelling blocks the rename, and with no such word the
/// rename is made and the game runs as it did.
#[test]
fn f1_a_member_of_the_new_name_blocks_it_and_a_free_name_still_renames() {
    let member = format!(
        "{RED}var cur: palette = Red\nactor Ball 8x8 {{ red: u8 = 0 }}\nscene Play {{\n  cur = Red\n  wait 1\n}}\nstart Play\n"
    );
    let r = fix_one(&member, &FixOptions::default());
    assert!(
        r.applied.iter().all(|c| c.code != Code::PaletteName),
        "a rename would reach a member's spelling: {:?}",
        r.applied
    );
    assert_eq!(after(&r, "a.ldh"), member);

    let free = format!(
        "{RED}var cur: palette = Red\nvar n: u8 = 0\nscene Play {{\n  cur = Red\n  if cur == Red {{ n = 1 }}\n  wait 1\n}}\nstart Play\n"
    );
    let out = fixed(Code::PaletteName, &free);
    assert_eq!(out, free.replace("Red", "red"));
    assert_eq!(
        vars(&out, 2).unwrap()["n"],
        1,
        "cur still holds the palette it names: {out}"
    );
}

/// A name whose lowercase is a keyword is withheld by the reserved-word
/// guard, and one whose lowercase is a built-in's spelling by the
/// built-in guard: neither reaches the re-check.
#[test]
fn f1_a_new_name_that_is_a_keyword_or_a_used_builtin_is_not_renamed() {
    let keyword = "palette Let (white, lightgray, darkgray, black)\nvar cur: palette = Let\nscene Play {\n  cur = Let\n  wait 1\n}\nstart Play\n";
    let r = fix_one(keyword, &FixOptions::default());
    assert!(
        r.applied.iter().all(|c| c.code != Code::PaletteName),
        "Let became let: {:?}",
        r.applied
    );
    assert_eq!(after(&r, "a.ldh"), keyword);

    let builtin = "palette Line (white, lightgray, darkgray, black)\nvar cur: palette = Line\nvar m: u8 = 0\nscene Play {\n  m = line\n  cur = Line\n  wait 1\n}\nstart Play\n";
    let r = fix_one(builtin, &FixOptions::default());
    assert!(
        r.applied.iter().all(|c| c.code != Code::PaletteName),
        "Line became line, which the game reads as a scanline: {:?}",
        r.applied
    );
    assert_eq!(after(&r, "a.ldh"), builtin);
}

/// A word spelled like the new name in another file of the game blocks it
/// too: the guard reads every file.
#[test]
fn f1_a_word_in_another_file_blocks_the_rename() {
    let a = "palette Red (white, lightgray, darkgray, black)\nvar cur: palette = Red\nscene Play {\n  cur = Red\n  wait 1\n}\nstart Play\n";
    let b = "var red: u8 = 0\n";
    let r = ldh_fix::fix(
        &[file("a.ldh", a), file("b.ldh", b)],
        &FixOptions::default(),
    )
    .expect("the target settles");
    assert!(
        r.applied.iter().all(|c| c.code != Code::PaletteName),
        "the other file's word did not block it: {:?}",
        r.applied
    );
    assert_eq!(after(&r, "a.ldh"), a);
}

/// F1's guard reads the words the game has; a built-in's spelling it does
/// not have yet is still a name a later read would take as the palette.
/// `line` is the scanline a raster band reads (`line` outside a band is
/// D-UNKNOWN-NAME, and a palette of that name is no D-SHADOWS-BUILTIN), so
/// `palette Line` renamed to `line` would take a band's `line` read as the
/// palette: the rename is refused. Since Ben's ruling of 2026-11-21 (session
/// 78, leaf `vHDTxj`) the palette keeps its name as W-PALETTE-NAME-BUILTIN
/// and the program compiles, where this probe first pinned D-PALETTE-NAME's
/// remedy alone. Two builds apart: the game as written, and the same game
/// with a band added later to the hand-renamed copy, which no longer checks
/// (review ver217; leaf `iPZ1Se`).
#[test]
fn f1_a_new_name_that_is_a_builtins_spelling_is_not_renamed() {
    let text = "palette Line (white, lightgray, darkgray, black)\nvar cur: palette = Line\nscene Play {\n  cur = Line\n  wait 1\n}\nstart Play\n";
    let r = fix_one(text, &FixOptions::default());
    assert!(
        r.applied.iter().all(|c| c.code != Code::PaletteName),
        "Line became line, a built-in's spelling: {:?}",
        r.applied
    );
    assert_eq!(after(&r, "a.ldh"), text, "the game is left as it was");
    // The name is warned of, not refused: no error, and the warning names
    // the read it takes.
    let checked = report(text);
    assert!(
        checked
            .diagnostics
            .iter()
            .all(|d| d.severity == Severity::Warning),
        "{:?}",
        checked.diagnostics
    );
    let w = checked
        .diagnostics
        .iter()
        .find(|d| d.code == Code::PaletteNameBuiltin)
        .expect("W-PALETTE-NAME-BUILTIN");
    assert!(w.fixes.is_empty(), "a fix is offered: {w:?}");
    assert!(
        w.message.contains("the built-in line"),
        "message: {:?}",
        w.message
    );
    // The harm the refusal avoids: the rename applied, then a band added
    // that reads `line`, is a palette in the index.
    let renamed = format!(
        "{}var xs: u8[4] = [0, 1, 2, 3]\nraster road scroll.x {{\n  lines 16..32: xs[line]\n}}\n",
        text.replace("Line", "line").replace(
            "scene Play {\n  cur = line",
            "scene Play {\n  raster road\n  cur = line"
        )
    );
    assert!(
        codes(&renamed)
            .iter()
            .any(|c| c.starts_with("D-TYPE-MISMATCH") && c.contains("palette (line)")),
        "a band's line read is the palette: {:?}",
        codes(&renamed)
    );
}

// ---- F2: the widening casts the whole narrow operand -----------------------
// `a * 2` is a u8 product; casting `a` inside it would widen the product
// too (rulings ▸ Hundred-twenty-sixth round 4; 08 Revision 1350).

const MIXED: &str = "var r: u16 = 0\nvar a: u8 = 200\nvar b: u16 = 1\nscene Play {\n  r = a * 2 + b\n  wait 1\n}\nstart Play\n";

/// The default fix writes `((a * 2) as u16) + b`, so the u8 product still
/// overflows; the old leaf cast, `(a as u16) * 2 + b`, would run to 401.
#[test]
fn f2_the_default_fix_casts_the_whole_operand_and_keeps_the_u8_overflow() {
    let out = fixed(Code::MixedTypes, MIXED);
    assert_eq!(out, MIXED.replace("a * 2 + b", "((a * 2) as u16) + b"));
    assert!(vars(MIXED, 2).is_err(), "a u8 200 * 2 stops the run");
    assert!(vars(&out, 2).is_err(), "the fix keeps the overflow: {out}");
    let leaf = MIXED.replace("a * 2 + b", "(a as u16) * 2 + b");
    assert_eq!(vars(&leaf, 2).unwrap()["r"], 401, "the harm: {leaf}");
}

/// The leaf cast is a suggestion (`--all` only), and `--all` keeps the
/// whole cast: the suggestion overlaps it and is skipped.
#[test]
fn f2_the_leaf_cast_is_a_suggestion_and_all_keeps_the_whole_fix() {
    let r = fix_one(MIXED, &FixOptions::default());
    assert_eq!(r.suggestions_left, 1, "{r:?}");
    assert!(
        r.applied
            .iter()
            .any(|c| c.code == Code::MixedTypes && c.kind == Kind::Fix),
        "{:?}",
        r.applied
    );
    assert!(
        r.applied
            .iter()
            .all(|c| !(c.code == Code::MixedTypes && c.kind == Kind::Suggestion)),
        "a suggestion was applied without --all: {:?}",
        r.applied
    );

    let r = fix_one(MIXED, &all());
    let out = after(&r, "a.ldh");
    assert_eq!(out, MIXED.replace("a * 2 + b", "((a * 2) as u16) + b"));
    assert!(
        vars(out, 2).is_err(),
        "the whole cast still overflows: {out}"
    );
    assert!(
        r.skipped.iter().any(|s| s.change.code == Code::MixedTypes
            && s.change.kind == Kind::Suggestion
            && matches!(
                s.why,
                Skip::Overlaps {
                    code: Code::MixedTypes,
                    ..
                }
            )),
        "the suggestion does not overlap the fix: {:?}",
        r.skipped
    );
}

const MAXED: &str = "var r: u32 = 0\nvar a: u8 = 200\nvar b: u16 = 1\nvar c: u32 = 1\nscene Play {\n  r = max(a * 2, b, c)\n  wait 1\n}\nstart Play\n";

/// A `max` argument is cast whole too (08 Revision 1350 names it), and the
/// whole cast keeps the u8 product's overflow.
#[test]
fn f2_a_max_argument_is_cast_whole_and_keeps_its_overflow() {
    let out = fixed(Code::MixedTypes, MAXED);
    assert_eq!(
        out,
        MAXED.replace("max(a * 2, b, c)", "max(((a * 2) as u32), (b as u32), c)")
    );
    assert!(
        vars(&out, 2).is_err(),
        "a * 2 still multiplies in u8: {out}"
    );
    let leaf = MAXED.replace("max(a * 2, b, c)", "max((a as u32) * 2, (b as u32), c)");
    assert_eq!(vars(&leaf, 2).unwrap()["r"], 400, "the harm: {leaf}");
    // Under `--all` the suggestion overlaps the whole fix and is skipped.
    let r = fix_one(MAXED, &all());
    assert_eq!(
        after(&r, "a.ldh"),
        MAXED.replace("max(a * 2, b, c)", "max(((a * 2) as u32), (b as u32), c)")
    );
}

/// A widening that casts a whole operand's leaves and the operand alike
/// (`total + points`) offers the fix once, with no suggestion beside it.
#[test]
fn f2_a_plain_widening_offers_no_suggestion() {
    let text = "var r: u16 = 0\nproc take(p: u8) {\n  r = r + p\n}\nscene Play {\n  take(2)\n  wait 1\n}\nstart Play\n";
    let r = fix_one(text, &FixOptions::default());
    assert_eq!(r.suggestions_left, 0, "{r:?}");
    assert!(r.applied.iter().all(|c| c.kind == Kind::Fix));
    assert_eq!(after(&r, "a.ldh"), text.replace("r + p", "r + (p as u16)"));
}

// ---- F3: a CRLF file stays CRLF through the unwrap ------------------------

const UNWRAP: &str = "actor Ball 8x8 { vx: i8 = 0 }\nproc push(b: Ball) {\n  if b != none {\n    b.vx = 1\n    b.vx = 2\n  }\n}\n";

/// The last deletion of a multi-line unwrap ran to the closing line's
/// newline, taking its `\r`: the kept line ended in a bare `\n`. Now the
/// fixed CRLF file is the fixed LF file with every `\n` a `\r\n`.
#[test]
fn f3_an_unwrap_keeps_a_crlf_file_byte_for_byte() {
    let crlf = UNWRAP.replace('\n', "\r\n");
    let out = fixed(Code::NeverNone, &crlf);
    let lf = fixed(Code::NeverNone, UNWRAP);
    assert_eq!(out, lf.replace('\n', "\r\n"), "{out:?}");
    assert_eq!(
        out.matches('\n').count(),
        out.matches("\r\n").count(),
        "a lone \\n: {out:?}"
    );
    assert_eq!(
        out.matches('\r').count(),
        out.matches("\r\n").count(),
        "a lone \\r: {out:?}"
    );
}

// ---- F4: reordered fields and handlers keep their own comments ------------

#[test]
fn f4_a_moved_field_takes_its_comment_and_leaves_the_handlers() {
    let text = "var n: u8 = 0\nactor Ball 8x8 {\n  vx: i8 = 0\n  // the A handler\n  on press a {\n    n = 1\n  }\n  // hit points\n  hp: u8 = 3\n  loop { yield }\n}\nscene Play {\n  spawn Ball()\n  wait 2\n}\nstart Play\n";
    let out = fixed(Code::Order, text);
    assert_eq!(
        out,
        "var n: u8 = 0\nactor Ball 8x8 {\n  vx: i8 = 0\n  // hit points\n  hp: u8 = 3\n  // the A handler\n  on press a {\n    n = 1\n  }\n  loop { yield }\n}\nscene Play {\n  spawn Ball()\n  wait 2\n}\nstart Play\n"
    );
    assert_eq!(out.matches("// hit points").count(), 1, "{out}");
    assert_eq!(out.matches("// the A handler").count(), 1, "{out}");

    // A comment over two lines travels whole.
    let two = "actor Ball 8x8 {\n  vx: i8 = 0\n  // the A handler\n  on press a {\n    hp = 2\n  }\n  // hit points\n  // and armor\n  hp: u8 = 3\n  loop { yield }\n}\nscene Play {\n  spawn Ball()\n  loop { yield }\n}\n";
    let out = fixed(Code::Order, two);
    assert_eq!(
        out,
        "actor Ball 8x8 {\n  vx: i8 = 0\n  // hit points\n  // and armor\n  hp: u8 = 3\n  // the A handler\n  on press a {\n    hp = 2\n  }\n  loop { yield }\n}\nscene Play {\n  spawn Ball()\n  loop { yield }\n}\n"
    );
}

// ---- F5: a deletion takes its trailing comment and its `;` ----------------

#[test]
fn f5_a_deletion_takes_its_trailing_comment_and_separator() {
    let text = "var n: u8 = 0\nproc f() {\n  n = 5\n  return\n  n = 1 // note\n}\nproc g() {\n  if n == 5 { return; n = 2 }\n}\nscene Play {\n  f()\n  g()\n  wait 1\n}\nstart Play\n";
    let out = fixed(Code::Unreachable, text);
    assert_eq!(
        out,
        "var n: u8 = 0\nproc f() {\n  n = 5\n  return\n}\nproc g() {\n  if n == 5 { return }\n}\nscene Play {\n  f()\n  g()\n  wait 1\n}\nstart Play\n"
    );
    assert!(!out.contains("note"), "the comment stayed: {out}");
    assert!(!out.contains("return;"), "the separator stayed: {out}");
    assert_eq!(vars(&out, 2).unwrap(), vars(text, 2).unwrap(), "{out}");
}
