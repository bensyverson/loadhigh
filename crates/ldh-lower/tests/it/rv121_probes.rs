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

/// F1: the background map, cleared to zeros at start-up (runtime.asm ▸
/// Start) and never written, shows background tile 0 in every cell, which
/// must stay blank: the interpreter shows shade 0 there (ldh-interp
/// frame.rs: "A cell never written shows shade 0"). Seen on the ROM when
/// the sheets shared tile 0 with the background: every 8x8 cell of a probe
/// game's screen was the sprite's tile. Kept blank since leaf mMADUX by
/// starting the sheets at 2; since leaf Nl77o3 by the blocks: objects read
/// `$8000-$87FF` and the background's tile 0 lies at `$9000`, so a sheet
/// starts at object tile 0 and the background's tile 0 is nobody's.
#[test]
fn rv121_sprites_without_text_leave_tile_0_to_the_background() {
    let parses = vec![ldh_syntax::check("notext.ldh", NO_TEXT)];
    let checked = ldh_check::check(&parses);
    assert!(checked.runnable().is_some(), "the probe does not check");
    let p = ldh_lower::lower_with_art(&checked, &[hero()]).unwrap();
    let s = p.sprites.as_ref().expect("the game draws its sheet");
    assert!(p.font.is_empty());
    assert_eq!(s.first_tile, 0, "objects have a block of their own");
    // The tile every unwritten background cell shows is background id 0,
    // at $9000, where no object tile is.
    assert!(
        s.first_tile + (s.tiles.len() / 16) as u16 <= 128,
        "the sheets lie within the objects' $8000-$87FF"
    );
    assert_eq!(
        ldh_ir::lir::background_address(ldh_ir::lir::BLANK_TILE),
        0x9000
    );
}
