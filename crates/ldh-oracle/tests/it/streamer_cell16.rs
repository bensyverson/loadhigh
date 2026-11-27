//! A `cell 16` map longer than the hardware's 32 × 32 tile map streams on
//! both executors (Revision 1368, 05 ▸ Camera and streaming): its own grid
//! is in cells, each two by two tiles, so the ring holds 16 cells a side
//! and a due line is a map cell column or row. Each program is compared
//! with the interpreter by trace, tick by tick, and by the hardware tile
//! map's bytes, cell by cell, at chosen ticks.

use gbcli_protocol::Op;
use ldh_ir::Input;
use ldh_oracle::compare;
use ldh_oracle::gbcli::{Plan, Serve, Symbols, run_rom};

use crate::built_roms::build;
use crate::rv114_probes::{must_agree, ticks};
use crate::support::{Case, gbcli, interpret, workdir};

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
    program_in(cols, rows, "", rest)
}

/// [`program`] with the map's `storage` (`""`, `ram` or `edits N`).
pub(crate) fn program_in(cols: usize, rows: usize, storage: &str, rest: &str) -> String {
    format!(
        "game Stream16 {{ target: dmg, edition: 1 }}\ntiles ts (a, b, c, d)\nmap big cell 16 {storage} legend {{ 'a': a, 'b': b, 'c': c, 'd': d }} \"\"\"\n{}\n\"\"\"\n{rest}",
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

/// The ROM's hardware tile map after each tick count of `at`, run for
/// `input` (streamer.rs ▸ hardware_maps), and the map's first tile. None
/// with no gbcli.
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
    assert!(
        at.iter().all(|&k| k <= input.ticks),
        "{name}: a tick past the input"
    );
    let maps = crate::streamer::hardware_maps(&mut serve, &plan, &sym, at);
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
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_cell_16_map_scrolls_its_columns_as_the_interpreter() {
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
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_cell_16_map_scrolls_its_rows_as_the_interpreter() {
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
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_cell_16_map_scrolls_both_axes_as_the_interpreter() {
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
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_scene_that_places_the_camera_far_in_its_first_tick_agrees() {
    let src = program(40, 40, FAR);
    let at = every(5, 45, &[1, 2, 3, 21, 41, 44]);
    streams_as_the_interpreter("far16", &src, 45, &at);
}

/// The far corner of a 40 × 40-cell map placed in the start body: the
/// jump passes the whole ring on both axes, so the display-off tick
/// draws all 16 columns and all 16 rows, the most a `cell 16` first tick
/// can bring in, and still ends inside the boundary's frames (120; 10 before leaf ld7Mtd), since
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

/// A `ram` map of `cell 16` is streamed from its shadow as a ROM one is
/// (question 80 (4); leaf MbIu2X): the gather reads through the row table,
/// which a `ram` map points at its shadow. Cells written in the start
/// body (one outside the ring, one inside it) and while the camera runs,
/// one in the ring at its ring cell, one past it.
const RAM16: &str = "var t: u16 = 0
var k: ts.Tile = ts.a
scene Level {
  map big
  settile(big, 30, 3, ts.d)
  settile(big, 4, 2, ts.d)
  every frame {
    t += 1
    if t == 6 { settile(big, 10, 2, ts.b) }
    if t == 20 { settile(big, 25, 5, ts.c) }
    if t == 50 { settile(big, 3, 4, ts.d) }
    if t <= 40 { camera.x += 4 } else { camera.x -= 4 }
    k = tile_at(big, 30, 3)
  }
  wait 9999
}
start Level
";

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_cell_16_ram_map_streams_from_its_shadow_as_the_interpreter() {
    let src = program_in(40, 12, "ram", RAM16);
    let at = every(5, 80, &[1, 2, 3, 7, 21, 41, 51, 79]);
    streams_as_the_interpreter("ram16", &src, 80, &at);
}

/// A 40 × 40-cell map scrolled by (`dx`, `dy`) a tick for 60 ticks in a
/// scene that allows tearing, queueing two 128-glyph texts (274 charged
/// against B = 170) in each tick where `when` holds: groups over B tear,
/// allowed, and the backlog they leave squeezes the streamer's lines into
/// the room that is left, or blocks a tick's appends behind the drains
/// they ask for.
fn tearing(dx: u8, dy: u8, when: &str) -> String {
    let rest = format!(
        "var t: u16 = 0\nscene Level allow tear {{\n  map big\n  every frame {{\n    t += 1\n    if t <= 60 {{\n      camera.x += {dx}\n      camera.y += {dy}\n    }}\n    if {when} {{\n      text \"{a}\" at (0, 0)\n      text \"{b}\" at (0, 4)\n    }}\n  }}\n  wait 9999\n}}\nstart Level\n",
        a = "A".repeat(128),
        b = "B".repeat(128),
    );
    program(40, 40, &rest)
}

/// `source` agrees with the interpreter by trace for `n` ticks, having
/// torn at least once and, with `blocks`, blocked at least once.
fn tears_as_the_interpreter(name: &str, source: &str, n: u32, blocks: bool) {
    let Some(bin) = gbcli() else {
        eprintln!("skipped {name}: no gbcli (set LDH_GBCLI)");
        return;
    };
    let parses = vec![ldh_syntax::check(&format!("{name}.ldh"), source)];
    let checked = ldh_check::check(&parses);
    let lir = crate::built_roms::optimized(ldh_lower::lower(&checked).expect("lowers"));
    let asm = ldh_gb::emit(&lir).expect("emits");
    let layout = ldh_lower::layout_map(&lir);
    let work = workdir("streamer16", name);
    let Some(rom) = build(&bin, &work, name, &asm) else {
        return;
    };
    let sym = std::fs::read_to_string(rom.with_extension("sym")).expect("the ROM's .sym");
    let plan = Plan::new(&layout, &Symbols::parse(&sym)).expect("the lowered layout");
    let input = Input::from_json(&ticks(n)).unwrap();
    let mut serve = Serve::start(&bin, &work, Some((name, &rom))).expect("gbcli serve");
    let on_rom = run_rom(&mut serve, &plan, &input).expect("the ROM runs");
    let c = Case {
        name: name.into(),
        program: name.into(),
        input,
        layout,
    };
    let interp = interpret(&c, source);
    let v = compare(&interp, &on_rom, &plan.scope(), "rom");
    assert!(v.agrees(), "{name} diverges:\n{v}");
    let last = interp.last().and_then(|r| r.display).expect("a display");
    assert!(last.tear > 0, "{name}: no group tore: {last:?}");
    assert!(
        !blocks || last.blocked > 0,
        "{name}: no append blocked: {last:?}"
    );
}

/// Review rv229's suspicion (leaf 6oQVhC): the `cell 16` gather paths set
/// no tear flag, so a streamed group that tore would count as unallowed
/// on the ROM alone. Torn bursts every sixth tick leave a backlog the
/// streamer's diagonal lines must fit beside.
#[test]
#[ignore = "pre-release: leaf 6oQVhC's probe, which agrees"]
fn prerelease_a_cell_16_stream_beside_torn_bursts_agrees() {
    let src = tearing(2, 2, "t % 6 == 0");
    tears_as_the_interpreter("tear16burst", &src, 70, false);
}

/// Each of ticks 1 to `n`'s group as the ROM holds it at the tick's stop
/// (its `wTicks` write, after the streamer and before the publish): the
/// records it queued (`hPendingCount`) and its flags (`hTickFlags`). None
/// with no gbcli or RGBDS.
fn tick_groups(name: &str, source: &str, n: u32) -> Option<Vec<(u8, u8)>> {
    let bin = gbcli().or_else(|| {
        eprintln!("skipped {name}: no gbcli (set LDH_GBCLI)");
        None
    })?;
    let parses = vec![ldh_syntax::check(&format!("{name}.ldh"), source)];
    let checked = ldh_check::check(&parses);
    let lir = crate::built_roms::optimized(ldh_lower::lower(&checked).expect("lowers"));
    let asm = ldh_gb::emit(&lir).expect("emits");
    let layout = ldh_lower::layout_map(&lir);
    let work = workdir("streamer16", name);
    let rom = build(&bin, &work, name, &asm)?;
    let sym = std::fs::read_to_string(rom.with_extension("sym")).expect("the ROM's .sym");
    let at = |label: &str| {
        let line = sym
            .lines()
            .find(|l| l.split_once(' ').is_some_and(|(_, n)| n.trim() == label))
            .unwrap_or_else(|| panic!("{name}: no {label} in the .sym"));
        let (_, addr) = line.split_once(':').expect("a `BB:AAAA` address");
        format!("u8[${}]", &addr[..4])
    };
    let reads = vec![at("hPendingCount"), at("hTickFlags")];
    let plan = Plan::new(&layout, &Symbols::parse(&sym)).expect("the lowered layout");
    let mut serve = Serve::start(&bin, &work, Some((name, &rom))).expect("gbcli serve");
    serve.call(Op::Run(plan.ready())).unwrap();
    let mut out = Vec::new();
    for tick in 0..n {
        serve
            .call(Op::Run(plan.boundary(tick, Vec::new(), &[]).unwrap()))
            .unwrap();
        let body = serve
            .call(Op::Read(gbcli_protocol::ReadArgs {
                reads: reads.clone(),
                since: None,
                allow_uninit: false,
            }))
            .unwrap();
        let v: Vec<u8> = body
            .reads
            .unwrap()
            .iter()
            .map(|r| r.value.expect("a byte") as u8)
            .collect();
        out.push((v[0], v[1]));
    }
    Some(out)
}

/// queue.asm's group flag for `allow tear` (GROUP_ALLOW_TEAR).
const GROUP_ALLOW_TEAR: u8 = 1;

/// A streamed line's records opt the tick's group in to tearing in a
/// scene that allows it, as every write of the scene's does and as the
/// interpreter's streamer does (stream_lines.rs ▸ catch_up), whatever the
/// map's cell: the group header's flag, which no trace field shows while
/// no streamed group tears (leaf 6oQVhC; review rv229). The only writes
/// here are the streamer's, so a group the ROM queues is the streamer's;
/// without `allow tear` none is opted in.
#[test]
#[ignore = "pre-release: leaf 6oQVhC's probe of a flag no trace shows"]
fn prerelease_a_streamed_group_opts_in_to_tearing_on_either_cell() {
    let scene_on = |allow: &str, axis: &str| {
        format!(
            "scene Level{allow} {{\n  map big\n  every frame {{ camera.{axis} += 4 }}\n  wait 9999\n}}\nstart Level\n"
        )
    };
    let scene = |allow: &str| scene_on(allow, "x");
    let cell8 = |rest: &str| {
        format!(
            "game Stream8 {{ target: dmg, edition: 1 }}\ntiles ts (a, b, c, d)\nmap big cell 8 legend {{ 'a': a, 'b': b, 'c': c, 'd': d }} \"\"\"\n{}\n\"\"\"\n{rest}",
            pattern(80, 24)
        )
    };
    let cases = [
        ("optin16", program(40, 12, &scene(" allow tear")), true),
        (
            "optin16rows",
            program(12, 40, &scene_on(" allow tear", "y")),
            true,
        ),
        ("optin8", cell8(&scene(" allow tear")), true),
        ("optout16", program(40, 12, &scene("")), false),
    ];
    for (name, src, allow) in cases {
        let Some(groups) = tick_groups(name, &src, 40) else {
            return;
        };
        // Tick 1 is power-on's, display off: its lines go straight to the map.
        let queued: Vec<_> = groups.iter().skip(1).filter(|(n, _)| *n > 0).collect();
        assert!(
            !queued.is_empty(),
            "{name}: the streamer queued nothing: {groups:?}"
        );
        for (k, &(n, flags)) in groups.iter().enumerate().skip(1) {
            if n > 0 {
                assert_eq!(
                    flags & GROUP_ALLOW_TEAR != 0,
                    allow,
                    "{name}: tick {}'s group of {n} records, flags {flags:#04x}",
                    k + 1
                );
            }
        }
    }
}

/// The same with the texts queued every tick from 3 to 14, so the backlog
/// passes the lane's ring and the ticks' appends block, before it drains.
#[test]
#[ignore = "pre-release: leaf 6oQVhC's probe, which agrees"]
fn prerelease_a_cell_16_stream_behind_a_blocked_backlog_agrees() {
    let src = tearing(2, 1, "t >= 3 && t <= 14");
    tears_as_the_interpreter("tear16block", &src, 70, true);
}
