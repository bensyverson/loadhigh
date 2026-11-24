//! Leaf av7bXi: `std.bigsprite` uses `std.grid`'s `Cell` (`use std.grid {
//! Cell }` in the module) instead of declaring its own, so a game's grid
//! and its big sprites share one `Cell` (03 Revision 22: an imported type is
//! the module's type; a name two modules bring is D-AMBIGUOUS-NAME), and
//! 05-kernel-rogue.md's example, which gives `Cell(x: 4, y: 1)` from
//! std.grid to `bigsprite.fits` and `stride`, no longer is D-TYPE-MISMATCH
//! and D-PROTOCOL-FIELD-MISSING.

use ldh_diag::Severity;

fn errors(src: &str) -> Vec<String> {
    let parses = [ldh_syntax::check("t.ldh", src)];
    assert!(parses[0].errors().is_empty(), "{:?}", parses[0].errors());
    ldh_check::check(&parses)
        .diagnostics
        .iter()
        .filter(|d| d.severity == Severity::Error)
        .map(|d| {
            format!(
                "{}:{} {} {}",
                d.primary.file,
                d.primary.line,
                d.code.name(),
                d.message
            )
        })
        .collect()
}

const GAME: &str = "game Lair { target: dmg, edition: 1 }
use std.grid { Cell, Gridded }
use std.bigsprite { Big }
tiles crypt (rock, floor)
map lair cell 16 tiles crypt ram legend { '#': rock, '.': floor } \"\"\"
##########
#........#
#........#
\"\"\"
picture ogre_idle 48x48 from \"ogre.png\"
picture ogre_roar 48x48 from \"roar.png\"
sprite hero 16x16 (down)
";

const OGRE: &str = "actor Ogre: Big 48x48 {
  cell: Cell = Cell(x: 4, y: 1)
  wide: u8 = 3
  tall: u8 = 3
  art: picture = ogre_idle
  shown: bool = false
  loop {
    wait 90
    let down = Cell(x: 4, y: 2)
    if bigsprite.fits(self, lair, down) && !bigsprite.covers(self, down) {
      await bigsprite.stride(self, lair, down)
    }
    wait 90
    await bigsprite.stride(self, lair, Cell(x: 4, y: 1))
  }
}
scene Hall {
  map lair
  let o = spawn Ogre(pos: (64, 16)) else { goto Hall }
  bigsprite.show(o)
  bigsprite.pose(o, ogre_roar)
  loop { yield }
}
start Hall
";

/// The grid's `Cell` is the module's: none of the type refusals, and a
/// game that imports `Cell` from std.grid alone, with no `Cell` of its own
/// to import from the module, gets only the module's known gap.
#[test]
fn a_grids_cell_is_a_big_sprites_cell() {
    let src = format!("{GAME}{OGRE}");
    let got = errors(&src);
    for bad in [
        "D-TYPE-MISMATCH",
        "D-PROTOCOL-FIELD-MISSING",
        "D-AMBIGUOUS-NAME",
    ] {
        assert!(!got.iter().any(|e| e.contains(bad)), "{bad}: {got:#?}");
    }
    // What is left is the module's own D-CHECKER-GAP (pinned exactly, as
    // in ldh-std's check.rs): it is std_modules.rs's standalone check, in
    // a context of no tileset, reported to every program that uses the
    // module. Fixing it fails here and the allowance goes.
    assert_eq!(
        got,
        [
            "std/bigsprite.ldh:83 D-CHECKER-GAP the checker cannot type this yet: the result of tile_at",
            "std/bigsprite.ldh:83 D-CHECKER-GAP the checker cannot type this yet: no type for parameter tile of settile",
        ],
        "{src}"
    );
}

/// The std source itself.
#[test]
fn the_modules_source_uses_the_grids_cell() {
    let source = ldh_std::Module::Bigsprite.source();
    assert!(source.contains("use std.grid { Cell }"));
    assert!(!source.contains("record Cell"));
}
