//! Leaf DDhKVq: `settile` and `repaint` through a map handle (a `map`
//! parameter, so the ROM does not know which map it names) in a program
//! with a `ram` map beside an `edits` one. The ROM's routine for a handle
//! looks the map's storage up by its handle (ldh-gb map_settile.rs ▸
//! settile_table: MapSetTileAny), as the interpreter writes whichever map the value
//! names; a handle that can name a `ram` map no scene shows, whose shadow
//! the ROM does not have, is refused by name. The interpreter is the
//! reference: each program is compared with it, and the bytes the ROM
//! lands in the hardware map are read back.

use ldh_ir::lir::{Op, Operand};

use crate::edits_maps::rom_bytes;
use crate::rv114_probes::{must_agree, ticks};
use crate::rv117_probes::refused_by_name;

/// A `ram` map the scene shows and an `edits` one it does not, each
/// written through a handle: a `settile` on each, then a `repaint` of
/// the `ram` map's cell the first wrote (a redraw) and of the `edits`
/// map's (logged as it stands).
fn program(cell: &str) -> String {
    format!(
        r#"game HandleMaps {{ target: dmg, edition: 1 }}
tiles t (empty, coin, wall)
tileprops t {{ solid: [wall] }}
map ra {cell} ram legend {{ '.': empty, 'o': coin, '#': wall }} """
oooo
....
"""
map ed {cell} edits 4 legend {{ '.': empty, 'o': coin, '#': wall }} """
oooo
....
"""
var n: u8 = 0
var ka: t.Tile = t.empty
var kb: t.Tile = t.empty
var kc: t.Tile = t.empty
var sa: bool = false
proc put(m: map, x: i16) {{
  var row: i16 = 0
  repeat 1 {{
    settile(m, x, row, t.wall)
    row += 1
  }}
}}
proc mend(m: map, x: i16) {{
  var row: i16 = 0
  repeat 1 {{
    repaint(m, x, row)
    row += 1
  }}
}}
scene Level {{
  map ra
  every frame {{
    n += 1
    if n == 2 {{
      put(ra, 0)
      put(ed, 1)
    }}
    if n == 3 {{
      put(ra, 1)
      mend(ra, 0)
      mend(ed, 2)
    }}
    ka = tile_at(ra, 0, 0)
    kb = tile_at(ed, 1, 0)
    kc = tile_at(ed, 2, 0)
    sa = props_at(ra, 1, 0).solid
  }}
}}
start Level
"#
    )
}

/// The `settile`s of `src`'s optimized LIR that name their map by a value
/// (the optimizer would turn a handle into a constant by inlining `put`
/// and `mend`, and the ROM's routine for handles would go untested).
pub(crate) fn handle_settiles(name: &str, src: &str) -> usize {
    let parses = vec![ldh_syntax::check(&format!("{name}.ldh"), src)];
    let checked = ldh_check::check(&parses);
    let lir = crate::built_roms::optimized(ldh_lower::lower(&checked).expect("lowers"));
    lir.scripts
        .iter()
        .flat_map(|s| &s.blocks)
        .chain(lir.routines.iter().flat_map(|r| &r.blocks))
        .flat_map(|b| &b.ops)
        .filter(|op| matches!(op, Op::SetTile { map, .. } if !matches!(map, Operand::Imm { .. })))
        .count()
}

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_cell_8_handle_writes_the_ram_and_the_edits_map_it_names() {
    let src = program("cell 8");
    assert!(
        handle_settiles("handle8ops", &src) > 0,
        "the map stays a value"
    );
    must_agree("handle8", &src, &ticks(8));
    // `ra` is shown: cells 0 and 1 of its top row are walls (kind 2), cells
    // 2 and 3 its data's coins (kind 1); `ed`'s writes drew nothing.
    let reads: Vec<String> = (0..4).map(|c| format!("u8[${:04X}]", 0x9800 + c)).collect();
    let Some((bytes, first)) = rom_bytes("handle8vram", &src, 8, &reads) else {
        return;
    };
    let want: Vec<u8> = [2, 2, 1, 1].iter().map(|k| first + k).collect();
    assert_eq!(bytes, want, "the hardware map's top row");
}

#[test]
fn a_cell_16_handle_writes_the_ram_and_the_edits_map_it_names() {
    let src = program("cell 16");
    assert!(
        handle_settiles("handle16ops", &src) > 0,
        "the map stays a value"
    );
    must_agree("handle16", &src, &ticks(8));
    // Each cell is two tiles a side: its top row's pair, then its bottom's.
    let reads: Vec<String> = (0..4u16)
        .flat_map(|c| {
            let at = 0x9800 + 2 * c;
            [at, at + 1, at + 32, at + 33]
        })
        .map(|a| format!("u8[${a:04X}]"))
        .collect();
    let Some((bytes, first)) = rom_bytes("handle16vram", &src, 8, &reads) else {
        return;
    };
    let want: Vec<u8> = [2, 2, 1, 1]
        .iter()
        .flat_map(|k| (0..4).map(move |i| first + 4 * k + i))
        .collect();
    assert_eq!(bytes, want, "the hardware map's first four cells");
}

/// A handle that can name `ram` map `rb`, which no scene shows: the ROM
/// has no shadow for it, so its `settile` would write ROM. Refused by
/// name; the same program with `rb` shown builds (above, `ra`).
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_handle_that_can_name_a_ram_map_no_scene_shows_is_refused() {
    refused_by_name(
        "handle-unshown",
        r#"game HandleUnshown { target: dmg, edition: 1 }
tiles t (empty, wall)
map ra cell 8 ram legend { '.': empty, '#': wall } """
..
"""
map rb cell 8 ram legend { '.': empty, '#': wall } """
..
"""
proc put(m: map, x: i16) { settile(m, x, 0, t.wall) }
scene Level {
  map ra
  put(ra, 0)
  put(rb, 1)
  loop { yield }
}
start Level
"#,
        "a `settile` of a map handle that can name `ram` map `rb`, which no scene shows",
    );
}
