//! D-PALETTE-LABEL (08 Revision 1385; review rv242 F2, leaf `UrlZ9W`):
//! a palette any of whose gbcli symbols another palette, an image or a
//! sheet's copy of a palette defines is refused at its name, as gbcli
//! would refuse it at build time (gbcli find.rs ▸ palette_collision).

use ldh_diag::{Code, Diagnostic};

fn diagnostics(src: &str) -> Vec<Diagnostic> {
    let parses = [ldh_syntax::check("t.ldh", src)];
    assert!(parses[0].errors().is_empty(), "{:?}", parses[0].errors());
    ldh_check::check(&parses).diagnostics
}

fn labels(src: &str) -> Vec<Diagnostic> {
    diagnostics(src)
        .into_iter()
        .filter(|d| d.code == Code::PaletteLabel)
        .collect()
}

const GRAYS: &str = "(white, lightgray, darkgray, black)";
const SCENE: &str = "scene Play {\n  wait 1\n}\nstart Play\n";

fn palettes(names: &[&str]) -> String {
    let mut s: String = names
        .iter()
        .map(|n| format!("palette {n} {GRAYS}\n"))
        .collect();
    s.push_str(SCENE);
    s
}

#[test]
fn two_palettes_of_one_label_name_both_and_the_symbol() {
    let src = palettes(&["x2", "x_2"]);
    let d = labels(&src);
    assert_eq!(d.len(), 1, "{d:#?}");
    assert_eq!(
        d[0].message,
        "palette x_2 would define PaletteX2 for gbcli, as palette x2 does"
    );
    // At the later palette's name, the earlier one labeled.
    assert_eq!((d[0].primary.line, d[0].primary.col), (2, 9));
    assert_eq!(d[0].secondary.len(), 1, "{:#?}", d[0]);
    assert_eq!(d[0].secondary[0].span.line, 1);
    assert!(d[0].fixes.is_empty());
}

#[test]
fn a_palettes_end_label_is_another_palettes_label() {
    let d = labels(&palettes(&["x", "x_end"]));
    assert_eq!(d.len(), 1, "{d:#?}");
    assert!(d[0].message.contains("PaletteXEnd"), "{}", d[0].message);
}

/// Each clash is reported, each once.
#[test]
fn each_clashing_palette_is_reported_once() {
    let d = labels(&palettes(&["a_b", "a__b", "ab", "a_b_"]));
    let names: Vec<&str> = d.iter().map(|d| d.message.as_str()).collect();
    assert_eq!(d.len(), 2, "{names:#?}");
    assert!(names[0].starts_with("palette a__b "), "{names:?}");
    assert!(names[1].starts_with("palette a_b_ "), "{names:?}");
}

/// A sprite named `pal_ette` is sent as `palette` (ldh-ir's `Stems`), so
/// its sheet's symbols start `Palette`, whatever the declaration order.
#[test]
fn a_palette_meets_an_images_symbol_in_either_order() {
    for src in [
        format!("sprite pal_ette 8x8 (dot)\npalette tiles_end {GRAYS}\n{SCENE}"),
        format!("palette tiles_end {GRAYS}\nsprite pal_ette 8x8 (dot)\n{SCENE}"),
    ] {
        let d = labels(&src);
        assert_eq!(d.len(), 1, "{src}\n{d:#?}");
        assert_eq!(
            d[0].message,
            "palette tiles_end would define PaletteTilesEnd for gbcli, as sprite pal_ette does"
        );
    }
}

#[test]
fn a_palette_meets_a_sheets_frames_in_the_second_wording() {
    let src = format!("sprite pal_ette 8x8 (dot)\npalette frame0 {GRAYS}\n{SCENE}");
    let d = labels(&src);
    assert_eq!(d.len(), 1, "{d:#?}");
    assert_eq!(
        d[0].message,
        "palette frame0 would define PaletteFrame0 for gbcli, as sprite pal_ette's frames do"
    );
}

/// A picture is a background, whose symbols hold `Palettes`.
#[test]
fn a_palette_meets_a_pictures_symbol() {
    let src =
        format!("picture pal_ette 8x8 from \"assets/bg/p.png\"\npalette palettes {GRAYS}\n{SCENE}");
    let d = labels(&src);
    assert_eq!(d.len(), 1, "{d:#?}");
    assert!(
        d[0].message.contains("as picture pal_ette does"),
        "{}",
        d[0].message
    );
}

/// The names gbcli keeps apart stay legal: case differs (`PaletteAB`,
/// `PaletteAb`), an image of another stem, a frame number no frame list
/// writes (`Frame01`), and a name gbcli refuses, which goes under a
/// stand-in and is W-PALETTE-NAME-BUILTIN's alone.
#[test]
fn names_of_distinct_symbols_stay_clean() {
    for src in [
        palettes(&["a_b", "ab"]),
        format!("sprite hero 8x8 (dot)\npalette tiles_end {GRAYS}\n{SCENE}"),
        format!("sprite pal_ette 8x8 (dot)\npalette frame01 {GRAYS}\n{SCENE}"),
        format!("palette Bg {GRAYS}\npalette palette_ {GRAYS}\n{SCENE}"),
    ] {
        let d = labels(&src);
        assert!(d.is_empty(), "{src}\n{d:#?}");
    }
}

/// Two palettes of one name are D-DECLARED-TWICE's, not this code's too.
#[test]
fn a_palette_declared_twice_is_not_this_code() {
    let d = diagnostics(&palettes(&["sea", "sea"]));
    assert!(d.iter().all(|d| d.code != Code::PaletteLabel), "{d:#?}");
}
