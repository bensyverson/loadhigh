//! The built-in game font (ldh-std's `font`; 04 ▸ Which font): a program
//! whose `game` names no `font:` draws its text in ldh-std's glyphs, with
//! no art given at all, and a declared font beside it is still its own.

use std::collections::BTreeMap;

use gbcli_protocol::{FontAsset, FontGlyph, GlyphOrigin};
use ldh_interp::{Art, Framebuffer, Interp};
use ldh_std::font;

use crate::support::{check, parse_clean};

fn frame_after(src: &str, art: &Art) -> Framebuffer {
    let files = parse_clean("t.ldh", src);
    let checked = check(&files);
    let mut interp = Interp::new(&checked).unwrap_or_else(|e| panic!("{e:?}"));
    for _ in 0..2 {
        interp.tick(&[]).unwrap_or_else(|e| panic!("{e:?}"));
    }
    interp.frame(art)
}

/// Pixel row `y` of the 8 by 8 cell at tile (`col`, `row`), as bits.
fn cell_rows(f: &Framebuffer, col: u16, row: u16) -> [u8; 8] {
    let mut out = [0u8; 8];
    for (y, r) in out.iter_mut().enumerate() {
        for x in 0..8u16 {
            if f.shade(col * 8 + x, row * 8 + y as u16) == 3 {
                *r |= 0x80 >> x;
            }
        }
    }
    out
}

const NO_FONT: &str = "game G { target: dmg, edition: 1 }
scene S {
  text \"Hi, a~z!\" at (1, 2)
  wait 99
}
start S
";

#[test]
fn a_game_with_no_font_draws_ldh_stds_glyphs_with_no_art() {
    let f = frame_after(NO_FONT, &Art::default());
    for (i, c) in "Hi, a~z!".chars().enumerate() {
        let want = font::rows(c).unwrap();
        assert_eq!(cell_rows(&f, 1 + i as u16, 2), want, "{c:?}");
    }
    assert!(f.missing_glyphs.is_empty(), "{:?}", f.missing_glyphs);
}

#[test]
fn a_character_the_built_in_font_lacks_is_missing() {
    let src = NO_FONT.replace("Hi, a~z!", "H\u{e9}");
    let f = frame_after(&src, &Art::default());
    assert_eq!(f.missing_glyphs, vec!['\u{e9}']);
    assert_eq!(cell_rows(&f, 2, 2), [0; 8]);
    assert_eq!(cell_rows(&f, 1, 2), font::rows('H').unwrap());
}

/// A program's one declared font used only by a `font` clause is not the
/// game font: plain text stays in the built-in one.
#[test]
fn a_declared_font_does_not_replace_the_built_in_one() {
    let src = "game G { target: dmg, edition: 1 }
font talk fixed from \"assets/fonts/talk.yaff\"
scene S {
  text \"H\" at (0, 0)
  text \"H\" at (0, 1) font talk
  wait 99
}
start S
";
    let talk = FontAsset {
        source: "assets/fonts/talk.yaff".into(),
        label: "Talk".into(),
        fixed: true,
        glyphs: vec![FontGlyph {
            key: "H".into(),
            width: 8,
            rows: [0x01; 8],
            origin: GlyphOrigin::Drawn,
        }],
    };
    let art = Art {
        fonts: BTreeMap::from([("talk".to_owned(), talk)]),
        ..Art::default()
    };
    let f = frame_after(src, &art);
    assert_eq!(cell_rows(&f, 0, 0), font::rows('H').unwrap());
    assert_eq!(cell_rows(&f, 0, 1), [0x01; 8]);
}
