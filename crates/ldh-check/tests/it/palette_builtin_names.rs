//! W-PALETTE-NAME-BUILTIN (08; Ben's ruling of 2026-11-21, session 78,
//! leaf `vHDTxj`, closing review rv234 F2 and leaf `ofSWY5`): a palette
//! whose name, or whose lowercase, spells a built-in keeps its name,
//! warns, and the program compiles — `palette bg` and `palette Bg` alike,
//! and a hand-written `palette line`. The warning never hides a later
//! read's own refusal: a raster band's `line` after `palette line` is
//! still D-TYPE-MISMATCH, the palette in the index.
//!
//! D-PALETTE-NAME keeps its own error and rename where the lowercased name
//! is no built-in's and no reserved word's spelling: `Red` → `red` is a
//! fix, `dmg` keeps its remedy, and `Song` (whose lowercase `song` no
//! palette may be declared with) offers none.

use ldh_diag::{Code, Diagnostic, Severity};

const BUILTIN: &str = "W-PALETTE-NAME-BUILTIN";
const REMEDY: &str = "rename it to a name that is no built-in";

fn report(src: &str) -> (Vec<Diagnostic>, bool) {
    let parses = [ldh_syntax::check("t.ldh", src)];
    assert!(
        parses[0].errors().is_empty(),
        "{:?}\n{src}",
        parses[0].errors()
    );
    let checked = ldh_check::check(&parses);
    let accepted = checked.runnable().is_some();
    (checked.diagnostics, accepted)
}

fn named<'a>(diags: &'a [Diagnostic], name: &str) -> Vec<&'a Diagnostic> {
    diags.iter().filter(|d| d.code.name() == name).collect()
}

fn builtin_warnings(diags: &[Diagnostic]) -> Vec<&Diagnostic> {
    named(diags, BUILTIN)
}

fn game(palette: &str) -> String {
    format!(
        "palette {palette} (white, lightgray, darkgray, black)\nscene Play {{\n  wait 1\n}}\nstart Play\n"
    )
}

/// Every built-in a later read takes, one from each list `builtins.rs`
/// keeps: `camera`, `held`, `pressed`, `released`, `it`, `line`, `ticks`
/// and `loading` (the global-guarded), the values `value()` names (`bg`,
/// `screen`, `oam`, `fixed`, `tear`, `lag`, `self`), the callables
/// (`abs`, `center`, `save`, `fade`, `min`) and a test observable
/// (`show_at`). `none` is here too, though its declaration is also
/// D-RESERVED-NAME: that case is below, where the parse refuses it.
#[test]
fn a_palette_whose_lowercase_is_a_builtin_warns_and_compiles() {
    let names = [
        "camera", "held", "pressed", "released", "it", "line", "ticks", "loading", "bg", "screen",
        "oam", "fixed", "tear", "lag", "self", "abs", "center", "save", "fade", "min", "show_at",
    ];
    for name in names {
        let (diags, accepted) = report(&game(name));
        assert!(accepted, "palette {name} is refused:\n{diags:#?}");
        assert_eq!(diags.len(), 1, "palette {name}:\n{diags:#?}");
        let w = &diags[0];
        assert_eq!(w.code.name(), BUILTIN, "palette {name}");
        assert_eq!(w.severity, Severity::Warning, "palette {name}");
        // The message speaks of the declaration alone: a later read of the
        // spelling is the read's own business, and for every one of these
        // names but `line` (where the name is the built-in's spelling) a
        // later lowercase read is the built-in, not the palette (rv240 F2).
        assert_eq!(
            w.message,
            format!("palette {name} spells the built-in {name}")
        );
        assert_eq!(w.remedy.as_deref(), Some(REMEDY), "palette {name}");
        assert!(w.fixes.is_empty(), "palette {name} offers a fix");
        assert_eq!((w.primary.line, w.primary.col), (1, 9), "palette {name}");
    }
}

/// `palette Bg`: gbcli refuses the uppercase name, so D-PALETTE-NAME used
/// to refuse it and rename it to `bg` — a built-in's spelling. It keeps
/// its name and compiles. The warning says the name spells the built-in
/// and claims no later read: `Bg` keeps its case, so `bg` is still the
/// background (review rv240 F2).
#[test]
fn an_uppercase_builtin_name_warns_keeps_its_name_and_compiles() {
    let src = "palette Bg (white, lightgray, darkgray, black)\n\
               var cur: palette = Bg\n\
               scene Play {\n  cur = Bg\n  wait 1\n}\n\
               start Play\n";
    let (diags, accepted) = report(src);
    assert!(accepted, "palette Bg is refused:\n{diags:#?}");
    assert_eq!(diags.len(), 1, "{diags:#?}");
    let w = &diags[0];
    assert_eq!(w.code.name(), BUILTIN);
    assert_eq!(w.message, "palette Bg spells the built-in bg");
    assert_eq!(w.remedy.as_deref(), Some(REMEDY));
    assert!(w.fixes.is_empty(), "a rename is offered: {w:#?}");
    // And no D-PALETTE-NAME stands beside it: the name is kept.
    assert!(named(&diags, "D-PALETTE-NAME").is_empty(), "{diags:#?}");
}

/// `palette None`: `none` is reserved and a built-in value, so the
/// capitalized spelling warns as `Bg` does.
#[test]
fn a_reserved_and_builtin_spelling_warns_when_capitalized() {
    let (diags, accepted) = report(&game("None"));
    assert!(accepted, "{diags:#?}");
    let w = builtin_warnings(&diags);
    assert_eq!(w.len(), 1, "{diags:#?}");
    assert_eq!(w[0].message, "palette None spells the built-in none");
}

/// `palette none`: the parser reports D-RESERVED-NAME at the name, and the
/// declaration pass still reaches the palette and warns — the skip this
/// test replaces said only the capitalized spelling does, which is false.
/// The warning claims no later read, which is right here: `none` is
/// reserved, so a later `none` is the built-in's, never the palette's.
#[test]
fn a_reserved_builtin_spelling_reaches_the_warning_beside_the_parsers_error() {
    let src = game("none");
    let parses = [ldh_syntax::check("t.ldh", &src)];
    assert!(
        !parses[0].errors().is_empty(),
        "the reserved name parsed:\n{src}"
    );
    let diags = ldh_check::check(&parses).diagnostics;
    let w = builtin_warnings(&diags);
    assert_eq!(w.len(), 1, "{diags:#?}");
    assert_eq!(w[0].message, "palette none spells the built-in none");
}

/// A hand-written `palette line` checks clean today; it now warns, and a
/// raster band's `line` is still the use site's D-TYPE-MISMATCH. The
/// warning is the declaration's, beside the read's own error, and says only
/// that the name spells the built-in (rv240 F2).
#[test]
fn a_hand_written_line_warns_and_a_bands_line_is_still_the_use_sites_error() {
    let src = "palette line (white, lightgray, darkgray, black)\n\
               var xs: u8[4] = [0, 1, 2, 3]\n\
               raster road scroll.x {\n  lines 16..32: xs[line]\n}\n\
               scene Play {\n  wait 1\n}\n\
               start Play\n";
    let (diags, accepted) = report(src);
    assert!(!accepted, "the band's read is refused:\n{diags:#?}");
    let w = builtin_warnings(&diags);
    assert_eq!(w.len(), 1, "{diags:#?}");
    assert_eq!(w[0].message, "palette line spells the built-in line");
    assert!(
        diags
            .iter()
            .any(|d| d.code == Code::TypeMismatch && d.message.contains("found palette (line)")),
        "the use site's error is gone:\n{diags:#?}"
    );
}

/// D-PALETTE-NAME keeps its error and its rename where the lowercased
/// name is free: `Red` → `red` at the declaration and each use.
#[test]
fn a_free_lowercase_is_still_an_error_with_its_rename() {
    let src = "palette Red (white, lightgray, darkgray, black)\n\
               var cur: palette = Red\n\
               scene Play {\n  cur = Red\n  wait 1\n}\n\
               start Play\n";
    let (diags, accepted) = report(src);
    assert!(!accepted, "{diags:#?}");
    let errors = named(&diags, "D-PALETTE-NAME");
    assert_eq!(errors.len(), 1, "{diags:#?}");
    assert_eq!(errors[0].severity, Severity::Error);
    assert_eq!(errors[0].remedy.as_deref(), Some("rename it red"));
    assert_eq!(errors[0].fixes.len(), 3, "the declaration and two uses");
    assert!(builtin_warnings(&diags).is_empty(), "{diags:#?}");
}

/// `dmg` keeps D-PALETTE-NAME and its own remedy, with no fix.
#[test]
fn dmg_keeps_its_own_remedy() {
    for name in ["dmg", "Dmg"] {
        let (diags, accepted) = report(&game(name));
        assert!(!accepted, "{diags:#?}");
        let errors = named(&diags, "D-PALETTE-NAME");
        assert_eq!(errors.len(), 1, "palette {name}:\n{diags:#?}");
        assert_eq!(
            errors[0].remedy.as_deref(),
            Some("rename it: dmg names the DMG's own grays")
        );
        assert!(errors[0].fixes.is_empty(), "palette {name} offers a fix");
        assert!(builtin_warnings(&diags).is_empty(), "{diags:#?}");
    }
}

/// A reserved word's lowercase is no palette name either (`palette song`
/// is D-RESERVED-NAME), so the rename to it would introduce a refusal:
/// D-PALETTE-NAME stays an error, with no fix.
#[test]
fn a_reserved_words_lowercase_is_an_error_with_no_fix() {
    let (diags, accepted) = report(&game("Song"));
    assert!(!accepted, "{diags:#?}");
    let errors = named(&diags, "D-PALETTE-NAME");
    assert_eq!(errors.len(), 1, "{diags:#?}");
    assert!(
        errors[0].fixes.is_empty(),
        "a rename is offered: {diags:#?}"
    );
    assert!(
        errors[0]
            .remedy
            .as_deref()
            .is_some_and(|r| r.contains("reserved word")),
        "remedy: {:?}",
        errors[0].remedy
    );
}
