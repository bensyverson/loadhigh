//! A starved seamless tileset stream on the ROM against the interpreter (04
//! §7 ▸ Tile data under `seamless`; issue i4LhNK; the interpreter's twin is
//! ldh-interp's stream_starve.rs). Each program changes to a scene B whose
//! ticks keep the stream from running. Every boundary's record (the
//! `display` counts, and `loading` through a var) and the tiles left of the
//! set and the sprite's parts must agree, with no unallowed tear, both
//! streams must finish, and video memory must then hold B's tiles.

use std::collections::BTreeMap;
use std::path::Path;

use ldh_gb::{BankPlan, Place, Unit};
use ldh_ir::lir::{self, ScriptOwner, TilesetArt};
use ldh_ir::{Input, TraceRecord};
use ldh_oracle::compare;
use ldh_oracle::gbcli::{
    Plan, Serve, Symbols, read_background_tiles, read_memory, run_rom_observed,
};

use crate::built_roms::build;
use crate::rv168_probes::shot;
use crate::sprite_parts_rom::{hat, lead};
use crate::support::{gbcli, workdir};

/// The tiles of B's tileset, the stream set: 60 more than A's 200 make the
/// tilesets scoped to scenes.
const SET: usize = 60;

/// `n` tiles of art, each byte `seed` plus its place.
fn tile_bytes(n: usize, seed: usize) -> Vec<u8> {
    (0..n * 16)
        .map(|i| (seed + i / 16 * 7 + i % 16) as u8)
        .collect()
}

fn names(prefix: &str, n: usize) -> String {
    (0..n)
        .map(|k| format!("{prefix}_{k}"))
        .collect::<Vec<_>>()
        .join(", ")
}

/// `n` one-cell writes: each charges 6, behind the header's 8. 24 leave
/// less of B than a tile's 21; 15 leave three tiles' room and no unit's.
fn cells(n: u32) -> String {
    format!(
        "for k in 0..{n} {{\n      \
         if flip {{ settile(mb, k % 20, k / 20, tb.tb_1) }} else {{ settile(mb, k % 20, k / 20, tb.tb_0) }}\n    }}"
    )
}

/// A program changing from A to B by `goto`. B runs `each` every tick from
/// its second; `busy` copies `loading` as each tick reads it.
#[derive(Clone)]
struct Change {
    head: String,
    goto: &'static str,
    allow: &'static str,
    before: &'static str,
    each: String,
    /// B's map, in cells.
    cols: usize,
    rows: usize,
}

impl Change {
    fn new(each: String) -> Self {
        Change {
            head: String::new(),
            goto: "goto B seamless",
            allow: "",
            before: "",
            each,
            cols: 20,
            rows: 2,
        }
    }

    fn source(&self) -> String {
        let map = vec![".".repeat(self.cols); self.rows].join("\n");
        format!(
            "game G {{ target: dmg, edition: 1 }}\ntiles ta ({})\ntiles tb ({})\n{}\
             map ma cell 8 legend {{ '.': ta_0 }} \"\"\"\n.\n\"\"\"\n\
             map mb cell 8 ram tiles tb legend {{ '.': tb_0 }} \"\"\"\n{map}\n\"\"\"\n\
             var busy: bool = false\nvar flip: bool = false\nvar n: u8 = 0\n\
             scene A {{\n  map ma\n  wait 3\n  {}\n}}\n\
             scene B {} {{\n  map mb\n{}  every frame {{ busy = loading }}\n  wait 1\n  \
             loop {{\n    flip = !flip\n    n +%= 1\n    {}\n    yield\n  }}\n}}\nstart A\n",
            names("ta", 200),
            names("tb", SET),
            self.head,
            self.goto,
            self.allow,
            self.before,
            self.each
        )
    }
}

struct Agreed {
    records: Vec<TraceRecord>,
}

impl Agreed {
    /// The first record from which `busy` stays false.
    fn loaded_at(&self) -> usize {
        let last = self
            .records
            .iter()
            .rposition(|r| r.vars["busy"] != 0)
            .expect("B was loading");
        last + 1
    }

    fn blocked(&self) -> u32 {
        self.records
            .last()
            .unwrap()
            .display
            .as_ref()
            .unwrap()
            .blocked
    }

    fn tear(&self) -> u32 {
        self.records.last().unwrap().display.as_ref().unwrap().tear
    }
}

/// How a run is built.
#[derive(Default)]
struct How<'a> {
    banked: Option<&'a dyn Fn(&lir::Program) -> BankPlan>,
    /// The first tiles of B's set not held to its art afterwards (a base
    /// B animates).
    animated: usize,
}

/// `source` run `ticks` ticks on both executors, which must agree. None
/// without gbcli or RGBDS.
fn agree(name: &str, source: &str, ticks: u32, how: How<'_>) -> Option<Agreed> {
    let bin = gbcli()?;
    let work = workdir("tile_starve", name);
    std::fs::write(work.join("lead.pixels"), lead()).unwrap();
    std::fs::write(work.join("hat.pixels"), hat()).unwrap();
    // The conversion needs each tileset's file; the bytes the ROM is built
    // with are given below.
    std::fs::create_dir_all(work.join("assets/tiles")).unwrap();
    for (name, n) in [("ta", 200), ("tb", SET)] {
        let png = ldh_assets::png::encode((8 * n) as u16, 8, &vec![0; 64 * n]);
        std::fs::write(work.join(format!("assets/tiles/{name}.png")), png).unwrap();
    }
    let parses = vec![ldh_syntax::check("p.ldh", source)];
    let checked = ldh_check::check(&parses);
    let typed = checked
        .runnable()
        .unwrap_or_else(|| panic!("{name}: {:?}\n{source}", checked.diagnostics));
    let plan = ldh_assets::plan(typed, Path::new(&work));
    let art = ldh_assets::convert(&bin, &plan, &work.join("art")).expect("art converts");
    let parts = ldh_assets::parts::parts(typed, &art).expect("composes");
    let sheets = ldh_assets::sheets(typed, &art, &parts);
    let tilesets = [("ta", 200, 10), ("tb", SET, 90)].map(|(name, n, seed)| TilesetArt {
        name: name.into(),
        side: 1,
        tiles: tile_bytes(n, seed),
    });
    let host = ldh_lower::HostArt {
        sheets: &sheets,
        parts: &parts,
        tilesets: &tilesets,
        ..Default::default()
    };
    let lir =
        crate::built_roms::optimized(ldh_lower::lower_with_host(&checked, &host).expect("lowers"));
    let scopes = lir.tile_scopes.as_ref().expect("the tilesets are scoped");
    let first = u16::from(
        scopes
            .sets
            .iter()
            .find(|s| s.tileset == "tb")
            .expect("tb's slots")
            .first,
    );
    let layout = ldh_lower::layout_map(&lir);
    let asm = match how.banked {
        Some(plan) => ldh_gb::emit_banked(&lir, &plan(&lir)).expect("emits banked"),
        None => ldh_gb::emit(&lir).expect("emits"),
    };
    let rom = build(&bin, &work, name, &asm)?;
    let sym = std::fs::read_to_string(rom.with_extension("sym")).unwrap();
    let rplan = Plan::new(&layout, &Symbols::parse(&sym)).unwrap();
    let address = |label: &str| {
        let line = sym
            .lines()
            .find(|l| l.split_whitespace().nth(1) == Some(label))
            .unwrap_or_else(|| panic!("no {label}"));
        u16::from_str_radix(&line[3..7], 16).unwrap()
    };
    let state = address("wTiles");
    let look = lir
        .looks
        .iter()
        .find(|l| l.sprite == "lead")
        .map(|l| l.word);

    let mut placement = ldh_interp::Placement::default();
    if let Some(a) = typed.assets.iter().find(|a| a.name == "lead") {
        for (i, part) in a.parts.iter().enumerate() {
            placement
                .part_tiles
                .insert(("lead".into(), part.name.clone()), parts[0].part_tiles(i));
        }
        placement.parts.insert("lead".into(), parts[0].clone());
        placement.holds = ldh_lower::holds(&checked).expect("holds");
    }

    let input = Input {
        ticks,
        keys: Vec::new(),
        pokes: Vec::new(),
    };
    let mut serve = Serve::start(&bin, &work, Some((name, &rom))).unwrap();
    // The tiles left: of the set, by `wTiles`' count of sets, the one being
    // streamed and its tiles left (0 before its first); and of the parts, by
    // the look word.
    let mut left = Vec::new();
    let records = run_rom_observed(&mut serve, &rplan, &input, &mut |_, serve| {
        let s = read_memory(serve, state, 3)?;
        let set = match (s[0] == s[1], s[2]) {
            (true, _) => 0,
            (false, 0) => SET as u32,
            (false, n) => u32::from(n),
        };
        let parts = match look {
            Some(word) => {
                let b = read_memory(serve, word, 4)?;
                u32::from(b[2]) + u32::from(b[3])
            }
            None => 0,
        };
        left.push(set + parts);
        Ok(())
    })
    .unwrap_or_else(|e| panic!("{name}: the ROM did not run: {e}"));

    let mut i = ldh_interp::Interp::new(&checked).unwrap();
    i.set_placement(placement);
    let mut shape = ldh_interp::TraceShape::from_layout(&layout);
    shape.stream = true;
    i.set_shape(shape);
    let mut ours = Vec::new();
    let mut ours_left = Vec::new();
    for _ in 0..records.len() {
        i.tick(&[]).unwrap_or_else(|e| panic!("{name}: {e}"));
        let r = i.record();
        ours_left.push(r.stream.as_ref().unwrap().tiles);
        ours.push(r);
    }
    let verdict = compare(&ours, &records, &rplan.scope(), "rom");
    assert!(verdict.agrees(), "{name} diverges:\n{verdict}");
    for path in ["vars.busy", "display.blocked", "display.tear"] {
        assert!(
            rplan.scope().fields.contains(path),
            "{name}: {path} is not compared"
        );
    }
    assert_eq!(
        left[..ours_left.len()],
        ours_left,
        "{name}: tiles left by tick"
    );
    assert_eq!(ours_left.last(), Some(&0), "{name}: everything landed");

    let tiles = read_background_tiles(&mut serve, first, SET).expect("the background");
    let skip = how.animated * 16;
    assert!(
        tiles[skip..] == tile_bytes(SET, 90)[skip..],
        "{name}: video memory does not hold B's tiles"
    );
    if look.is_some() {
        let got = shot(&mut serve, &work, "end");
        let want = i.frame(&art).shades;
        let singer = |s: &[u8]| -> Vec<u8> {
            (40..72)
                .flat_map(|y| s[y * 160 + 16..y * 160 + 24].to_vec())
                .collect()
        };
        assert!(
            singer(&got) == singer(&want),
            "{name}: the sprite at the end"
        );
    }
    Some(Agreed { records: ours })
}

fn skipped() {
    eprintln!("skipped: no gbcli or no RGBDS");
}

/// Twenty-four cells every tick leave no tile's room: 15 frames of 4 land
/// the set's 60.
#[test]
fn writes_that_leave_no_room_finish_loading_on_both() {
    let src = Change::new(cells(24)).source();
    let Some(run) = agree("seam-room", &src, 90, How::default()) else {
        return skipped();
    };
    assert_eq!(run.blocked(), 15, "a drain a frame");
    assert!(run.loaded_at() < 75, "loaded at {}", run.loaded_at());
    assert_eq!(run.tear(), 0);
}

/// The control: a cell fewer leaves a tile's room every tick.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_writes_that_leave_a_tiles_room_force_no_frame_on_both() {
    let src = Change::new(cells(23)).source();
    let Some(run) = agree("seam-control", &src, 90, How::default()) else {
        return skipped();
    };
    assert_eq!(run.blocked(), 0);
}

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_faded_change_that_starves_agrees() {
    let mut c = Change::new(cells(24));
    c.goto = "goto B seamless fade 4";
    let Some(run) = agree("seam-fade", &c.source(), 100, How::default()) else {
        return skipped();
    };
    assert!(run.blocked() > 1, "forced frames ran");
    assert!(run.loaded_at() < 85, "loaded at {}", run.loaded_at());
    assert_eq!(run.tear(), 0);
}

/// A scene that tears on purpose: the forced frames drain its backlog first.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_lasting_backlog_still_finishes_loading_on_both() {
    let mut c = Change::new(cells(40));
    c.allow = "allow tear";
    let Some(run) = agree("seam-backlog", &c.source(), 100, How::default()) else {
        return skipped();
    };
    assert!(run.tear() > 0, "the scene tears");
    assert!(run.loaded_at() < 90, "loaded at {}", run.loaded_at());
}

/// A new scene whose map draw is a few bytes streams nothing in its first
/// tick on either (the interpreter did).
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_small_draws_tick_streams_no_tile_on_both() {
    for (name, goto) in [
        ("seam-draw", "goto B seamless"),
        ("seam-draw-fade", "goto B seamless fade 2"),
    ] {
        let mut c = Change::new("".into());
        c.goto = goto;
        let Some(run) = agree(name, &c.source(), 40, How::default()) else {
            return skipped();
        };
        assert_eq!(run.blocked(), 0, "{name}");
    }
}

/// Sixteen rows and the first tick's writes behind them: the ticks the draw
/// fills are not counted, so no frame is forced.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_ticks_the_map_draw_fills_force_no_frame_on_both() {
    let mut c = Change::new("".into());
    (c.cols, c.rows) = (32, 16);
    c.before = "  for k in 0..36 { settile(mb, k % 20, k / 20, tb.tb_1) }\n";
    let Some(run) = agree("seam-bigdraw", &c.source(), 50, How::default()) else {
        return skipped();
    };
    assert_eq!(run.blocked(), 0);
}

const SOUND: &str = "use std.sound\n";

/// A note struck every tick holds the parts' stream, not the tileset's.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_notes_do_not_hold_the_tileset_stream_on_both() {
    let mut c = Change::new("sound.stop(.pulse1)".into());
    c.head = SOUND.into();
    c.before = "  voices all\n";
    let src = c.source();
    let Some(run) = agree("seam-notes", &src, 50, How::default()) else {
        return skipped();
    };
    assert_eq!(run.blocked(), 0);
    assert!(run.loaded_at() < 25, "loaded at {}", run.loaded_at());
}

const SPRITE: &str = "sprite lead 8x32 from \"lead.pixels\" (rest, sing)\n  \
     part who (a, b)\n  part hat from \"hat.pixels\" (cap, bare)\n\
     actor Singer 8x32 sprite lead { }\n";

/// B newly holds `lead` and dresses it, running `each` every tick: both
/// streams wait.
fn both(each: String) -> Change {
    let mut c = Change::new(each);
    c.head = format!("{SOUND}{SPRITE}");
    c.before = "  voices all\n  spawn Singer(pos: (16, 40))\n  lead.hat = .bare\n";
    c
}

/// Both streams starve together: each frame holds 4 tiles and a unit,
/// exactly B, and every byte of both lands.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_both_streams_starving_share_each_frame_on_both() {
    let each = format!("sound.stop(.pulse1)\n    {}", cells(24));
    let Some(run) = agree("seam-both", &both(each).source(), 100, How::default()) else {
        return skipped();
    };
    // Fifteen frames for the set, the parts' units in the first of them.
    assert_eq!(run.blocked(), 15, "one drain a frame");
    assert_eq!(run.tear(), 0);
}

/// The parts count four before the tiles do: the tiles go in their frame.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_counting_stream_joins_the_others_frame_on_both() {
    let each = format!(
        "if n <= 2 {{\n    {}\n    }} else {{\n    {}\n    }}",
        cells(15),
        cells(24)
    );
    let Some(run) = agree("seam-carry", &both(each).source(), 100, How::default()) else {
        return skipped();
    };
    assert!(run.blocked() > 1, "forced frames ran");
    assert_eq!(run.tear(), 0);
}

/// The parts starve while the set streams, three tiles a tick, and go on
/// starving after it has landed: each stream's frames are its own.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_parts_starving_beside_a_streaming_set_agree() {
    let Some(run) = agree("seam-parts", &both(cells(15)).source(), 100, How::default()) else {
        return skipped();
    };
    assert!(run.blocked() >= 1, "forced frames ran");
    assert_eq!(run.tear(), 0);
}

/// A second seamless change counts from nothing: A to B to C to B.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_second_starved_change_agrees() {
    let each = format!(
        "{}\n    if !loading && !again {{\n      again = true\n      goto C\n    }}",
        cells(24)
    );
    let mut c = Change::new(each);
    c.head = "var again: bool = false\n".into();
    let src = c.source().replace(
        "start A\n",
        "scene C {\n  map ma\n  wait 2\n  goto B seamless\n}\nstart A\n",
    );
    let Some(run) = agree("seam-again", &src, 170, How::default()) else {
        return skipped();
    };
    assert_eq!(run.blocked(), 30, "both changes forced their 15 frames");
}

/// A base B animates: the forced frame's tiles hold the frame it shows.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_starved_stream_of_an_animated_base_agrees() {
    let mut c = Change::new(cells(24));
    c.head = "animtiles flick (tb_0, tb_1) every 7\n".into();
    // A tick of 24 cells and a step is over B.
    c.allow = "allow tear";
    let how = How {
        animated: 1,
        ..How::default()
    };
    let Some(run) = agree("seam-anim", &c.source(), 90, how) else {
        return skipped();
    };
    assert!(run.blocked() > 1, "forced frames ran");
}

/// Banked: the tileset's art, the sprite's store and the scripts each in a
/// bank of their own, mapped around the forced frame's two streams.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_banked_forced_frame_agrees() {
    let each = format!("sound.stop(.pulse1)\n    {}", cells(24));
    let banks = |p: &lir::Program| {
        let mut places = BTreeMap::new();
        for (s, script) in p.scripts.iter().enumerate() {
            let place = match script.owner {
                ScriptOwner::Scene(0) => Place::Bank(2),
                ScriptOwner::Scene(_) => Place::Bank(5),
                ScriptOwner::Kind(_) => Place::Rom0,
            };
            places.insert(Unit::Script(s), place);
        }
        places.insert(Unit::Tiles(0), Place::Bank(3));
        places.insert(Unit::Tiles(1), Place::Bank(4));
        places.insert(Unit::PartsStore(0), Place::Bank(6));
        BankPlan {
            scene_banks: vec![2, 5],
            places,
            used: Vec::new(),
        }
    };
    let how = How {
        banked: Some(&banks),
        ..How::default()
    };
    let Some(run) = agree("seam-banked", &both(each).source(), 100, how) else {
        return skipped();
    };
    assert_eq!(run.blocked(), 15);
}
