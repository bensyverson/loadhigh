//! Fonts (`.yaff`), read by gbcli-font as gbcli's `assets` op reads them:
//! every glyph of the file, in file order, with the labels and the fixed
//! flag gbcli gives, and none of the image machinery in the way.

use ldh_art::{ArtError, FontIn, Request, convert};

use crate::support::{one, rgba_png};

fn glyph(key: &str, rows: [&str; 8]) -> String {
    let body: Vec<String> = rows.iter().map(|r| format!("    {r}")).collect();
    format!("{key}:\n{}\n\n", body.join("\n"))
}

const BLANK: [&str; 8] = ["........"; 8];
const BAR: [&str; 8] = [
    "@@@@@@@@", "........", "........", "........", "........", "........", "........", "........",
];

fn font_in(name: &str, file: &str, text: &[u8]) -> FontIn {
    FontIn {
        name: name.into(),
        font: format!("fonts/{name}.yaff"),
        file: file.into(),
        bytes: text.to_vec(),
    }
}

fn request_of(fonts: Vec<FontIn>) -> Request {
    Request {
        fonts,
        ..Request::default()
    }
}

#[test]
fn a_fixed_font_converts_to_its_glyphs_in_file_order() {
    let text = format!("{}{}", glyph("'B'", BAR), glyph("'A'", BLANK));
    let art = convert(&request_of(vec![font_in(
        "big_type",
        "assets/fonts/big_type.yaff",
        text.as_bytes(),
    )]))
    .unwrap();
    let font = &art.fonts["big_type"];
    assert_eq!(font.label, "BigType", "gbcli's labels stem");
    assert!(font.fixed);
    let keys: Vec<&str> = font.glyphs.iter().map(|g| g.key.as_str()).collect();
    assert_eq!(keys, ["B", "A"], "file order, not key order");
    assert_eq!(font.glyphs[0].width, 8);
    assert_eq!(font.glyphs[0].rows, [0xFF, 0, 0, 0, 0, 0, 0, 0]);
}

#[test]
fn a_narrow_glyph_makes_the_font_variable() {
    let text = "'i':\n    @.\n    @.\n    @.\n    @.\n    @.\n    @.\n    @.\n    @.\n";
    let art = convert(&request_of(vec![font_in(
        "thin",
        "assets/fonts/thin.yaff",
        text.as_bytes(),
    )]))
    .unwrap();
    let font = &art.fonts["thin"];
    assert!(!font.fixed);
    assert_eq!(font.glyphs[0].width, 2);
    assert_eq!(font.glyphs[0].rows, [0x80; 8]);
}

#[test]
fn a_font_beside_images_leaves_the_images_as_they_were() {
    let text = glyph("'A'", BAR);
    let mut request = one("tiles/ground.png", rgba_png(8, 8, &[[0, 0, 0, 255]; 64]));
    let alone = convert(&request).unwrap();
    request.fonts = vec![font_in("main", "assets/fonts/main.yaff", text.as_bytes())];
    let both = convert(&request).unwrap();
    assert_eq!(both.images, alone.images);
    assert_eq!(both.fonts.len(), 1);
}

#[test]
fn a_font_that_does_not_read_is_refused_naming_its_file() {
    let e = convert(&request_of(vec![font_in(
        "main",
        "assets/fonts/main.yaff",
        b"'A':\n    @@@\n",
    )]))
    .unwrap_err();
    assert!(
        matches!(&e, ArtError::Font { file, .. } if file == "assets/fonts/main.yaff"),
        "{e:?}"
    );
    let e = convert(&request_of(vec![font_in(
        "main",
        "assets/fonts/main.yaff",
        &[0xFF, 0xFE, b'\n'],
    )]))
    .unwrap_err();
    assert!(matches!(e, ArtError::Font { .. }), "not UTF-8: {e:?}");
}
