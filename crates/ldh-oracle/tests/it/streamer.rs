//! Leaf PScoJV: the camera streamer on the ROM (05 ▸ Camera and
//! streaming, Revision 567; 04 §7 ▸ Camera). A `cell 8` map longer than
//! the hardware's 32 × 32 tile map on an axis, ROM or `edits`, is held
//! there as a ring of 32 lines, which follows the camera last in phase 6;
//! the lines it gains are queued in the room the tick's other writes
//! leave, split where it ends, and whole on a display-off tick. Each
//! program is compared with the interpreter (crates/ldh-interp/src/
//! stream_lines.rs) twice: by trace, and by the hardware tile map's bytes,
//! cell by cell, at chosen ticks.

use gbcli_protocol::{Op, RunArgs};
use ldh_ir::Input;
use ldh_oracle::gbcli::{Plan, Serve, Symbols};

use crate::built_roms::build;
use crate::rv114_probes::{must_agree, ticks};
use crate::support::{gbcli, workdir};

/// The first hardware tile map.
const MAP0: u16 = 0x9800;

/// A `cols` × `rows` map over tiles `a` to `d`, each cell's kind a
/// function of its column and row that tells lines 32 apart, so a cell
/// drawn at the wrong line of the ring shows.
fn pattern(cols: usize, rows: usize) -> String {
    (0..rows)
        .map(|r| {
            (0..cols)
                .map(|c| ['a', 'b', 'c', 'd'][(7 * c + 3 * r + c / 32 + 2 * (r / 32)) % 4])
                .collect::<String>()
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// A program of map `big`, `cols` × `rows`, `storage` (`""` or `edits
/// N`), then `rest`.
pub(crate) fn program(cols: usize, rows: usize, storage: &str, rest: &str) -> String {
    format!(
        "game Stream {{ target: dmg, edition: 1 }}\ntiles ts (a, b, c, d)\nmap big cell 8 {storage} legend {{ 'a': a, 'b': b, 'c': c, 'd': d }} \"\"\"\n{}\n\"\"\"\n{rest}",
        pattern(cols, rows)
    )
}

/// The interpreter's hardware tile map after each tick count of `at`: each
/// cell's kind, None where no map tile has landed, in `at`'s order. One run
/// of the interpreter, read where each count falls.
fn interp_maps(source: &str, at: &[u32]) -> Vec<Vec<Option<u16>>> {
    let parses = vec![ldh_syntax::check("stream.ldh", source)];
    let checked = ldh_check::check(&parses);
    let mut run = ldh_interp::Interp::new(&checked).expect("starts");
    let mut counts: Vec<u32> = at.to_vec();
    counts.sort_unstable();
    counts.dedup();
    let mut maps = std::collections::BTreeMap::new();
    let mut done = 0;
    for k in counts {
        for _ in done..k {
            run.tick(&[]).expect("ticks");
        }
        done = k;
        let map: Vec<Option<u16>> = (0..1024).map(|i| run.tile_kind_at(MAP0 + i)).collect();
        maps.insert(k, map);
    }
    at.iter().map(|k| maps[k].clone()).collect()
}

/// The ROM's hardware tile map after each tick count of `at`, run for
/// `input` ([`hardware_maps`]), with the first tile of the map's kinds;
/// None with no gbcli.
fn rom_maps(name: &str, source: &str, input: &Input, at: &[u32]) -> Option<(Vec<Vec<u8>>, u8)> {
    let bin = gbcli().or_else(|| {
        eprintln!("skipped {name}: no gbcli (set LDH_GBCLI)");
        None
    })?;
    let parses = vec![ldh_syntax::check(&format!("{name}.ldh"), source)];
    let checked = ldh_check::check(&parses);
    let lir = crate::built_roms::optimized(ldh_lower::lower(&checked).expect("lowers"));
    let first = lir.maps[0].first_tile;
    let asm = ldh_gb::emit(&lir).expect("emits");
    let work = workdir("streamer", name);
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
    Some((hardware_maps(&mut serve, &plan, &sym, at), first))
}

/// Where the ROM reaches what the interpreter holds after k ticks, from
/// the stop after tick k - 1: tick k's start in MainLoop, past the frame's
/// drain and a new scene's picture; or a cut's body, past CutBetween's
/// landing of the armed tick's frame and of the lines it left due, which
/// the interpreter's armed tick flushes. Whichever comes first.
const TICK_STARTS: [&str; 2] = ["MainLoop.begin", "CutBetween.body"];

/// The frames from the stop after tick k - 1 to [`TICK_STARTS`]: the
/// VBlank that takes the tick's frame, and with the display off its flush,
/// a new scene's picture, or the lines a cut's armed tick left due.
const START_FRAMES: u64 = 10;

/// The first hardware tile map (1,024 bytes) of the ROM `serve` runs from
/// its ready stop, as the interpreter's screen holds it after each tick
/// count k of `at` (each at least 1), in `at`'s order.
///
/// The interpreter's k ticks end with tick k - 1's drain, a goto's scene
/// picture landed in its phase 5 (lifecycle.rs ▸ goto_now); a cut body
/// between ticks k - 1 and k runs at the start of its next tick (cut.rs ▸
/// between). So the ROM is read past the stop after tick k - 1 (its
/// `wTicks` write) and past the frame's drain (the VBlank's, or with the
/// display off FlushPublished's, then ScenePicture's, or CutBetween's
/// landing of what the armed tick left due), but before the cut body and
/// before any write of tick k: a display-off tick writes its
/// streamed lines straight to the map (06 ▸ Budgets, Revision 1450). The
/// stop after tick k, the reading before, already held tick k's direct
/// writes and a body's (leaf 8zxx6Z).
pub(crate) fn hardware_maps(serve: &mut Serve, plan: &Plan, sym: &str, at: &[u32]) -> Vec<Vec<u8>> {
    assert!(
        at.iter().all(|&k| k >= 1),
        "no tick begins before power-on's"
    );
    let until = tick_start(sym);
    let words: Vec<String> = (0..512)
        .map(|i| format!("u16[${:04X}]", MAP0 + 2 * i))
        .collect();
    let last = at.iter().copied().max().unwrap_or(0);
    let mut maps = std::collections::BTreeMap::new();
    for tick in 0..last {
        serve
            .call(Op::Run(plan.boundary(tick, Vec::new(), &[]).unwrap()))
            .unwrap();
        if !at.contains(&(tick + 1)) {
            continue;
        }
        let args = RunArgs {
            until: Some(until.clone()),
            frames: Some(START_FRAMES),
            read: words.clone(),
            ..RunArgs::default()
        };
        let body = serve.call(Op::Run(args)).unwrap();
        // A miss would read the map wherever the frames ran out, inside
        // tick k, and compare the wrong picture (review rv256 F1).
        let stopped = body.stop.as_ref().map(|s| &s.reason);
        assert!(
            matches!(stopped, Some(gbcli_protocol::StopReason::Predicate { .. })),
            "the map read before tick {} did not reach {TICK_STARTS:?}: {stopped:?}",
            tick + 1
        );
        let reads = body.reads.unwrap();
        let map: Vec<u8> = reads
            .iter()
            .flat_map(|r| {
                let w = r.value.expect("a word") as u16;
                [w as u8, (w >> 8) as u8]
            })
            .collect();
        maps.insert(tick + 1, map);
    }
    at.iter().map(|k| maps[k].clone()).collect()
}

/// The `until` that holds at [`TICK_STARTS`]' first instruction, each a
/// ROM0 label, so `pc` names it whatever bank is mapped; CutBetween only
/// in a program with a cut (cut.asm).
fn tick_start(sym: &str) -> String {
    let address = |name: &str| {
        let at = sym.lines().find_map(|l| {
            let (at, n) = l.split_once(' ')?;
            (n.trim() == name).then(|| at.to_owned())
        })?;
        let (bank, addr) = at.split_once(':').expect("a `BB:AAAA` address");
        let addr = u16::from_str_radix(addr, 16).expect("a hex address");
        assert!(bank == "00" && addr < 0x4000, "{name} is not in ROM0: {at}");
        Some(format!("pc == ${addr:04X}"))
    };
    let [begin, cut] = TICK_STARTS;
    let begin = address(begin).expect("a streamed program has a write queue: MainLoop.begin");
    match address(cut) {
        Some(c) => format!("{begin} || {c}"),
        None => begin,
    }
}

/// `source` agrees with the interpreter by trace for `n` ticks, and its
/// hardware tile map with the interpreter's at each tick of `at`: every
/// cell the interpreter has drawn a map tile in holds that tile.
pub(crate) fn streams_as_the_interpreter(name: &str, source: &str, n: u32, at: &[u32]) {
    // must_agree's work folder is shared by name across the oracle's modules.
    must_agree(&format!("stream-{name}"), source, &ticks(n));
    let input = Input::from_json(&ticks(n)).unwrap();
    let Some((maps, first)) = rom_maps(name, source, &input, at) else {
        return;
    };
    let mut wrong = Vec::new();
    for ((&k, rom), want) in at.iter().zip(&maps).zip(interp_maps(source, at)) {
        let drawn = want.iter().filter(|w| w.is_some()).count();
        assert!(drawn > 0, "{name}: no map tile after {k} ticks");
        for (i, w) in want.iter().enumerate() {
            if let Some(kind) = w
                && rom[i] != first + *kind as u8
            {
                wrong.push(format!(
                    "after {k} ticks, cell ({}, {}): ROM tile {}, interpreter kind {kind}",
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
pub(crate) fn every(step: u32, n: u32, extra: &[u32]) -> Vec<u32> {
    let mut v: Vec<u32> = (1..n).filter(|t| t % step == 0).collect();
    v.extend_from_slice(extra);
    v.sort_unstable();
    v.dedup();
    v
}

/// A 64 × 18 ROM map scrolled right at 3 px a tick to its end (the camera
/// held at 352), then back at 5 px a tick to 0.
const WIDE_SCROLL: &str = "var t: u16 = 0
var seen: px = 0
scene Level {
  map big
  every frame {
    t += 1
    if t <= 125 { camera.x += 3 } else { camera.x -= 5 }
    seen = camera.x
  }
  wait 9999
}
start Level
";

#[test]
#[ignore = "pre-release: about 1.2 s alone; a_map_wide_and_tall_streams_both_axes_as_the_interpreter keeps columns warm"]
fn prerelease_a_wide_rom_map_scrolled_right_and_back_streams_as_the_interpreter() {
    let src = program(64, 18, "", WIDE_SCROLL);
    streams_as_the_interpreter("wide", &src, 210, &every(15, 210, &[1, 2, 3, 124, 126]));
}

/// A 20 × 64 map scrolled down at 3 px a tick and back up at 4.
const TALL_SCROLL: &str = "var t: u16 = 0
scene Level {
  map big
  every frame {
    t += 1
    if t <= 130 { camera.y += 3 } else { camera.y -= 4 }
  }
  wait 9999
}
start Level
";

#[test]
#[ignore = "pre-release: about 1.3 s alone; a_map_wide_and_tall_streams_both_axes_as_the_interpreter keeps rows warm"]
fn prerelease_a_tall_map_streams_its_rows_as_the_interpreter() {
    let src = program(20, 64, "", TALL_SCROLL);
    streams_as_the_interpreter("tall", &src, 240, &every(15, 240, &[1, 2, 131]));
}

/// A 48 × 48 map scrolled diagonally and back, so rows wrap the hardware
/// row (two entries) and 32-row columns split over ticks.
const BOTH_SCROLL: &str = "var t: u16 = 0
scene Level {
  map big
  every frame {
    t += 1
    if t <= 70 {
      camera.x += 2
      camera.y += 3
    } else if t <= 140 {
      camera.x -= 3
      camera.y -= 2
    }
  }
  wait 9999
}
start Level
";

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_map_wide_and_tall_streams_both_axes_as_the_interpreter() {
    let src = program(48, 48, "", BOTH_SCROLL);
    streams_as_the_interpreter("both", &src, 160, &every(10, 160, &[1, 2, 71, 141]));
}

/// An `edits` map: a settile in the ring and one past it (logged, drawn
/// when its column streams in), then settiles on columns the ring has
/// left and on one it holds, the scroll back and out again, and a clear
/// whose cells the ring holds are queued back and the rest drawn from the
/// data when their columns come in.
const EDITS_SCROLL: &str = "var t: u16 = 0
var k50: ts.Tile = ts.a
var k3: ts.Tile = ts.a
scene Level {
  map big
  every frame {
    t += 1
    if t == 2 {
      settile(big, 3, 2, ts.d)
      settile(big, 50, 3, ts.d)
    }
    if t > 5 && t <= 60 { camera.x += 4 }
    if t == 70 {
      settile(big, 52, 4, ts.a)
      settile(big, 3, 2, ts.b)
    }
    if t > 80 && t <= 135 { camera.x -= 4 }
    if t == 140 { settile(big, 50, 5, ts.c) }
    if t > 145 && t <= 200 { camera.x += 4 }
    if t == 210 { clear_edits(big) }
    if t > 215 && t <= 270 { camera.x -= 4 }
    k50 = tile_at(big, 50, 3)
    k3 = tile_at(big, 3, 2)
  }
  wait 9999
}
start Level
";

#[test]
#[ignore = "pre-release: about 1.6 s alone; an_edits_maps_picture_draws_the_logged_cells_the_ring_holds keeps a streamed edits log warm"]
fn prerelease_an_edits_map_streams_its_log_as_the_interpreter() {
    let src = program(64, 18, "edits 8", EDITS_SCROLL);
    let at = every(20, 290, &[3, 4, 71, 72, 141, 211, 212, 289]);
    streams_as_the_interpreter("edits", &src, 290, &at);
}

/// An `edits` map's log drawn by its scene's picture when the scene comes
/// back: only the cells in the ring's first 32 columns (column 40's
/// would land a row down at column 8), the rest when their columns come
/// in; a scene with no map queues no cell of it.
const EDITS_RETURN: &str = "var t: u16 = 0
scene Level {
  map big
  every frame {
    t += 1
    if t == 2 {
      settile(big, 40, 2, ts.d)
      settile(big, 5, 1, ts.d)
    }
    if t == 4 { goto Away }
    if t > 12 && t <= 50 { camera.x += 3 }
  }
  wait 9999
}
scene Away {
  every frame {
    t += 1
    if t == 6 { settile(big, 9, 4, ts.c) }
    if t == 8 { goto Level }
  }
}
start Level
";

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_an_edits_maps_picture_draws_the_logged_cells_the_ring_holds() {
    let src = program(64, 18, "edits 8", EDITS_RETURN);
    streams_as_the_interpreter("editsback", &src, 60, &every(5, 60, &[3, 4, 9, 10, 11]));
}

/// A scene's map chosen at its start from an array, a narrow map the
/// hardware map holds whole, then the wide one, streamed, then the narrow
/// one again, which is not: the streamer's map is the chosen handle's.
const CHOSEN: &str = "map small cell 8 legend { 'a': a, 'b': b } \"\"\"
abababababababababab
babababababababababa
\"\"\"
let LEVELS = [small, big]
var level: u8 = 0
var visits: u8 = 0
scene Level {
  map LEVELS[level]
  n: u8 = 0
  loop {
    n += 1
    camera.x += 5
    if n == 40 {
      visits += 1
      level = visits % 2
      goto Level
    }
    yield
  }
}
start Level
";

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_chosen_map_streams_when_it_is_the_wide_one() {
    let src = program(64, 18, "", CHOSEN);
    streams_as_the_interpreter("chosen", &src, 125, &every(6, 125, &[41, 42, 43, 82, 83]));
}

/// A `goto` into a scene showing a wide map, whose first tick, display
/// off, moves the camera 200 px: the implicit cut's draw of lines 0 to
/// 31, then every gained column queued whole; back to a scene with no
/// map and in again, the ring starting over.
const GOTO: &str = "var visits: u8 = 0
scene Title {
  text \"GO\" at (1, 1)
  wait 3
  goto Level
}
scene Level {
  map big
  n: u8 = 0
  camera = (200, 0)
  loop {
    n += 1
    camera.x -= 4
    if n == 30 {
      visits += 1
      if visits < 2 { goto Title }
    }
    yield
  }
}
start Title
";

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_goto_into_a_wide_map_draws_it_whole_as_the_interpreter() {
    let src = program(64, 18, "", GOTO);
    streams_as_the_interpreter("goto", &src, 90, &every(6, 90, &[5, 6, 7, 8, 40, 41, 42]));
}

/// GOTO read at the new scene's first tick, 4, which runs with the
/// display off and writes the 200 px jump's columns straight to the
/// hardware map: after 4 ticks the interpreter holds the scene's picture
/// alone, so the ROM's is read before tick 4 begins, not at its end (leaf
/// 8zxx6Z).
#[test]
fn a_goto_into_a_wide_map_agrees_at_the_new_scenes_first_tick() {
    let src = program(64, 18, "", GOTO);
    streams_as_the_interpreter("goto-first", &src, 8, &[4, 5, 6]);
}

/// A 64 × 64 map whose columns, 32 rows each (192 charged, past the
/// room), split across ticks at 6 px a tick, then a jump of the camera
/// down that gains seven rows at once, each wrapping the hardware row,
/// queued over several ticks and split where the room ends.
const FAST: &str = "var t: u16 = 0
scene Level {
  map big
  every frame {
    t += 1
    if t <= 20 { camera.x += 6 }
    if t == 30 { camera.y = 100 }
    if t == 40 { camera.y += 48 }
    if t > 50 && t <= 70 { camera.x -= 6 }
  }
  wait 9999
}
start Level
";

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_fast_scroll_splits_its_lines_across_ticks_as_the_interpreter() {
    let src = program(64, 64, "", FAST);
    let at: Vec<u32> = (1..90).collect();
    streams_as_the_interpreter("fast", &src, 90, &at);
}

/// The map read is keyed to the next tick's start, not to where the last
/// `wTicks` stop landed. Picture-invariant work of a few M-cycles does not
/// move it (leaf LNiXGK).
#[test]
#[ignore = "pre-release: two ROM builds, traces and hardware-map reads"]
fn prerelease_hardware_maps_agree_at_two_tick_costs() {
    for shift in [5, 6] {
        let rest = format!(
            "var spin: u16 = 0
proc burn(n: u16) {{
  for i in 0..n {{ spin +%= 1 }}
}}
scene Level {{
  map big
  loop {{
    burn({shift})
    camera.x += 3
    yield
  }}
}}
start Level
"
        );
        let src = program(40, 18, "", &rest);
        let name = format!("map-stop-{shift}");
        streams_as_the_interpreter(&name, &src, 10, &[2, 3, 4, 5, 6, 7, 8]);
    }
}

/// A `ram` map past the hardware map is the streamer's ring too (question
/// 80 (4); leaf MbIu2X, streamer_ram.rs): a camera over one lowers.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_camera_over_a_ram_map_past_the_hardware_map_lowers() {
    let src = program(
        40,
        18,
        "ram",
        "scene S {\n  map big\n  loop {\n    camera.x += 1\n    yield\n  }\n}\nstart S\n",
    );
    let parses = vec![ldh_syntax::check("ramwide.ldh", &src)];
    let checked = ldh_check::check(&parses);
    ldh_lower::lower(&checked).expect("lowers");
}

/// A `cell 8` map's far corner placed in the start body: the jump passes
/// the whole ring on both axes, so the display-off tick draws all 32
/// columns and all 32 rows, the most a first tick can bring in, inside
/// the boundary's frames (120; 10 before leaf ld7Mtd), since a display-off tick writes its lines
/// straight to the hardware map (06 ▸ Budgets, Revision 1450).
const CORNER: &str = "var t: u16 = 0
scene Level {
  map big
  camera = (352, 368)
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
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_scene_that_places_the_camera_in_the_far_corner_in_its_first_tick_agrees() {
    let src = program(64, 64, "", CORNER);
    streams_as_the_interpreter("corner", &src, 25, &every(5, 25, &[1, 2, 3, 21, 24]));
}
