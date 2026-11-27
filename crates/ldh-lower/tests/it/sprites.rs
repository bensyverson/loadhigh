//! Leaf FMJucd: the sprites a host's converted art gives the lowering
//! (`ldh_lower::lower_with_art`): each kind's sheet, its tiles placed from
//! the objects' own tile 0 on even tiles, and the shadow OAM on a page past
//! the write queue, which a program drawing sprites has even when it
//! writes no text (the frame publication carries the OAM, 06 ▸ Interrupts
//! step 2). A kind whose sheet has no art draws nothing; with no art the
//! lowering is what `lower` gives.

use ldh_ir::lir::{ArtObject, Object, SheetArt};

use crate::support::{repo, source};

fn checked_lower(
    name: &str,
    text: &str,
    art: &[SheetArt],
) -> Result<ldh_ir::lir::Program, ldh_lower::LowerError> {
    let parses = vec![ldh_syntax::check(&format!("{name}.ldh"), text)];
    let checked = ldh_check::check(&parses);
    assert!(checked.runnable().is_some(), "{name} does not check");
    ldh_lower::lower_with_art(&checked, art)
}

fn object(dx: u16, dy: u16, tile: u16) -> ArtObject {
    ArtObject {
        dx,
        dy,
        tile,
        flip_x: false,
        flip_y: false,
    }
}

/// A sheet of `tiles` tiles, one frame of `objects`.
fn sheet(name: &str, w: u16, h: u16, tiles: usize, objects: Vec<ArtObject>) -> SheetArt {
    SheetArt {
        name: name.into(),
        tiles: (0..tiles * 16).map(|i| i as u8).collect(),
        width: w,
        height: h,
        frames: vec![objects],
    }
}

/// Pong's two sheets as gbcli converts them: the 8x24 paddle padded to
/// 8x32, two objects; the 8x8 ball padded to 8x16, one.
fn pong_art() -> Vec<SheetArt> {
    vec![
        sheet("paddle", 8, 32, 4, vec![object(0, 0, 0), object(0, 16, 2)]),
        sheet("ball", 8, 16, 2, vec![object(0, 0, 0)]),
    ]
}

#[test]
fn pong_with_its_art_places_each_sheet_from_object_tile_0_on_even_tiles() {
    let p = checked_lower("pong", &source("pong"), &pong_art()).unwrap();
    let s = p.sprites.as_ref().expect("Pong draws sprites");
    // 25 glyphs take background ids 1 to 25; the objects' block is its own,
    // so the sheets start at its tile 0.
    assert_eq!(p.font.len(), 25);
    assert_eq!(s.first_tile, 0);
    assert_eq!(s.tiles.len(), 6 * 16);
    assert_eq!(s.kinds, vec![Some(0), Some(1)], "Paddle, then Ball");
    let paddle = &s.sheets[0];
    assert_eq!(
        (paddle.name.as_str(), paddle.width, paddle.height),
        ("paddle", 8, 32)
    );
    let tiles = |f: &[Object]| f.iter().map(|o| (o.dx, o.dy, o.tile)).collect::<Vec<_>>();
    assert_eq!(tiles(&paddle.frames[0]), vec![(0, 0, 0), (0, 16, 2)]);
    assert_eq!(tiles(&s.sheets[1].frames[0]), vec![(0, 0, 4)]);
    assert_eq!((s.screen_width, s.screen_height, s.objects), (160, 144, 40));
}

#[test]
fn the_shadow_oam_is_a_page_past_the_write_queue() {
    let p = checked_lower("pong", &source("pong"), &pong_art()).unwrap();
    let oam = p.memory.symbol("wOAM").expect("wOAM");
    let queue = p.memory.symbol("wQueue").expect("wQueue");
    assert_eq!(oam.bytes, 160);
    assert_eq!(oam.address % 256, 0, "DMA copies from a page");
    assert!(oam.address >= queue.address + queue.bytes);
    assert!(p.memory.end >= oam.address + oam.bytes);
}

#[test]
fn without_art_the_lowering_is_lowers() {
    let plain = crate::support::lower("pong");
    let p = checked_lower("pong", &source("pong"), &[]).unwrap();
    assert_eq!(p, plain);
    assert!(p.sprites.is_none());
    assert!(p.memory.symbol("wOAM").is_none());
}

#[test]
fn art_no_kind_draws_places_nothing() {
    let art = vec![sheet("comet", 8, 16, 2, vec![object(0, 0, 0)])];
    let p = checked_lower("pong", &source("pong"), &art).unwrap();
    assert!(p.sprites.is_none());
    assert_eq!(p, crate::support::lower("pong"));
}

const NO_TEXT: &str = "game G { target: dmg, edition: 1 }
sprite dot 8x8 (d)
actor B 8x8 sprite dot {
  every frame { pos.x += 1 }
}
actor C 8x8 sprite dot {
  every frame { pos.y += 1 }
}
scene S {
  spawn B(pos: (8, 8))
  spawn C(pos: (16, 8))
  loop { wait 1 }
}
start S
";

#[test]
fn a_program_that_draws_sprites_and_writes_no_text_gets_the_queue() {
    let art = vec![sheet("dot", 8, 16, 2, vec![object(0, 0, 0)])];
    let plain = checked_lower("g", NO_TEXT, &[]).unwrap();
    assert!(plain.queue.is_none());
    let p = checked_lower("g", NO_TEXT, &art).unwrap();
    assert!(p.queue.is_some(), "the frame's publication carries the OAM");
    let s = p.sprites.as_ref().unwrap();
    // The sheet starts at object tile 0 (the background's blank tile 0 is
    // a different tile, rv121 F1), and two kinds share it.
    assert_eq!(s.first_tile, 0);
    assert_eq!(s.sheets.len(), 1);
    assert_eq!(s.kinds, vec![Some(0), Some(0)]);
}

/// Two glyphs take background ids 1 and 2, which move no sheet.
#[test]
fn two_glyphs_leave_the_sheets_at_tile_0() {
    let art = vec![sheet("dot", 8, 16, 2, vec![object(0, 0, 0)])];
    let text = NO_TEXT.replace(
        "  loop { wait 1 }",
        "  text \"AB\" at (0, 0)\n  loop { wait 1 }",
    );
    let p = checked_lower("g", &text, &art).unwrap();
    assert_eq!(p.font.len(), 2);
    assert_eq!(p.sprites.unwrap().first_tile, 0);
}

#[test]
fn a_sheet_of_an_odd_tile_count_is_padded_to_an_even_one() {
    let art = vec![
        sheet("paddle", 8, 32, 3, vec![object(0, 0, 0), object(0, 16, 2)]),
        sheet("ball", 8, 16, 2, vec![object(0, 0, 0)]),
    ];
    let p = checked_lower("pong", &source("pong"), &art).unwrap();
    let s = p.sprites.unwrap();
    assert_eq!(s.tiles.len(), 6 * 16);
    assert_eq!(s.sheets[1].frames[0][0].tile, 4);
}

#[test]
fn sprite_tiles_past_the_object_block_are_refused_by_name() {
    let art = vec![
        sheet("paddle", 8, 32, 258, vec![object(0, 0, 0)]),
        sheet("ball", 8, 16, 2, vec![object(0, 0, 0)]),
    ];
    let e = checked_lower("pong", &source("pong"), &art).unwrap_err();
    let msg = e.to_string();
    assert!(msg.contains("sprite tiles past the 256"), "{msg}");
    assert!(msg.contains("`paddle`"), "{msg}");
}

#[test]
fn an_odd_top_tile_is_a_lowering_defect() {
    let art = vec![sheet("ball", 8, 16, 4, vec![object(0, 0, 1)])];
    let e = checked_lower("pong", &source("pong"), &art).unwrap_err();
    assert!(matches!(e, ldh_lower::LowerError::Internal(_)), "{e}");
}

#[test]
fn pong_names_art_that_exists() {
    for name in ["paddle", "ball"] {
        let png = repo().join(format!("fixtures/programs/assets/sprites/{name}.png"));
        assert!(png.is_file(), "{}", png.display());
    }
}
