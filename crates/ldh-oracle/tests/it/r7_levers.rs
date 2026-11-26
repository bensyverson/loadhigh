//! Leaf euQLVc: R7's levers for the scroller (project/2026-11-19-r7-
//! scroller-levers.md). Two kinds of case. The cost cases profile one tick
//! of a small program under gbcli and bound what a routine costs a call or
//! a cell: deterministic cycle counts, not times. The agreement cases drive
//! the paths the levers made: a streamed column's cells queued as compact
//! records in one reservation, or one at a time where the tick's room in
//! the queue runs out (wrapping it); and `props_at` through a handle on
//! and off the map while its `edits` log fills, is cleared and fills again.

use gbcli_protocol::{Op, ProfileArgs};
use ldh_oracle::gbcli::{Plan, Serve, Symbols};

use crate::built_roms::build;
use crate::rv114_probes::{must_agree, ticks};
use crate::streamer::{every, program, streams_as_the_interpreter};
use crate::support::{gbcli, workdir};

/// One profiled routine: (its label, its calls, its inclusive M).
type Row = (String, u64, u64);

/// Each tick from 1 to `last`'s profile of `source`'s ROM: (tick, its
/// rows). None with no gbcli.
fn profiles(name: &str, source: &str, last: u32) -> Option<Vec<(u32, Vec<Row>)>> {
    let bin = gbcli().or_else(|| {
        eprintln!("skipped {name}: no gbcli (set LDH_GBCLI)");
        None
    })?;
    let parses = vec![ldh_syntax::check(&format!("{name}.ldh"), source)];
    let checked = ldh_check::check(&parses);
    let lir = crate::built_roms::optimized(ldh_lower::lower(&checked).expect("lowers"));
    let asm = ldh_gb::emit(&lir).expect("emits");
    let work = workdir("r7-levers", name);
    let rom = build(&bin, &work, name, &asm)?;
    let layout = ldh_lower::layout_map(&lir);
    let sym = std::fs::read_to_string(rom.with_extension("sym")).unwrap();
    let plan = Plan::new(&layout, &Symbols::parse(&sym)).unwrap();
    let mut serve = Serve::start(&bin, &work, Some((name, &rom))).unwrap();
    serve.call(Op::Run(plan.ready())).unwrap();
    let mut out = Vec::new();
    for tick in 0..=last {
        let mut args = plan.boundary(tick, Vec::new(), &[]).unwrap();
        args.read = Vec::new();
        if tick > 0 {
            args.profile = Some(ProfileArgs { top: None });
        }
        let made = serve.call(Op::Run(args)).unwrap();
        if tick > 0 {
            let rows = made
                .profile
                .map(|p| p.routines)
                .unwrap_or_default()
                .into_iter()
                .filter(|r| r.calls > 0)
                .map(|r| (r.name.unwrap_or_default(), r.calls, r.inclusive_t / 4))
                .collect();
            out.push((tick, rows));
        }
    }
    Some(out)
}

/// Routine `name`'s (calls, inclusive M) in a tick's rows, if called.
fn routine(rows: &[Row], name: &str) -> Option<(u64, u64)> {
    rows.iter()
        .find(|r| r.0 == name)
        .map(|&(_, calls, m)| (calls, m))
}

/// A 64 × 18 map scrolled right at 2 px a tick: a column of 18 cells
/// every four ticks, in a room that holds it whole.
const SCROLL: &str = "scene Level {
  map big
  every frame { camera.x += 2 }
  wait 9999
}
start Level
";

/// The streamer's column: each cell one compact record, all reserved at
/// once where the tick's room holds them (Errata 89). As 18 one-byte
/// entries through QAppendTile a cell cost about 250 M; the bound is 70.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_streamed_columns_cells_cost_a_few_dozen_cycles_each() {
    let src = program(64, 18, "", SCROLL);
    let Some(ticks) = profiles("column-cost", &src, 40) else {
        return;
    };
    let columns: Vec<_> = ticks
        .iter()
        .filter_map(|(t, rows)| routine(rows, "StreamColumn").map(|c| (*t, c)))
        .collect();
    assert!(!columns.is_empty(), "no tick streamed a column");
    for (t, (_, m)) in columns {
        assert!(
            m <= 18 * 70,
            "tick {t}: the column's 18 cells cost {m} M, past 18 × 70"
        );
    }
}

/// The streamer's gather: the first tile added as each cell is read, not
/// in a pass over the run after (Errata 92). Gathering 18 cells cost
/// 572 M with the pass, 457 without; the bound is 500.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_streamed_lines_gather_adds_the_first_tile_as_it_reads() {
    let src = program(64, 18, "", SCROLL);
    let Some(ticks) = profiles("gather-cost", &src, 40) else {
        return;
    };
    let gathers: Vec<_> = ticks
        .iter()
        .filter_map(|(t, rows)| routine(rows, "StreamGather").map(|c| (*t, c)))
        .collect();
    assert!(!gathers.is_empty(), "no tick gathered a line");
    for (t, (_, m)) in gathers {
        assert!(
            m <= 500,
            "tick {t}: gathering 18 cells cost {m} M, past 500"
        );
    }
}

/// `props_at` through a handle (a map chosen from an array) on an `edits`
/// map with an empty log: one fused routine, the log's emptiness read
/// once (Errata 90). Through MapCell and MapPatch a read cost about 180 M;
/// the bound is 140.
#[test]
fn props_at_through_a_handle_costs_one_fused_read() {
    let src = r#"game PropsCost { target: dmg, edition: 1 }
tiles t (empty, wall)
tileprops t { solid: [wall] }
map a cell 8 edits 4 legend { '.': empty, '#': wall } """
....
####
"""
let LEVELS: map[1] = [a]
var level_no: u8 = 0
var hits: u8 = 0
fn level() -> map { return LEVELS[level_no] }
scene Play {
  map LEVELS[level_no]
  every frame {
    var c: i16 = 0
    while c < 4 max 4 {
      if props_at(level(), c, 1).solid { hits += 1 }
      c += 1
    }
  }
}
start Play
"#;
    let Some(ticks) = profiles("props-cost", src, 3) else {
        return;
    };
    let (_, rows) = ticks.last().unwrap();
    let (calls, m) = routine(rows, "MapPropsAt").expect("MapPropsAt is called");
    assert_eq!(calls, 4);
    assert!(m <= 4 * 140, "4 reads cost {m} M, past 4 × 140");
}

/// The spawn points' two walks of phase 5, with the state's pointer the
/// walk's register (Errata 91) and `PtAxis` reading its entry once with
/// the camera in HRAM (Errata 92): on tick 12, the camera moving,
/// spawn.rs's seven points cost at most 245 M a point for both walks
/// together (241 as built). With the pointer a word each step reloaded
/// they cost 312; with Errata 91 alone, 250.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_the_spawn_points_walks_cost_under_245_a_point() {
    let src = crate::spawns::WIDE.replace(
        "@ROWS@",
        &crate::spawns::rows(
            &[
                "..w..................ww.......r.........w.........r",
                "......................w",
            ],
            64,
            18,
        ),
    );
    let Some(ticks) = profiles("points-cost", &src, 12) else {
        return;
    };
    let (_, rows) = ticks.last().unwrap();
    let (_, despawn) = routine(rows, "PointsDespawn").expect("PointsDespawn is called");
    let (_, advance) = routine(rows, "PointsAdvance").expect("PointsAdvance is called");
    assert!(
        despawn + advance <= 7 * 245,
        "the walks cost {despawn} + {advance} M, past 7 × 245"
    );
}

/// `props_at` and `tile_at` through a handle, off the map on each side
/// and on it, as an `edits` log fills (its matching entry first, then
/// last of three), is cleared, and fills again; and through a handle
/// naming a map with no log beside it.
const PROPS: &str = r#"game PropsEdits { target: dmg, edition: 1 }
tiles t (empty, coin, wall, spike)
tileprops t { solid: [wall], pickup: [coin], hazard: [spike] }
map a cell 8 edits 4 legend { '.': empty, 'o': coin, '#': wall, '^': spike } """
oo.^
####
"""
map b cell 8 legend { '.': empty, 'o': coin, '#': wall, '^': spike } """
^^oo
#..#
"""
let LEVELS: map[2] = [a, b]
var level_no: u8 = 0
var n: u8 = 0
var bits: u16 = 0
var seen: u16 = 0
var k0: t.Tile = t.empty
var k1: t.Tile = t.empty
var k2: t.Tile = t.empty
var k3: t.Tile = t.empty
fn level() -> map { return LEVELS[level_no] }
fn bit(m: map, c: i16, r: i16) -> u16 {
  let p = props_at(m, c, r)
  var v: u16 = 0
  if p.solid { v += 1 }
  if p.pickup { v += 2 }
  if p.hazard { v += 4 }
  return v
}
scene Play {
  map LEVELS[level_no]
  every frame {
    n += 1
    if level_no == 0 {
      if n == 2 { settile(a, 3, 0, t.wall) }
      if n == 3 {
        settile(a, 0, 1, t.empty)
        settile(a, 1, 0, t.spike)
      }
      if n == 4 { settile(a, 3, 0, t.coin) }
      if n == 6 { clear_edits(a) }
      if n == 8 { settile(a, 1, 1, t.coin) }
      if n == 10 {
        n = 0
        level_no = 1
        goto Play
      }
    } else if n == 3 {
      n = 0
      level_no = 0
      goto Play
    }
    bits = bit(level(), -1, 0)
    bits = (bits << 3) + bit(level(), 4, 0)
    bits = (bits << 3) + bit(level(), 0, -1)
    bits = (bits << 3) + bit(level(), 0, 2)
    bits = (bits << 3) + bit(level(), 3, 0)
    seen = bit(level(), 1, 0)
    seen = (seen << 3) + bit(level(), 0, 1)
    seen = (seen << 3) + bit(level(), 1, 1)
    k0 = tile_at(level(), 3, 0)
    k1 = tile_at(level(), 1, 0)
    k2 = tile_at(level(), 0, 1)
    k3 = tile_at(level(), 1, 1)
  }
}
start Play
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_props_at_through_a_handle_agrees_on_and_off_the_map_as_the_log_fills_and_empties() {
    must_agree("r7-props", PROPS, &ticks(30));
}

/// Bursts of text below a 10-row map on two ticks in every 40, six
/// times, leave the queue's tail near its end (a 128-glyph text's entry,
/// 136 bytes, drains one a frame) while the camera scrolls right and its
/// columns wait for room. On the tick the backlog is only the burst's last
/// text, of L glyphs (L + 5 charged), the room is B less it and the
/// header, which holds several cells, but the queue's room before its end
/// does not hold their records in one piece, so each goes through
/// QReserve, which wraps the queue: the slow path (with it made to hang,
/// this case fails).
fn burst() -> String {
    let letters = |from: usize, len: usize| -> String {
        (0..len)
            .map(|i| char::from(b'A' + ((from + i) % 26) as u8))
            .collect()
    };
    let mut s = String::from(
        "var t: u16 = 0\nscene Level allow tear {\n  map big\n  every frame {\n    t += 1\n    camera.x += 2\n",
    );
    // The first tick: 4 + 5 × 136 + 72 = 756 bytes; the second, 4 + 136
    // + 8 + L, L = 60 to 110: the tail ends between 964 and 1,014 of the
    // queue's 1,024 bytes.
    for i in 0..6 {
        let tick = 20 + 40 * i;
        s += &format!("    if t == {tick} {{\n");
        for k in 0..5 {
            s += &format!(
                "      text \"{}\" at (0, {})\n",
                letters(k + i, 128),
                10 + 4 * k
            );
        }
        s += &format!("      text \"{}\" at (0, 30)\n", letters(i, 64));
        s += &format!("    }}\n    if t == {} {{\n", tick + 1);
        s += &format!("      text \"{}\" at (0, 10)\n", letters(i + 1, 128));
        s += &format!("      text \"{}\" at (0, 28)\n", letters(i, 60 + 10 * i));
        s += "    }\n";
    }
    s += "  }\n  wait 9999\n}\nstart Level\n";
    s
}

#[test]
#[ignore = "pre-release: about 3 s alone; a_streamed_columns_cells_cost_a_few_dozen_cycles_each keeps the column path warm"]
fn prerelease_a_column_queued_near_the_queues_end_agrees() {
    let src = program(64, 10, "", &burst());
    streams_as_the_interpreter("r7-burst", &src, 260, &every(1, 260, &[]));
}

/// A scene that allows tearing: its columns opt their group in, once a
/// column now, as each cell did.
const TEAR: &str = "var t: u16 = 0
scene Level allow tear {
  map big
  every frame {
    t += 1
    if t <= 30 { camera.x += 6 } else { camera.x -= 7 }
  }
  wait 9999
}
start Level
";

#[test]
#[ignore = "pre-release: about 1 s alone; streamer.rs's warm cases keep columns warm"]
fn prerelease_an_allow_tear_scenes_columns_agree() {
    let src = program(64, 40, "", TEAR);
    streams_as_the_interpreter("r7-tear", &src, 60, &every(3, 60, &[]));
}
