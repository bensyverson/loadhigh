//! A `cell 16` map longer than the hardware's 32 × 32 tile map streams on
//! both executors (Revision 1368, 05 ▸ Camera and streaming): its own grid
//! is in cells, each two by two tiles, so the ring holds 16 cells a side
//! and a due line is a map cell column or row. Each program is compared
//! with the interpreter by trace, tick by tick, and by the hardware tile
//! map's bytes, cell by cell, at chosen ticks.

use gbcli_protocol::Op;
use ldh_ir::Input;
use ldh_oracle::gbcli::{Plan, Serve, Symbols};

use crate::built_roms::build;
use crate::rv114_probes::{must_agree, ticks};
use crate::support::{gbcli, workdir};

/// The first hardware tile map.
const MAP0: u16 = 0x9800;

/// A `cols` × `rows` cell map over tiles `a` to `d`, each cell's kind a
/// function of its column and row that tells 16 cells apart.
fn pattern(cols: usize, rows: usize) -> String {
    (0..rows)
        .map(|r| {
            (0..cols)
                .map(|c| ['a', 'b', 'c', 'd'][(5 * c + 3 * r + c / 16 + r / 16) % 4])
                .collect::<String>()
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// A program of `cell 16` map `big`, `cols` × `rows` cells, then `rest`.
pub(crate) fn program(cols: usize, rows: usize, rest: &str) -> String {
    format!(
        "game Stream16 {{ target: dmg, edition: 1 }}\ntiles ts (a, b, c, d)\nmap big cell 16 legend {{ 'a': a, 'b': b, 'c': c, 'd': d }} \"\"\"\n{}\n\"\"\"\n{rest}",
        pattern(cols, rows)
    )
}

/// The interpreter's hardware tile map after `n` ticks: each cell's tile
/// `first + 4 kind + tile` (its kind and which of the cell's four tiles),
/// None where no map tile has landed.
fn interp_map(source: &str, n: u32, first: u16) -> Vec<Option<u16>> {
    let parses = vec![ldh_syntax::check("stream16.ldh", source)];
    let checked = ldh_check::check(&parses);
    let mut run = ldh_interp::Interp::new(&checked).expect("starts");
    for _ in 0..n {
        run.tick(&[]).expect("ticks");
    }
    (0..1024)
        .map(|i| {
            run.tile_kind_and_tile_at(MAP0 + i)
                .map(|(kind, tile)| first + 4 * kind + u16::from(tile))
        })
        .collect()
}

/// The ROM's hardware tile map at each of `at`'s boundaries, run for
/// `input`, and the map's first tile. None with no gbcli.
fn rom_maps(name: &str, source: &str, input: &Input, at: &[u32]) -> Option<(Vec<Vec<u8>>, u16)> {
    let bin = gbcli().or_else(|| {
        eprintln!("skipped {name}: no gbcli (set LDH_GBCLI)");
        None
    })?;
    let parses = vec![ldh_syntax::check(&format!("{name}.ldh"), source)];
    let checked = ldh_check::check(&parses);
    let lir = crate::built_roms::optimized(ldh_lower::lower(&checked).expect("lowers"));
    let first = lir.maps[0].first_tile;
    let asm = ldh_gb::emit(&lir).expect("emits");
    let work = workdir("streamer16", name);
    let rom = build(&bin, &work, name, &asm)?;
    let layout = ldh_lower::layout_map(&lir);
    let sym = std::fs::read_to_string(rom.with_extension("sym")).unwrap();
    let plan = Plan::new(&layout, &Symbols::parse(&sym)).unwrap();
    let mut serve = Serve::start(&bin, &work, Some((name, &rom))).unwrap();
    serve.call(Op::Run(plan.ready())).unwrap();
    let words: Vec<String> = (0..512)
        .map(|i| format!("u16[${:04X}]", MAP0 + 2 * i))
        .collect();
    let mut maps = Vec::new();
    for tick in 0..input.ticks {
        let mut args = plan.boundary(tick, Vec::new(), &[]).unwrap();
        let want = at.contains(&tick);
        if want {
            args.read.extend(words.iter().cloned());
        }
        let body = serve.call(Op::Run(args)).unwrap();
        if want {
            let reads = body.reads.unwrap();
            let tail = &reads[reads.len() - 512..];
            maps.push(
                tail.iter()
                    .flat_map(|r| {
                        let w = r.value.expect("a word") as u16;
                        [w as u8, (w >> 8) as u8]
                    })
                    .collect(),
            );
        }
    }
    Some((maps, u16::from(first)))
}

/// `source` agrees with the interpreter by trace for `n` ticks, and its
/// hardware tile map with the interpreter's at each tick of `at`.
pub(crate) fn streams_as_the_interpreter(name: &str, source: &str, n: u32, at: &[u32]) {
    // must_agree's work folder is shared by name across the oracle's modules.
    must_agree(&format!("stream16-{name}"), source, &ticks(n));
    let input = Input::from_json(&ticks(n)).unwrap();
    let Some((maps, first)) = rom_maps(name, source, &input, at) else {
        return;
    };
    let mut wrong = Vec::new();
    for (&k, rom) in at.iter().zip(&maps) {
        let want = interp_map(source, k, first);
        let drawn = want.iter().filter(|w| w.is_some()).count();
        assert!(drawn > 0, "{name}: no map tile after {k} ticks");
        for (i, w) in want.iter().enumerate() {
            if let Some(tile) = w
                && rom[i] != *tile as u8
            {
                wrong.push(format!(
                    "after {k} ticks, cell ({}, {}): ROM tile {}, interpreter {tile}",
                    i % 32,
                    i / 32,
                    rom[i]
                ));
            }
        }
    }
    assert!(
        wrong.is_empty(),
        "{name}: {} cells differ (first tile {first}):\n{}",
        wrong.len(),
        wrong[..wrong.len().min(20)].join("\n")
    );
}

/// Every `step`th tick below `n`, and `extra`.
fn every(step: u32, n: u32, extra: &[u32]) -> Vec<u32> {
    let mut v: Vec<u32> = (1..n).filter(|t| t % step == 0).collect();
    v.extend_from_slice(extra);
    v.sort_unstable();
    v.dedup();
    v
}

/// A 40 × 12-cell map (80 × 24 tiles: ringed on x only) scrolled right 4 px
/// a tick to its end and back.
const WIDE: &str = "var t: u16 = 0
scene Level {
  map big
  every frame {
    t += 1
    if t <= 40 { camera.x += 4 } else { camera.x -= 4 }
  }
  wait 9999
}
start Level
";

#[test]
fn a_cell_16_map_scrolls_its_columns_as_the_interpreter() {
    let src = program(40, 12, WIDE);
    let at = every(5, 80, &[1, 2, 3, 41, 79]);
    streams_as_the_interpreter("wide16", &src, 80, &at);
}

/// A 12 × 40-cell map (24 × 80 tiles: ringed on y only) scrolled down and
/// up: a cell row is two runs of two-byte pairs on each of its two rows.
const TALL: &str = "var t: u16 = 0
scene Level {
  map big
  every frame {
    t += 1
    if t <= 40 { camera.y += 4 } else { camera.y -= 4 }
  }
  wait 9999
}
start Level
";

#[test]
fn a_cell_16_map_scrolls_its_rows_as_the_interpreter() {
    let src = program(12, 40, TALL);
    let at = every(5, 80, &[1, 2, 3, 41, 79]);
    streams_as_the_interpreter("tall16", &src, 80, &at);
}

/// A 40 × 40-cell map (80 × 80 tiles: ringed on both axes) scrolled
/// diagonally at 4 px a tick and back at the reversal: columns wrap the
/// hardware row's 16-cell boundary, rows wrap the hardware map's rows, and
/// the line the ring gives up at the reversal is exactly one ring long from
/// the new start — where `DueCompact` once kept it. (That cost one line for
/// two ticks: crates/ldh-gb/src/stream.asm ▸ DueCompact's compare.)
const BOTH: &str = "var t: u16 = 0
scene Level {
  map big
  every frame {
    t += 1
    if t <= 30 {
      camera.x += 4
      camera.y += 4
    } else if t <= 60 {
      camera.x -= 4
      camera.y -= 4
    }
  }
  wait 9999
}
start Level
";

#[test]
fn a_cell_16_map_scrolls_both_axes_as_the_interpreter() {
    let src = program(40, 40, BOTH);
    let at = every(5, 65, &[1, 2, 3, 31, 32, 61, 64]);
    streams_as_the_interpreter("both16", &src, 65, &at);
}

/// A scene places the camera far into the map in its start body, whose
/// tick is the display-off flush: every ring line the jump brings in is
/// drawn whole, so the jump is legal there and the ring's lead applies
/// from the next tick (04 §7 ▸ Camera, Revision 1367; 05 ▸ Camera and
/// streaming, Revision 1363). The save-continue shape examples/rpg's
/// Overworld now uses. The jump is along x alone, 12 of the ring's 16
/// cells, six columns past what the ring's lead could have absorbed: the
/// display-off tick draws all twelve. (Twelve was the widest that fit the
/// boundary's 10 frames while the lines were queued; CORNER below jumps
/// the whole ring since they are written straight, Revision 1450.)
const FAR: &str = "var t: u16 = 0
scene Level {
  map big
  camera.x = 240
  every frame {
    t += 1
    if t <= 20 {
      camera.x += 2
      camera.y += 1
    } else {
      camera.x -= 2
      camera.y -= 1
    }
  }
  wait 9999
}
start Level
";

#[test]
fn a_scene_that_places_the_camera_far_in_its_first_tick_agrees() {
    let src = program(40, 40, FAR);
    let at = every(5, 45, &[1, 2, 3, 21, 41, 44]);
    streams_as_the_interpreter("far16", &src, 45, &at);
}

/// The far corner of a 40 × 40-cell map placed in the start body: the
/// jump passes the whole ring on both axes, so the display-off tick
/// draws all 16 columns and all 16 rows, the most a `cell 16` first tick
/// can bring in, and still ends inside the boundary's 10 frames, since
/// a display-off tick writes its lines straight to the hardware map
/// (06 ▸ Budgets, Revision 1450). examples/rpg's Overworld after a
/// battle far into the map is the same flush, 14 columns and 2 rows of it
/// (its test R8).
const CORNER: &str = "var t: u16 = 0
scene Level {
  map big
  camera = (480, 496)
  every frame {
    t += 1
    if t <= 20 {
      camera.x -= 3
      camera.y -= 2
    }
  }
  wait 9999
}
start Level
";

#[test]
fn a_scene_that_places_the_camera_in_the_far_corner_in_its_first_tick_agrees() {
    let src = program(40, 40, CORNER);
    let at = every(5, 25, &[1, 2, 3, 21, 24]);
    streams_as_the_interpreter("corner16", &src, 25, &at);
}
