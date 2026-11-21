//! The `shade` item's pins ([question 993](../../../project/design/11-answered-questions.md);
//! project/2026-11-21-dmg-shade-table.md ▸ 1): a color pinned twice after
//! RGB555 truncation (09 ▸ Authoring forms: one color in RGB555) is
//! D-SHADE-TWICE at each later pin, naming the first, whatever shades they
//! name; a shade that is not one of the four grays is refused as a palette
//! color is (palette_colors.rs), D-UNKNOWN-NAME with the nearest gray or
//! D-TYPE-MISMATCH naming what the word declares; a pinned color no image
//! or palette uses draws nothing. The typed AST carries each pin as
//! `AssetData::ShadePin`, its color's bytes as written.

use ldh_diag::Diagnostic;
use ldh_ir::ast::{AssetData, AssetKind};

use super::core_elab_stmts::typed;

fn diags(src: &str) -> Vec<Diagnostic> {
    let parses = [ldh_syntax::check("t.ldh", src)];
    assert!(
        parses[0].errors().is_empty(),
        "{:?}\n{src}",
        parses[0].errors()
    );
    ldh_check::check(&parses).diagnostics
}

/// Each as `line:col-end CODE message | remedy`, `end` the column past
/// the span on its line.
fn shown(src: &str) -> Vec<String> {
    diags(src)
        .iter()
        .map(|d| {
            format!(
                "{}:{}-{} {} {} | {}",
                d.primary.line,
                d.primary.col,
                d.primary.col as usize + (d.primary.end - d.primary.start),
                d.code.name(),
                d.message,
                d.remedy.as_deref().unwrap_or("")
            )
        })
        .collect()
}

const TWICE: &str = "delete one of the two pins; a color keeps one shade";
const GRAY: &str = "write white, lightgray, darkgray or black";

#[test]
fn a_color_pinned_twice_is_refused_at_the_second_pin() {
    let src = "shade #346856 darkgray\nshade #f80 lightgray\nshade #346856 darkgray\n";
    assert_eq!(
        shown(src),
        vec![format!(
            "3:7-14 D-SHADE-TWICE #346856 is pinned twice; the first pin is at :1 | {TWICE}"
        )],
        "{src}"
    );
}

#[test]
fn spellings_equal_in_rgb555_are_one_color() {
    let src = "shade #f80 lightgray\nshade #ff8800 darkgray\n";
    assert_eq!(
        shown(src),
        vec![format!(
            "2:7-14 D-SHADE-TWICE #ff8800 is #f80 in RGB555, which keeps each channel's top 5 bits, so it is pinned twice; the first pin is at :1 | {TWICE}"
        )],
        "{src}"
    );
}

#[test]
fn pinned_twice_to_the_same_shade_is_still_twice() {
    let src = "shade #f80 lightgray\nshade #f80 lightgray\n";
    assert_eq!(
        shown(src),
        vec![format!(
            "2:7-11 D-SHADE-TWICE #f80 is pinned twice; the first pin is at :1 | {TWICE}"
        )],
        "{src}"
    );
}

#[test]
fn a_third_pin_names_the_first_again() {
    let src = "shade #f80 lightgray\nshade #f80 darkgray\nshade #f80 black\n";
    assert_eq!(
        shown(src),
        vec![
            format!("2:7-11 D-SHADE-TWICE #f80 is pinned twice; the first pin is at :1 | {TWICE}"),
            format!("3:7-11 D-SHADE-TWICE #f80 is pinned twice; the first pin is at :1 | {TWICE}"),
        ],
        "{src}"
    );
}

#[test]
fn an_unknown_shade_is_refused_as_a_palette_color_is() {
    let src = "shade #f80 lightgrey\n";
    assert_eq!(
        shown(src),
        vec![format!(
            "1:12-21 D-UNKNOWN-NAME lightgrey is not declared; nearest: lightgray | {GRAY}"
        )],
        "{src}"
    );
    // Nothing near: the bare wording.
    assert_eq!(
        shown("shade #f80 crimson\n"),
        vec![format!(
            "1:12-19 D-UNKNOWN-NAME crimson is not declared | {GRAY}"
        )],
    );
}

#[test]
fn a_name_the_program_declares_as_the_shade_is_a_type_mismatch() {
    let src = "enum Mood { calm }\nshade #f80 Mood\n";
    assert_eq!(
        shown(src),
        vec![format!(
            "2:12-16 D-TYPE-MISMATCH expected a gray in shade #f80, found enum (Mood) | {GRAY}"
        )],
        "{src}"
    );
    assert_eq!(
        shown("shade #f80 ticks\n"),
        vec![format!(
            "1:12-17 D-TYPE-MISMATCH expected a gray in shade #f80, found u32 (ticks) | {GRAY}"
        )],
    );
}

#[test]
fn a_pinned_color_nothing_uses_draws_nothing() {
    let src = "shade #346856 darkgray\nshade #f80 lightgray\n";
    assert_eq!(shown(src), Vec::<String>::new(), "{src}");
    let parses = [ldh_syntax::check("t.ldh", src)];
    assert!(ldh_check::check(&parses).typed.runnable(), "{src}");
}

/// What must still work: palettes beside pins, and their own diagnostics.
#[test]
fn pins_sit_beside_palettes_without_disturbing_them() {
    let clean = "palette normal (white, lightgray, darkgray, black)\nshade #346856 darkgray\nscene Play {\n  bg.pal = normal\n  wait 1\n}\nstart Play\n";
    assert_eq!(shown(clean), Vec::<String>::new(), "{clean}");
    // A palette's own refusal (08 Revision 1330) still fires beside a pin.
    let three = "palette three (white, lightgray, darkgray)\nshade #f80 lightgray\n";
    assert_eq!(
        shown(three),
        vec![
            "1:15-43 D-PALETTE-COLORS palette three: a palette has 4 colors, not 3 | write 4 colors, each white, lightgray, darkgray, black or a hex color such as #f00 or #ff0000".to_owned(),
        ],
        "{three}"
    );
    // The twice-pin is a CST pass's own, so it is reported beside another
    // error, not swallowed by it.
    let both =
        "palette three (white, lightgray, darkgray)\nshade #f80 lightgray\nshade #f80 black\n";
    assert_eq!(
        shown(both),
        vec![
            "1:15-43 D-PALETTE-COLORS palette three: a palette has 4 colors, not 3 | write 4 colors, each white, lightgray, darkgray, black or a hex color such as #f00 or #ff0000".to_owned(),
            format!("3:7-11 D-SHADE-TWICE #f80 is pinned twice; the first pin is at :2 | {TWICE}"),
        ],
        "{both}"
    );
}

/// The word stays a name everywhere but an item's start, at the checker's
/// level too: a `shade` declared and read is no keyword.
#[test]
fn the_word_stays_a_name_the_checker_reads() {
    let src = "var shade: u8 = 3\nscene Play {\n  shade = shade + 1\n  wait 1\n}\nstart Play\n";
    assert_eq!(shown(src), Vec::<String>::new(), "{src}");
    let parses = [ldh_syntax::check("t.ldh", src)];
    assert!(ldh_check::check(&parses).typed.runnable(), "{src}");
}

/// The item is the pin, as a palette's item is the palette.
#[test]
fn the_item_is_the_pin() {
    let got = diags("shade #f80 lightgray\nshade #f80 black\n");
    assert_eq!(got.len(), 1, "{got:#?}");
    assert_eq!(got[0].item.as_deref(), Some("shade #f80"), "{got:#?}");
}

/// The accepted program's typed asset named `name`.
#[track_caller]
fn asset(src: &str, name: &str) -> ldh_ir::ast::AssetDecl {
    let files = [ldh_syntax::check("t.ldh", src)];
    assert!(files[0].errors().is_empty(), "{:?}", files[0].errors());
    let checked = ldh_check::check(&files);
    assert!(checked.diagnostics.is_empty(), "{:?}", checked.diagnostics);
    let typed = checked.runnable().expect("a typed AST");
    typed
        .assets
        .iter()
        .find(|a| a.name == name)
        .cloned()
        .unwrap_or_else(|| panic!("no asset {name}"))
}

#[test]
fn the_typed_ast_carries_each_pin() {
    let src = "palette normal (white, lightgray, darkgray, black)\nshade #346856 darkgray\nshade #f80 lightgray\n";
    let moss = asset(src, "#346856");
    assert_eq!(moss.kind, AssetKind::Shade);
    assert_eq!(
        moss.data,
        AssetData::ShadePin {
            color: [0x34, 0x68, 0x56],
            shade: 2,
        }
    );
    let orange = asset(src, "#f80");
    assert_eq!(orange.kind, AssetKind::Shade);
    assert_eq!(
        orange.data,
        AssetData::ShadePin {
            // `#rgb` doubles each digit, as a palette color's does.
            color: [0xff, 0x88, 0x00],
            shade: 1,
        }
    );
    // The named palette is untouched beside them.
    let normal = asset(src, "normal");
    assert_eq!(normal.kind, AssetKind::Palette);
}

#[test]
fn the_printed_typed_ast_shows_each_pin() {
    let t = typed("shade #346856 darkgray\nshade #f80 lightgray\n");
    let wants = [
        "shade #346856",
        "pins #346856 to darkgray",
        "shade #f80",
        "pins #ff8800 to lightgray",
    ];
    for want in wants {
        assert!(t.contains(want), "wanted {want:?} in:\n{t}");
    }
}

#[test]
fn a_pin_whose_shade_is_refused_carries_no_declaration() {
    let src = "shade #f80 crimson\n";
    let files = [ldh_syntax::check("t.ldh", src)];
    let checked = ldh_check::check(&files);
    assert_eq!(shown(src).len(), 1, "{src}");
    // Nothing of it reaches the typed AST: a refused program's tree is
    // never run, and no half-read pin is carried.
    assert!(
        checked.typed.assets.iter().all(|a| a.name != "#f80"),
        "{src}: {:#?}",
        checked.typed.assets
    );
}

#[test]
fn a_malformed_pin_gives_only_its_syntax_error() {
    let src = "shade #1234 darkgray\n";
    let parses = [ldh_syntax::check("t.ldh", src)];
    assert_eq!(parses[0].errors().len(), 1, "{src}");
    let checked = ldh_check::check(&parses);
    assert!(
        checked.diagnostics.is_empty(),
        "{src}: {:#?}",
        checked.diagnostics
    );
}
