//! Review rv227's probes of the `shade` item (commit ff249201, leaf
//! D68g6C; project/2026-11-21-dmg-shade-table.md ▸ 1): where one color's
//! pins are one table, what spellings are one color, and the shape of the
//! lines `ldh build` prints ready to paste.

use ldh_diag::Diagnostic;

fn diags(files: &[&str]) -> Vec<Diagnostic> {
    let parses: Vec<ldh_syntax::Parse> = files
        .iter()
        .enumerate()
        .map(|(i, src)| {
            let p = ldh_syntax::check(&format!("f{i}.ldh"), src);
            assert!(p.errors().is_empty(), "{:?}\n{src}", p.errors());
            p
        })
        .collect();
    ldh_check::check(&parses).diagnostics
}

fn codes(files: &[&str]) -> Vec<&'static str> {
    diags(files).iter().map(|d| d.code.name()).collect()
}

/// One pin and its color used again elsewhere is one pin: only a second
/// `shade` item for the color is D-SHADE-TWICE (the goal's "two
/// mentions/uses of one pinned color must not be D-SHADE-TWICE"). The pin
/// takes `lightgray`, not the `darkgray` entry, since a pin on a shade an
/// entry already holds is W-PALETTE-COLORS-MERGE's (palette_shape.rs),
/// which no part of this claim is about.
#[test]
fn a_pinned_colors_other_uses_are_not_pinned_twice() {
    let src = "palette normal (white, #346856, darkgray, black)
shade #346856 lightgray
picture pic 8x8 from \"pic.pixels\"
scene S {
  bg.pal = normal
  wait 1
}
start S
";
    assert_eq!(codes(&[src]), Vec::<&str>::new(), "{:#?}", diags(&[src]));
}

/// A second pin of one color is D-SHADE-TWICE even in another file: the
/// table is the program's, not a file's.
#[test]
fn one_table_across_files() {
    let a = "shade #346856 darkgray\n";
    let b = "shade #346856 black\n";
    let got = diags(&[a, b]);
    assert_eq!(got.len(), 1, "{got:#?}");
    assert_eq!(got[0].code.name(), "D-SHADE-TWICE");
}

/// Colors equal after RGB555 truncation are one color, and colors that
/// differ are two: `#f8f8f8` and `#ffffff` both keep five bits of 31,
/// where `#f7f7f7` and `#ffffff` differ in the last bit kept.
#[test]
fn truncation_decides_the_identity() {
    // Each channel's top five bits: 0xf8 >> 3 == 0xff >> 3 == 31.
    assert_eq!(
        codes(&["shade #f8f8f8 black\nshade #ffffff black\n"]),
        vec!["D-SHADE-TWICE"]
    );
    // 0xf7 is 0b11110111, so its top five bits are 30, not 31.
    assert_eq!(
        codes(&["shade #f7f7f7 black\nshade #ffffff black\n"]),
        Vec::<&str>::new()
    );
}

/// Every line `ldh build` prints is ready to paste as written: two spaces
/// of indent and a `// rule` comment, at an item's start.
#[test]
fn a_listing_line_pastes_back() {
    let src = "  shade #525252 black   // stretched\ngame G { target: dmg, edition: 1 }\nscene S {\n  wait 1\n}\nstart S\n";
    assert_eq!(codes(&[src]), Vec::<&str>::new(), "{:#?}", diags(&[src]));
}
