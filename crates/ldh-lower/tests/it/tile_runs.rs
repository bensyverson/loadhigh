//! Leaf RqAfSP: a map's tileset art reaches the LIR. The lowering numbers
//! each tileset's tiles past the font's glyphs (`Map::first_tile`) and,
//! given the host's art ([`lir::TilesetArt`]), makes the run of tiles the
//! ROM loads there at power-on ([`lir::TileRun`]), one a tileset whatever
//! the number of maps that draw it, its tiles padded blank where the art
//! holds fewer than the kinds need. A program given no art has none.

use ldh_ir::lir::{self, TilesetArt};
use ldh_lower::HostArt;

const GAME: &str = "game G { target: dmg, edition: 1 }
tiles one (a, b, c)
tiles two (x, y)
map m1 cell 8 legend { 'a': a, 'b': b } \"\"\"
abab
\"\"\"
map m1b cell 8 legend { 'c': c } \"\"\"
cc
\"\"\"
map m2 cell 16 legend { 'x': x, 'y': y } \"\"\"
xy
\"\"\"
scene S {
  map m1
  loop { yield }
}
scene T {
  map m2
  loop { yield }
}
start S
";

fn lowered(art: &[TilesetArt]) -> lir::Program {
    let parses = Box::leak(Box::new(vec![ldh_syntax::check("p.ldh", GAME)]));
    let c = ldh_check::check(parses);
    assert!(c.runnable().is_some(), "{:?}", c.diagnostics);
    ldh_lower::lower_with_host(
        &c,
        &HostArt {
            tilesets: art,
            ..HostArt::default()
        },
    )
    .expect("lowers")
}

/// `tiles` tiles each filled with byte `fill`.
fn tiles(n: usize, fill: u8) -> Vec<u8> {
    vec![fill; n * 16]
}

#[test]
fn a_program_given_no_art_loads_no_tiles() {
    assert!(lowered(&[]).tile_runs.is_empty());
}

#[test]
fn each_tileset_is_one_run_at_its_maps_first_tile() {
    let p = lowered(&[
        TilesetArt {
            name: "one".into(),
            side: 1,
            tiles: tiles(3, 0x11),
        },
        TilesetArt {
            name: "two".into(),
            side: 2,
            tiles: tiles(8, 0x22),
        },
    ]);
    // Two maps draw `one`: still one run.
    assert_eq!(p.tile_runs.len(), 2);
    let first = |name: &str| p.maps.iter().find(|m| m.name == name).unwrap().first_tile;
    assert_eq!(first("m1"), first("m1b"));
    let one = &p.tile_runs[0];
    assert_eq!((one.tileset.as_str(), one.first), ("one", first("m1")));
    assert_eq!(one.tiles, tiles(3, 0x11));
    // `two`'s maps are `cell 16`: four tiles a kind, after `one`'s three.
    let two = &p.tile_runs[1];
    assert_eq!((two.tileset.as_str(), two.first), ("two", first("m2")));
    assert_eq!(usize::from(two.first), usize::from(one.first) + 3);
    assert_eq!(two.tiles, tiles(8, 0x22));
}

#[test]
fn a_run_is_padded_blank_where_the_art_holds_fewer_tiles_than_the_kinds() {
    let p = lowered(&[TilesetArt {
        name: "two".into(),
        side: 2,
        tiles: tiles(5, 0x22),
    }]);
    assert_eq!(p.tile_runs.len(), 1);
    let mut want = tiles(5, 0x22);
    want.extend(tiles(3, 0));
    assert_eq!(p.tile_runs[0].tiles, want);
}
