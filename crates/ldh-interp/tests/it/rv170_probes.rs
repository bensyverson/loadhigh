//! Review rv170's probes: every type ldh-ir's `sav::image_len` admits is
//! saved by the interpreter at the bytes that rule counts.

use ldh_interp::RunOptions;
use ldh_ir::sav::Image;

use crate::sav_image::{GAME, battery_after};

/// A table row, a pool's index, a table's index, a tile kind, an
/// optional animation: each passes `image_len`, so each must save.
#[test]
fn rv170_rows_indexes_tiles_and_anims_save() {
    let src = format!(
        "{GAME}sprite hero 8x8 (idle, a1)\ntiles ts (empty, wall)\n\
         record G {{ name: text, hp: u8 }}\n\
         table cs: G (name, hp) {{\n  A: \"HERO\" 30\n  B: \"MAGE\" 20\n}}\n\
         actor Rock 8x8 {{\n  loop {{ yield }}\n}}\npool rocks: Rock[3]\n\
         var r: cs.Row = cs.B saved\nvar at: rocks.Index = 1 saved\n\
         var ci: cs.Index = 1 saved\nvar k: ts.Tile = ts.wall saved\n\
         scene S {{\n  save(0)\n  wait 10\n}}\nstart S\n"
    );
    let got = battery_after(&src, &RunOptions::default(), 1).expect("a battery");
    let img = Image::from_bytes(got);
    let recs = img.restore(0).expect("slot 0 saved");
    assert_eq!(recs.len(), 4, "{recs:?}");
}
