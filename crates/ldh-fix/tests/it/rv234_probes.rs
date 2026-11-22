//! Review rv234's probes of the palette rename guard (08 Revision 1369),
//! as Ben ruled them on 2026-11-21 (session 78, leaf `vHDTxj`): the rename
//! is withheld for EVERY built-in's and reserved word's spelling, not only
//! `builtins::GLOBAL_GUARDED`'s, and a palette whose lowercase spells a
//! built-in is a warning that keeps its name (W-PALETTE-NAME-BUILTIN), not
//! an error D-PALETTE-NAME renames. The harm both halves avoid is the same:
//! `palette Bg` renamed to `bg` plants the spelling the background is read
//! by, so a later `bg.pal = bg` is a palette's member (`D-CHECKER-GAP …
//! the place bg`), and `palette Abs` renamed to `abs` plants a callable's,
//! so a later `abs(-3)` is no longer the built-in (`D-CHECKER-GAP … a call
//! of this callee`).

use ldh_diag::{Code, Severity};
use ldh_fix::FixOptions;

use crate::support::{after, file, fix_one};

fn report(text: &str) -> ldh_check::SourcesReport {
    ldh_interp::check_game(&[file("a.ldh", text)], &ldh_check::CheckOptions::default())
        .expect("the target settles")
}

/// The errors of the one-file game `text`, as code and message.
fn errors(text: &str) -> Vec<String> {
    report(text)
        .diagnostics
        .iter()
        .filter(|d| d.severity == Severity::Error)
        .map(|d| format!("{} {}", d.code.name(), d.message))
        .collect()
}

/// Whether the one-file game `text` checks with no error.
fn clean(text: &str) -> bool {
    errors(text).is_empty()
}

/// The game's diagnostics as `CODE message`.
fn codes(text: &str) -> Vec<String> {
    report(text)
        .diagnostics
        .iter()
        .map(|d| format!("{} {}", d.code.name(), d.message))
        .collect()
}

/// `palette Bg` is not renamed: `bg`, the new spelling, is the built-in the
/// background is read by, so a later `bg.pal = bg` — a legal write in a
/// game whose own palette has another name — would be read as the
/// palette's member. The kept name warns instead.
#[test]
fn a_rename_to_bg_is_withheld_as_line_is() {
    let control = "palette pal (white, lightgray, darkgray, black)\n\
                   scene Play {\n  bg.pal = pal\n  wait 1\n}\nstart Play\n";
    assert!(clean(control), "the control: {:?}", errors(control));
    let text = "palette Bg (white, lightgray, darkgray, black)\n\
                var cur: palette = Bg\n\
                scene Play {\n  cur = Bg\n  wait 1\n}\nstart Play\n";
    let r = fix_one(text, &FixOptions::default());
    let renamed = after(&r, "a.ldh").to_owned();
    assert!(
        !r.applied.iter().any(|c| c.code == Code::PaletteName),
        "Bg became bg, a built-in's spelling, and the game now reads:\n{renamed}"
    );
    assert_eq!(renamed, text, "the palette keeps its name");
    // No error at all: the name is warned of, not refused.
    assert!(clean(&renamed), "{:?}", errors(&renamed));
    assert!(
        codes(&renamed)
            .iter()
            .any(|c| c.starts_with("W-PALETTE-NAME-BUILTIN") && c.contains("the built-in bg")),
        "no warning of the built-in: {:?}",
        codes(&renamed)
    );
    // The harm the refusal avoids: hand-renamed, a later `bg.pal = bg` is
    // read as the palette's member.
    let later = renamed
        .replace("Bg", "bg")
        .replace("  cur = bg", "  bg.pal = bg\n  cur = bg");
    assert!(
        !clean(&later),
        "a later `bg.pal = bg` is read as the background:\n{later}"
    );
    assert!(
        codes(&later).iter().any(|c| c.starts_with("D-CHECKER-GAP")),
        "the palette took the background's name:\n{later}\n{:?}",
        codes(&later)
    );
}

/// A rename to a name no built-in spells is still offered and checks clean:
/// the guard is fail-closed, so it must not take this away.
#[test]
fn a_legal_rename_is_still_offered_and_checks_clean() {
    let text = "palette Red (white, lightgray, darkgray, black)\n\
                var cur: palette = Red\n\
                scene Play {\n  cur = Red\n  wait 1\n}\nstart Play\n";
    let r = fix_one(text, &FixOptions::default());
    assert!(
        r.applied.iter().any(|c| c.code == Code::PaletteName),
        "no rename: {:?}",
        r.skipped
    );
    let out = after(&r, "a.ldh").to_owned();
    assert!(clean(&out), "after:\n{out}\n{:?}", errors(&out));
}

/// `palette Abs` is not renamed to `abs`, a built-in callable's spelling:
/// a later `abs(-3)` would no longer be the built-in.
#[test]
fn a_rename_to_a_builtin_callables_spelling_is_withheld_too() {
    let control = "palette pal (white, lightgray, darkgray, black)\n\
                   scene Play {\n  let n = abs(-3)\n  wait 1\n}\nstart Play\n";
    assert!(clean(control), "the control: {:?}", errors(control));
    let text = "palette Abs (white, lightgray, darkgray, black)\n\
                var cur: palette = Abs\n\
                scene Play {\n  cur = Abs\n  wait 1\n}\nstart Play\n";
    let r = fix_one(text, &FixOptions::default());
    let renamed = after(&r, "a.ldh").to_owned();
    assert!(
        !r.applied.iter().any(|c| c.code == Code::PaletteName),
        "Abs became abs, a built-in callable's spelling, and the game now reads:\n{renamed}"
    );
    assert_eq!(renamed, text);
    assert!(clean(&renamed), "{:?}", errors(&renamed));
    // The harm the refusal avoids: hand-renamed, a later `abs(-3)` is no
    // longer the built-in.
    let later = renamed
        .replace("Abs", "abs")
        .replace("  cur = abs", "  let n = abs(-3)\n  cur = abs");
    assert!(
        !clean(&later),
        "a later `abs(-3)` is still the built-in:\n{later}"
    );
    assert!(
        codes(&later).iter().any(|c| c.starts_with("D-CHECKER-GAP")),
        "the palette took the callable's name:\n{later}\n{:?}",
        codes(&later)
    );
}

/// A reserved word's lowercase is no palette name either (`palette song`
/// is D-RESERVED-NAME), so `palette Song` keeps D-PALETTE-NAME and offers
/// no fix at all: `ldh fix` would refuse the change it introduced.
#[test]
fn a_rename_to_a_reserved_words_spelling_is_withheld() {
    let text = "palette Song (white, lightgray, darkgray, black)\n\
                var cur: palette = Song\n\
                scene Play {\n  cur = Song\n  wait 1\n}\nstart Play\n";
    let r = fix_one(text, &FixOptions::default());
    assert!(
        !r.applied.iter().any(|c| c.code == Code::PaletteName),
        "Song became song: {:?}",
        r.applied
    );
    assert_eq!(after(&r, "a.ldh"), text);
    let d = report(text)
        .diagnostics
        .into_iter()
        .find(|d| d.code == Code::PaletteName)
        .expect("D-PALETTE-NAME");
    assert!(d.fixes.is_empty(), "a fix is offered: {d:?}");
    assert!(
        d.remedy
            .as_deref()
            .is_some_and(|r| r.contains("reserved word")),
        "remedy: {:?}",
        d.remedy
    );
}
