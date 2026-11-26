//! Leaf 2vvuni: `edits N` maps on the ROM (04 §7 ▸ Logic-readable maps;
//! 05 ▸ Camera and streaming, Revision 563 (c); `clear_edits`, Revision
//! 570). A `settile` logs its cell in the map's WRAM log (a cell already
//! logged takes its new kind in place) and queues it where the scene shows
//! the map; `tile_at` and `props_at` read the ROM's cells patched by the
//! log; the log outlives its scene, so the scene's picture is drawn
//! patched when it comes back; `clear_edits` puts each logged cell back,
//! in first-logged order, queued where the scene shows the map; and a map
//! chosen from an array of maps (the scroller's `level()`) is written
//! through its handle. The interpreter (ldh-interp edits.rs) is the
//! reference: each program is compared with it, and the bytes the ROM
//! lands in the hardware map are read back.

use gbcli_protocol::{Op, ReadArgs};
use ldh_ir::Input;
use ldh_oracle::gbcli::{Plan, Serve, Symbols, run_rom};

use crate::built_roms::build;
use crate::rv114_probes::{must_agree, ticks};
use crate::support::{gbcli, workdir};

/// Collects two cells and rewrites one in place, leaves for a scene that
/// shows no map (where reads still see the edits and a third cell is
/// logged, unqueued), comes back (the picture drawn patched), then clears
/// the log (each cell queued back to its data).
const LOG: &str = r#"game EditsLog { target: dmg, edition: 1 }
tiles t (empty, coin, wall)
tileprops t { solid: [wall], pickup: [coin] }
map lv cell 8 edits 3 legend { '.': empty, 'o': coin, '#': wall } """
oooo..
......
######
"""
var n: u8 = 0
var k0: t.Tile = t.empty
var k1: t.Tile = t.empty
var k2: t.Tile = t.empty
var k3: t.Tile = t.empty
var solid0: bool = false
var pick1: bool = false
var visits: u8 = 0
scene Level {
  map lv
  every frame {
    n += 1
    if visits == 0 {
      if n == 2 {
        settile(lv, 0, 0, t.empty)
        settile(lv, 1, 0, t.empty)
      }
      if n == 3 { settile(lv, 0, 0, t.wall) }
      if n == 5 { goto Away }
    } else {
      if n == 3 { clear_edits(lv) }
    }
    k0 = tile_at(lv, 0, 0)
    k1 = tile_at(lv, 1, 0)
    k2 = tile_at(lv, 2, 0)
    k3 = tile_at(lv, 3, 0)
    solid0 = props_at(lv, 0, 0).solid
    pick1 = props_at(lv, 1, 0).pickup
  }
}
scene Away {
  every frame {
    n += 1
    k0 = tile_at(lv, 0, 0)
    k2 = tile_at(lv, 2, 0)
    if n == 7 { settile(lv, 2, 0, t.wall) }
    if n == 9 {
      visits = 1
      n = 0
      goto Level
    }
  }
}
start Level
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_an_edits_log_agrees_across_scenes_and_its_clear() {
    must_agree("editslog", LOG, &ticks(20));
}

/// The scroller's shape: two `edits` maps in an array, the scene showing
/// the one a `var` picks, `settile` through a `fn` that picks the same,
/// and `clear_edits` of each by name from a scene that shows none.
const CHOSEN: &str = r#"game EditsChosen { target: dmg, edition: 1 }
tiles t (empty, coin, wall)
map a cell 8 edits 4 legend { '.': empty, 'o': coin, '#': wall } """
oo..
####
"""
map b cell 8 edits 4 legend { '.': empty, 'o': coin, '#': wall } """
..oo
####
"""
let LEVELS: map[2] = [a, b]
var level_no: u8 = 0
var n: u8 = 0
var round: u8 = 0
var ka: t.Tile = t.empty
var kb: t.Tile = t.empty
fn level() -> map { return LEVELS[level_no] }
scene Play {
  map LEVELS[level_no]
  every frame {
    n += 1
    if n == 2 { settile(level(), 0, 0, t.empty) }
    if n == 3 { settile(level(), 2, 0, t.empty) }
    ka = tile_at(a, 0, 0)
    kb = tile_at(b, 2, 0)
    if n == 4 {
      n = 0
      level_no += 1
      if level_no == 2 { goto Over }
      goto Play
    }
  }
}
scene Over {
  every frame {
    n += 1
    ka = tile_at(a, 0, 0)
    kb = tile_at(b, 2, 0)
    if n == 2 {
      clear_edits(a)
      clear_edits(b)
    }
    if n == 4 {
      n = 0
      level_no = 0
      round += 1
      goto Play
    }
  }
}
start Play
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_edits_maps_chosen_from_an_array_agree() {
    must_agree("editschosen", CHOSEN, &ticks(24));
}

/// What one ROM run of `source` for `ticks` ticks leaves: the bytes at
/// `reads` (gbcli's read expressions), and the first map's first tile.
pub(crate) fn rom_bytes(
    name: &str,
    source: &str,
    ticks: u32,
    reads: &[String],
) -> Option<(Vec<u8>, u8)> {
    let bin = gbcli().or_else(|| {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        None
    })?;
    let parses = vec![ldh_syntax::check(&format!("{name}.ldh"), source)];
    let checked = ldh_check::check(&parses);
    let lir = crate::built_roms::optimized(ldh_lower::lower(&checked).expect("lowers"));
    let first = lir.maps[0].first_tile;
    let reads: Vec<String> = reads
        .iter()
        .map(|r| match lir.memory.symbol(r) {
            Some(s) => format!("u8[${:04X}]", s.address),
            None => r.clone(),
        })
        .collect();
    let asm = ldh_gb::emit(&lir).expect("emits");
    let work = workdir("edits-maps", name);
    let rom = build(&bin, &work, name, &asm)?;
    let layout = ldh_lower::layout_map(&lir);
    let sym = std::fs::read_to_string(rom.with_extension("sym")).unwrap();
    let plan = Plan::new(&layout, &Symbols::parse(&sym)).unwrap();
    let mut serve = Serve::start(&bin, &work, Some((name, &rom))).unwrap();
    let input = Input {
        ticks,
        keys: Vec::new(),
        pokes: Vec::new(),
    };
    run_rom(&mut serve, &plan, &input).unwrap();
    let body = serve
        .call(Op::Read(ReadArgs {
            reads,
            since: None,
            allow_uninit: false,
        }))
        .unwrap();
    let bytes = body
        .reads
        .unwrap()
        .into_iter()
        .map(|r| r.value.expect("a byte") as u8)
        .collect();
    Some((bytes, first))
}

/// The first hardware map's top row's first four tiles.
pub(crate) fn top_row() -> Vec<String> {
    (0..4).map(|c| format!("u8[${:04X}]", 0x9800 + c)).collect()
}

/// [`LOG`]'s hardware map: its settiles landed while shown (tick 4), the
/// picture drawn patched by the log when the scene came back, the cell
/// logged while away included (tick 10), and every cell back to its
/// data's tile after the clear (tick 20). Kinds: empty 0, coin 1, wall 2.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_the_hardware_map_shows_the_log() {
    for (ticks, kinds) in [(4, [2, 0, 1, 1]), (10, [2, 0, 2, 1]), (20, [1, 1, 1, 1])] {
        let Some((bytes, first)) = rom_bytes("editsvram", LOG, ticks, &top_row()) else {
            return;
        };
        let want: Vec<u8> = kinds.iter().map(|k| first + k).collect();
        assert_eq!(bytes, want, "after {ticks} ticks");
    }
}

/// A new cell past N is D-MAP-EDITS-OVERFLOW on the interpreter, a debug
/// error; the ROM, which has no debug checks, drops that `settile`: the
/// cell is neither logged nor queued, so it reads and shows its data, as
/// a `settile` off the map does nothing.
const OVERFLOW: &str = r#"game EditsOverflow { target: dmg, edition: 1 }
tiles t (empty, coin, wall)
map lv cell 8 edits 2 legend { '.': empty, 'o': coin } """
oooo
"""
var n: u8 = 0
var k2: t.Tile = t.empty
var k1: t.Tile = t.empty
scene Level {
  map lv
  every frame {
    n += 1
    if n == 2 {
      settile(lv, 0, 0, t.wall)
      settile(lv, 1, 0, t.wall)
      settile(lv, 2, 0, t.wall)
      settile(lv, 1, 0, t.empty)
    }
    k1 = tile_at(lv, 1, 0)
    k2 = tile_at(lv, 2, 0)
  }
}
start Level
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_the_interpreter_stops_an_overflowing_log() {
    let parses = vec![ldh_syntax::check("editsoverflow.ldh", OVERFLOW)];
    let checked = ldh_check::check(&parses);
    let input = Input::from_json(&ticks(4)).unwrap();
    let stop = format!(
        "{:?}",
        ldh_interp::trace(&checked, &input).expect_err("the interpreter stops it")
    );
    assert!(stop.contains("MapEditsOverflow"), "{stop}");
}

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_the_rom_drops_a_settile_past_the_log() {
    let mut reads = top_row();
    reads.extend(["wVar_k1".to_owned(), "wVar_k2".to_owned()]);
    let Some((bytes, first)) = rom_bytes("editsoverflow", OVERFLOW, 4, &reads) else {
        return;
    };
    let tiles: Vec<u8> = [2, 0, 1, 1].iter().map(|k| first + k).collect();
    assert_eq!(bytes[..4], tiles[..], "the hardware map");
    assert_eq!(bytes[4..], [0, 1], "tile_at of cells 1 and 2");
}

/// No scene shows the map, so the program has no write queue: the log
/// alone, read back by `tile_at`, and emptied by `clear_edits`.
const UNSHOWN: &str = r#"game EditsUnshown { target: dmg, edition: 1 }
tiles t (empty, coin)
map lv cell 8 edits 2 legend { '.': empty, 'o': coin } """
o.
"""
var n: u8 = 0
var k0: t.Tile = t.empty
var k1: t.Tile = t.empty
scene S {
  every frame {
    n += 1
    if n == 2 {
      settile(lv, 0, 0, t.empty)
      settile(lv, 1, 0, t.coin)
    }
    if n == 4 { clear_edits(lv) }
    k0 = tile_at(lv, 0, 0)
    k1 = tile_at(lv, 1, 0)
  }
}
start S
"#;

#[test]
fn an_edits_map_no_scene_shows_agrees() {
    must_agree("editsunshown", UNSHOWN, &ticks(6));
}

/// A `cell 16` `edits` map past the hardware map is refused by both
/// executors, by the same name (05 ▸ Camera and streaming, Revision 1372;
/// the streamer's ring does not draw a logged `cell 16` cell); one within
/// the hardware map lowers and runs (leaf DDhKVq).
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_cell_16_edits_map_past_the_hardware_map_is_refused_by_both() {
    let wide = format!("{}\n{}", ".".repeat(20), ".".repeat(20));
    let src = |cell: &str, rows: &str| {
        format!(
            "game P {{ target: dmg, edition: 1 }}
tiles ts (e, w)
map m {cell} edits 4 legend {{ '.': e, '#': w }} \"\"\"
{rows}
\"\"\"
scene S {{
  map m
  settile(m, 1, 0, ts.w)
  loop {{ yield }}
}}
start S
"
        )
    };
    let parses = vec![ldh_syntax::check("p.ldh", &src("cell 16", &wide))];
    let checked = ldh_check::check(&parses);
    let e = ldh_lower::lower(&checked).expect_err("the lowering refuses it");
    let why = "a `cell 16` `edits` map past the hardware map";
    assert!(e.to_string().contains(why), "{e}");
    let interp = match ldh_interp::Interp::new(&checked) {
        Err(e) => e.to_string(),
        Ok(_) => panic!("the interpreter starts it"),
    };
    assert!(interp.contains(why), "{interp}");

    // The near misses: the same scene on a map the hardware map holds,
    // `cell 16`, and `cell 8` as wide.
    for (cell, rows) in [("cell 16", "....\n.###"), ("cell 8", wide.as_str())] {
        let parses = vec![ldh_syntax::check("p.ldh", &src(cell, rows))];
        let checked = ldh_check::check(&parses);
        ldh_lower::lower(&checked).unwrap_or_else(|e| panic!("{cell}: {e}"));
        ldh_interp::Interp::new(&checked).unwrap_or_else(|e| panic!("{cell}: {e}"));
    }
}

/// A `cell 16` `edits` map within the hardware map: `settile` through its
/// log (a cell already logged takes its new kind in place), leaving for a
/// scene that shows no map (where a third cell is logged, unqueued),
/// coming back (the picture drawn patched, four tiles a logged cell), and
/// `clear_edits`. Kinds: empty 0, coin 1, wall 2; `tile_at` and `props_at`
/// read the log.
const LOG16: &str = r#"game Edits16 { target: dmg, edition: 1 }
tiles t (empty, coin, wall)
tileprops t { solid: [wall], pickup: [coin] }
map lv cell 16 edits 3 legend { '.': empty, 'o': coin, '#': wall } """
oo..
....
"""
var n: u8 = 0
var k0: t.Tile = t.empty
var k1: t.Tile = t.empty
var k2: t.Tile = t.empty
var solid0: bool = false
var visits: u8 = 0
scene Level {
  map lv
  every frame {
    n += 1
    if visits == 0 {
      if n == 2 {
        settile(lv, 0, 0, t.empty)
        settile(lv, 1, 1, t.wall)
      }
      if n == 3 { settile(lv, 0, 0, t.wall) }
      if n == 5 { goto Away }
    } else {
      if n == 3 { clear_edits(lv) }
    }
    k0 = tile_at(lv, 0, 0)
    k1 = tile_at(lv, 1, 1)
    k2 = tile_at(lv, 2, 0)
    solid0 = props_at(lv, 0, 0).solid
  }
}
scene Away {
  every frame {
    n += 1
    if n == 7 { settile(lv, 2, 0, t.wall) }
    k0 = tile_at(lv, 0, 0)
    k2 = tile_at(lv, 2, 0)
    if n == 9 {
      visits = 1
      n = 0
      goto Level
    }
  }
}
start Level
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_cell_16_edits_log_agrees_across_scenes_and_its_clear() {
    must_agree("edits16log", LOG16, &ticks(20));
}

/// The hardware map under [`LOG16`]: cell (0, 0)'s four tiles at 0x9800 and
/// 0x9820, cell (1, 1)'s at 0x9842 and 0x9862, cell (2, 0)'s at 0x9804 and
/// 0x9824, each `first + 4 kind` to `+ 3`.
fn cells16() -> Vec<String> {
    let at = |a: u16| format!("u8[${a:04X}]");
    [0x9800u16, 0x9820, 0x9842, 0x9862, 0x9804, 0x9824]
        .iter()
        .flat_map(|&a| [at(a), at(a + 1)])
        .collect()
}

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_the_hardware_map_shows_a_cell_16_log_as_four_tiles() {
    // Tick 4: (0, 0) and (1, 1) wall, (2, 0) its data's empty. Tick 10:
    // the picture drawn patched on return, (2, 0) wall too. Tick 20:
    // every cell back to its data's kind: (0, 0) coin, the others empty.
    let rows = [(4, [2, 2, 0]), (10, [2, 2, 2]), (20, [1, 0, 0])];
    for (ticks, kinds) in rows {
        let Some((bytes, first)) = rom_bytes("edits16vram", LOG16, ticks, &cells16()) else {
            return;
        };
        // A cell's four bytes: its top row's pair, then its bottom row's.
        let want: Vec<u8> = kinds
            .iter()
            .flat_map(|&k| {
                let base = first + 4 * k;
                [base, base + 1, base + 2, base + 3]
            })
            .collect();
        assert_eq!(bytes, want, "after {ticks} ticks");
    }
}

/// A shown `edits` map wider than the hardware map is the camera
/// streamer's, which the backend builds now (leaf PScoJV; streamer.rs
/// compares it with the interpreter): it lowers, the map streamed along x
/// alone, keeping the camera though no code names it. (Until the
/// streamer, this test refused it by name.)
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_an_edits_map_past_the_hardware_map_is_streamed() {
    let row = ".".repeat(40);
    let src = format!(
        r#"game EditsWide {{ target: dmg, edition: 1 }}
tiles t (empty, coin)
map lv cell 8 edits 4 legend {{ '.': empty, 'o': coin }} """
{row}
{row}
"""
scene Level {{
  map lv
  loop {{ yield }}
}}
start Level
"#
    );
    let parses = vec![ldh_syntax::check("editswide.ldh", &src)];
    let checked = ldh_check::check(&parses);
    let lir = ldh_lower::lower(&checked).expect("lowers");
    let stream = lir.camera.and_then(|c| c.stream).expect("a streamer");
    assert_eq!(
        stream.maps,
        vec![Some(ldh_ir::lir::StreamMap {
            last: [Some(40 - 32), None],
            cell: 1,
        })]
    );
    assert_eq!(stream.due, 32, "one ring of 32 columns");
}

/// A `settile` of an `edits` map from a scene showing another map logs
/// the cell and queues nothing (MapEditQueue's `wMapShown` test, review
/// rv147's gap): the hardware map keeps the shown map's tile there.
const AWAY: &str = r#"game EditsAway { target: dmg, edition: 1 }
tiles t (empty, coin, wall)
map lv cell 8 edits 2 legend { '.': empty, 'o': coin, '#': wall } """
oooo
"""
map ot cell 8 legend { '.': empty, 'o': coin, '#': wall } """
....
"""
var n: u8 = 0
var k0: t.Tile = t.empty
scene Level {
  map lv
  every frame {
    n += 1
    if n == 2 { goto Other }
  }
}
scene Other {
  map ot
  every frame {
    n += 1
    if n == 4 { settile(lv, 0, 0, t.wall) }
    k0 = tile_at(lv, 0, 0)
  }
}
start Level
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_settile_of_a_map_another_scene_shows_queues_nothing() {
    must_agree("editsaway", AWAY, &ticks(8));
    let mut reads = top_row();
    reads.push("wVar_k0".to_owned());
    let Some((bytes, first)) = rom_bytes("editsawayvram", AWAY, 8, &reads) else {
        return;
    };
    let empty: Vec<u8> = [0, 0, 0, 0].iter().map(|k| first + k).collect();
    assert_eq!(bytes[..4], empty[..], "map ot's tiles, not lv's wall");
    assert_eq!(bytes[4], 2, "tile_at reads the logged wall");
}
