//! The Eighty-eighth-round `blit`'s two refusals (rulings ▸ Eighty-ninth
//! round 5, question 573 (a) for both): a `picture` or `sprite` whose
//! declared size is no whole tiles, D-ASSET-SIZE (a sprite's frame is rows
//! 8 or 16 tall, stacked, 09 ▸ Metasprites: any multiple of 8), and a
//! `blit` the checker can see
//! runs past the hardware map's right or bottom edge, D-BLIT-OUTSIDE-MAP.
//! What only the run knows is the interpreter's debug check.

use super::rv101_probes::{all, diags_files};

fn remedy(src: &str) -> Option<String> {
    diags_files(&[("t.ldh", src)])
        .first()
        .and_then(|d| d.remedy.clone())
}

// ---- D-ASSET-SIZE ----------------------------------------------------------

#[test]
fn a_picture_of_no_whole_tiles_is_refused_at_its_size() {
    let src = "picture odd 12x8 from \"o.png\"\n";
    assert_eq!(
        all(src),
        [
            "t.ldh:1:13 D-ASSET-SIZE: picture odd is 12x8; a picture's sides are whole tiles, multiples of 8"
        ]
    );
    assert_eq!(
        remedy(src).as_deref(),
        Some("declare odd 16x8, and draw its art to that size")
    );
}

#[test]
fn a_picture_whose_height_is_no_whole_tiles_is_refused() {
    assert_eq!(
        all("picture p 16x20 from \"p.png\"\n"),
        [
            "t.ldh:1:11 D-ASSET-SIZE: picture p is 16x20; a picture's sides are whole tiles, multiples of 8"
        ]
    );
}

/// `0x8` lexes as a hex literal; the size rule reads it as 0 by 8.
#[test]
fn a_picture_of_no_width_written_as_hex_is_refused() {
    let src = "picture p 0x8 from \"p.png\"\n";
    assert_eq!(
        all(src),
        [
            "t.ldh:1:11 D-ASSET-SIZE: picture p is 0x8; a picture's sides are whole tiles, multiples of 8"
        ]
    );
    assert_eq!(
        remedy(src).as_deref(),
        Some("declare p 8x8, and draw its art to that size")
    );
}

#[test]
fn a_picture_of_no_height_is_refused() {
    assert_eq!(
        all("picture p 8x0 from \"p.png\"\n"),
        [
            "t.ldh:1:11 D-ASSET-SIZE: picture p is 8x0; a picture's sides are whole tiles, multiples of 8"
        ]
    );
}

#[test]
fn a_picture_of_whole_tiles_checks_clean() {
    for size in ["8x8", "160x144", "256x256", "8x16"] {
        assert_eq!(
            all(&format!("picture p {size} from \"p.png\"\n")),
            Vec::<String>::new(),
            "{size}"
        );
    }
}

fn sprite(size: &str) -> String {
    format!("sprite s {size} from \"s.png\" (a)\n")
}

#[test]
fn a_sprite_of_no_whole_tiles_wide_is_refused() {
    let src = sprite("12x16");
    assert_eq!(
        all(&src),
        [
            "t.ldh:1:10 D-ASSET-SIZE: sprite s is 12x16; a sprite's sides are whole tiles, multiples of 8"
        ]
    );
    assert_eq!(
        remedy(&src).as_deref(),
        Some("declare s 16x16, and draw its art to that size")
    );
}

#[test]
fn a_sprite_of_no_whole_tiles_tall_is_refused() {
    for (size, fix) in [
        ("16x20", "16x24"),
        ("8x12", "8x16"),
        ("16x0", "16x8"),
        ("0x16", "8x16"),
    ] {
        let src = sprite(size);
        let got = all(&src);
        assert_eq!(got.len(), 1, "{size}: {got:?}");
        assert!(
            got[0].contains(&format!("D-ASSET-SIZE: sprite s is {size}; ")),
            "{size}: {got:?}"
        );
        assert_eq!(
            remedy(&src),
            Some(format!("declare s {fix}, and draw its art to that size")),
            "{size}"
        );
    }
}

/// 09 ▸ Metasprites: "8 or 16 tall per row, rows stacked", so any
/// multiple of 8: Pong's `sprite paddle 8x24` is a row of 16 and one of 8.
#[test]
fn a_sprite_of_whole_tiles_checks_clean() {
    for size in [
        "8x8", "16x8", "16x16", "24x8", "8x24", "16x24", "32x32", "8x48",
    ] {
        assert_eq!(all(&sprite(size)), Vec::<String>::new(), "{size}");
    }
}

/// Kept whatever else the program reports, as the other asset forms are.
#[test]
fn the_asset_size_is_reported_beside_another_error() {
    let src = "picture odd 12x8 from \"o.png\"\nvar x: u8 = true\n";
    let got = all(src);
    assert!(got.iter().any(|d| d.contains("D-ASSET-SIZE")), "{got:?}");
    assert!(got.len() >= 2, "{got:?}");
}

// ---- D-BLIT-OUTSIDE-MAP ----------------------------------------------------

const ART: &str = "picture full 160x144 from \"full.png\"\npicture small 16x16 from \"small.png\"\nvar c: u8 = 0\nlet C13: u8 = 13\n";

fn blit(call: &str) -> String {
    format!("{ART}scene S {{\n  {call}\n  wait 1\n}}\n")
}

#[test]
fn a_blit_past_the_maps_right_edge_is_refused_at_its_column() {
    // 13 + 20 > 32.
    let src = blit("blit(full, 13, 0)");
    assert_eq!(
        all(&src),
        [
            "t.ldh:6:14 D-BLIT-OUTSIDE-MAP: picture full is 20 tiles wide; blitted from column 13 it runs past the dmg tile map's last column, 31"
        ]
    );
    assert_eq!(
        remedy(&src).as_deref(),
        Some("blit it from column 0 to 12, so its 20 tiles fit")
    );
}

#[test]
fn a_blit_past_the_maps_bottom_edge_is_refused_at_its_row() {
    // 20 + 18 > 32.
    let src = blit("blit(full, 0, 20)");
    assert_eq!(
        all(&src),
        [
            "t.ldh:6:17 D-BLIT-OUTSIDE-MAP: picture full is 18 tiles tall; blitted from row 20 it runs past the dmg tile map's last row, 31"
        ]
    );
    assert_eq!(
        remedy(&src).as_deref(),
        Some("blit it from row 0 to 14, so its 18 tiles fit")
    );
}

#[test]
fn a_blit_that_ends_on_the_maps_last_cell_checks_clean() {
    assert_eq!(all(&blit("blit(full, 12, 14)")), Vec::<String>::new());
    assert_eq!(all(&blit("blit(small, 30, 30)")), Vec::<String>::new());
}

#[test]
fn a_constant_column_is_judged_whatever_the_row() {
    let got = all(&blit("blit(small, 31, c)"));
    assert_eq!(got.len(), 1, "{got:?}");
    assert!(
        got[0]
            .contains("D-BLIT-OUTSIDE-MAP: picture small is 2 tiles wide; blitted from column 31"),
        "{got:?}"
    );
}

#[test]
fn a_folded_constant_is_judged() {
    let got = all(&blit("blit(full, C13, 0)"));
    assert_eq!(got.len(), 1, "{got:?}");
    assert!(got[0].contains("from column 13"), "{got:?}");
}

#[test]
fn a_cell_only_the_run_knows_is_not_refused() {
    assert_eq!(all(&blit("blit(full, c, c)")), Vec::<String>::new());
}

#[test]
fn a_picture_wider_than_the_map_is_refused_wherever_it_starts() {
    let src = "picture huge 264x8 from \"h.png\"\nvar c: u8 = 0\nscene S {\n  blit(huge, c, 0)\n  wait 1\n}\n";
    assert_eq!(
        all(src),
        [
            "t.ldh:4:8 D-BLIT-OUTSIDE-MAP: picture huge is 33 tiles wide, more than the dmg tile map's 32"
        ]
    );
    assert_eq!(
        remedy(src).as_deref(),
        Some("draw huge at most 32 tiles wide, 256 pixels, to blit it")
    );
}

/// A picture of no whole tiles has no size in tiles to judge a blit by:
/// its size's refusal is the one error.
#[test]
fn a_blit_of_a_picture_of_refused_size_is_not_judged() {
    let src = "picture odd 12x8 from \"o.png\"\nscene S {\n  blit(odd, 31, 0)\n  wait 1\n}\n";
    let got = all(src);
    assert_eq!(got.len(), 1, "{got:?}");
    assert!(got[0].contains("D-ASSET-SIZE"), "{got:?}");
}

/// Kept beside any other error, as D-TEXT-OUTSIDE-MAP is.
#[test]
fn the_blit_refusal_is_reported_beside_another_error() {
    let src = format!("{}var y: u8 = true\n", blit("blit(full, 13, 0)"));
    let got = all(&src);
    assert!(
        got.iter().any(|d| d.contains("D-BLIT-OUTSIDE-MAP")),
        "{got:?}"
    );
    assert!(got.len() >= 2, "{got:?}");
}
