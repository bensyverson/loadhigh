//! Review rv121's probes of the sprites on the ROM (ab8d6422).

use ldh_ir::lir::{ArtObject, SheetArt};

const NO_TEXT: &str = "game NoText { target: dmg, edition: 1 }

sprite hero 16x16 (stand)

actor Hero 16x16 sprite hero {
  id: u8 = 0
}

scene Main {
  spawn Hero(pos: (40, 40))
  loop { yield }
}

start Main
";

fn hero() -> SheetArt {
    let o = |dx, tile| ArtObject {
        dx,
        dy: 0,
        tile,
        flip_x: false,
        flip_y: false,
    };
    SheetArt {
        name: "hero".into(),
        tiles: vec![0xFF; 4 * 16],
        width: 16,
        height: 16,
        frames: vec![vec![o(0, 0), o(8, 2)]],
    }
}

/// F1: a game that draws sprites and writes no text has no glyphs, so its
/// sheets start at tile 0. The background map, cleared to zeros at
/// start-up (runtime.asm ▸ Start) and never written, shows tile 0 in
/// every cell, so the whole screen shows the first sheet's top-left tile,
/// where the interpreter shows shade 0 (ldh-interp frame.rs: "A cell never
/// written shows shade 0"). Seen on the ROM: every 8x8 cell of a probe
/// game's screen is the sprite's tile.
#[test]
#[ignore = "rv121 red probe: F1 sprite tiles start at tile 0, which the cleared background map shows everywhere"]
fn rv121_sprites_without_text_leave_tile_0_to_the_background() {
    let parses = vec![ldh_syntax::check("notext.ldh", NO_TEXT)];
    let checked = ldh_check::check(&parses);
    assert!(checked.runnable().is_some(), "the probe does not check");
    let p = ldh_lower::lower_with_art(&checked, &[hero()]).unwrap();
    let s = p.sprites.as_ref().expect("the game draws its sheet");
    assert!(p.font.is_empty());
    assert!(
        s.first_tile > 0,
        "the sheets start at tile {}, the tile every unwritten background cell shows",
        s.first_tile
    );
}
