//! Leaf KyXAi0: tilesets scoped to scenes (04 §7 ▸ Tile data under
//! `seamless`; 06 ▸ Memory layout ▸ VRAM, Revision 1929). Three scenes,
//! A to B and B to C by `goto seamless fade 4`, each a map of its own
//! 200-kind tileset: 600 tiles, which no layout holds at once. The ROM
//! loads A's with the display off, streams B's and C's through the write
//! queue with `loading` held until they land, and the interpreter, which
//! takes the stream set from the same shared slots (ldh-ir tile_slots.rs),
//! agrees tick for tick.

use std::collections::BTreeMap;
use std::path::PathBuf;

use ldh_gb::{BankPlan, Place, Unit};
use ldh_ir::lir::{self, ScriptOwner, TilesetArt};
use ldh_ir::{Input, TraceRecord};
use ldh_oracle::gbcli::{Plan, Serve, Symbols, read_background_tiles, run_rom};

use crate::built_roms::build;
use crate::rv114_probes::{must_agree, ticks};
use crate::support::{gbcli, workdir};

const GAME: &str = "game G { target: dmg, edition: 1 }\n";

/// A tileset of `kinds` kinds and a map of it, a screen of 20 by 18
/// cells on the first and last kinds.
fn tileset(name: &str, kinds: usize) -> String {
    let names: Vec<String> = (0..kinds).map(|k| format!("{name}_{k}")).collect();
    let row = |c: char| c.to_string().repeat(20);
    let rows: Vec<String> = (0..18)
        .map(|r| row(if r % 2 == 0 { '.' } else { 'x' }))
        .collect();
    format!(
        "tiles {name} ({})\nmap m_{name} cell 8 legend {{ '.': {name}_0, 'x': {name}_{} }} \"\"\"\n{}\n\"\"\"\n",
        names.join(", "),
        kinds - 1,
        rows.join("\n")
    )
}

/// A to B and B to C, each a map of its own tileset; `loaded` counts the
/// ticks a scene's script reads `loading` true.
fn three(kinds: usize) -> String {
    format!(
        "{GAME}{}{}{}var loaded: u8 = 0\n\
         scene A {{\n  map m_ta\n  wait 3\n  goto B seamless fade 4\n}}\n\
         scene B {{\n  map m_tb\n  every frame {{ if loading {{ loaded += 1 }} }}\n  wait until !loading\n  wait 8\n  goto C seamless fade 4\n}}\n\
         scene C {{\n  map m_tc\n  every frame {{ if loading {{ loaded += 1 }} }}\n  loop {{ yield }}\n}}\nstart A\n",
        tileset("ta", kinds),
        tileset("tb", kinds),
        tileset("tc", kinds),
    )
}

/// `n` tiles of art, each byte `seed` plus its place, so no two tiles of
/// one tileset match and a tile's bytes say which one it is.
fn tile_bytes(n: usize, seed: usize) -> Vec<u8> {
    (0..n * 16)
        .map(|i| (seed + i / 16 * 7 + i % 16) as u8)
        .collect()
}

/// Art for `names`, each tileset's tiles seeded apart.
fn arts(names: &[&str], kinds: usize) -> Vec<TilesetArt> {
    names
        .iter()
        .enumerate()
        .map(|(i, name)| TilesetArt {
            name: (*name).into(),
            side: 1,
            tiles: tile_bytes(kinds, 10 + 80 * i),
        })
        .collect()
}

/// The interpreter's records of `src` for `n` ticks.
fn interpreted(src: &str, n: u32) -> Vec<TraceRecord> {
    let parses = vec![ldh_syntax::check("scopes.ldh", src)];
    let checked = ldh_check::check(&parses);
    assert!(checked.runnable().is_some(), "{:?}", checked.diagnostics);
    let input = Input::from_json(&ticks(n)).unwrap();
    let shape = ldh_interp::TraceShape {
        stream: true,
        ..ldh_interp::TraceShape::default()
    };
    ldh_interp::trace_shaped(&checked, &input, shape).expect("the interpreter runs it")
}

/// The first tick in which scene `scene` is current and no longer
/// `loading`.
fn landed(records: &[TraceRecord], scene: &str) -> usize {
    records
        .iter()
        .position(|r| r.scene == scene && r.stream.as_ref().is_some_and(|s| !s.loading))
        .unwrap_or_else(|| panic!("scene {scene} never finishes loading"))
}

/// The tick scene `scene` first runs.
fn started(records: &[TraceRecord], scene: &str) -> usize {
    records
        .iter()
        .position(|r| r.scene == scene)
        .unwrap_or_else(|| panic!("scene {scene} never starts"))
}

/// A built ROM left ready to run to any tick.
struct Rom {
    bin: PathBuf,
    work: PathBuf,
    rom: PathBuf,
    plan: Plan,
    lir: lir::Program,
    name: String,
}

/// `src` lowered with `tilesets`' art and built (banked by `banked`
/// where it gives a plan); None where gbcli or RGBDS is absent.
fn rom(
    name: &str,
    src: &str,
    tilesets: &[TilesetArt],
    banked: Option<&dyn Fn(&lir::Program) -> BankPlan>,
) -> Option<Rom> {
    let bin = gbcli()?;
    let host = ldh_lower::HostArt {
        tilesets,
        ..Default::default()
    };
    let parses = vec![ldh_syntax::check(&format!("{name}.ldh"), src)];
    let checked = ldh_check::check(&parses);
    assert!(checked.runnable().is_some(), "{:?}", checked.diagnostics);
    let lir = crate::built_roms::optimized(
        ldh_lower::lower_with_host(&checked, &host).expect("it lowers"),
    );
    let asm = match banked {
        Some(plan) => ldh_gb::emit_banked(&lir, &plan(&lir)).expect("it emits banked"),
        None => ldh_gb::emit(&lir).expect("it emits"),
    };
    let layout = ldh_lower::layout_map(&lir);
    let work = workdir("tile-scopes", name);
    let rom = build(&bin, &work, name, &asm)?;
    let sym = std::fs::read_to_string(rom.with_extension("sym")).expect("the ROM's .sym");
    let plan = Plan::new(&layout, &Symbols::parse(&sym)).expect("the lowered layout");
    Some(Rom {
        bin,
        work,
        rom,
        plan,
        lir,
        name: name.into(),
    })
}

impl Rom {
    /// The `tiles` background tiles from id `first`, after `ticks` ticks
    /// (a fresh run of the ROM each time).
    fn tiles_at(&self, ticks: usize, first: u16, tiles: usize) -> Vec<u8> {
        let session = format!("{}-{ticks}", self.name);
        let mut serve =
            Serve::start(&self.bin, &self.work, Some((&session, &self.rom))).expect("gbcli serve");
        let input = Input::from_json(&crate::rv114_probes::ticks(ticks as u32)).unwrap();
        run_rom(&mut serve, &self.plan, &input).expect("the ROM runs");
        read_background_tiles(&mut serve, first, tiles).expect("the background's tiles")
    }
}

/// The probe: three scenes of 200 tiles build, and the ROM and the
/// interpreter agree on every record, `loading` and the fade included.
#[test]
fn three_scenes_of_200_tiles_each_agree_tick_for_tick() {
    must_agree("tile-scopes", &three(200), &ticks(140));
}

/// The streamed change takes the interpreter as long as it takes the ROM:
/// B's 200 tiles at seven a tick behind the draw, so `loading` holds for
/// over thirty ticks, against the handful a draw alone takes.
#[test]
fn the_stream_holds_loading_for_the_tiles_not_only_the_draw() {
    let rs = interpreted(&three(200), 140);
    let b = started(&rs, "B");
    let held = rs[b..]
        .iter()
        .take_while(|r| r.stream.as_ref().is_some_and(|s| s.loading))
        .count();
    assert!(held >= 30, "B loading for {held} ticks");
}

/// Each scene shows its own tiles after the change: video memory, read at
/// the tick each scene has landed, holds that scene's tileset in the slots
/// all three share.
#[test]
fn each_scene_shows_its_own_tiles_after_the_change() {
    let src = three(200);
    let Some(r) = rom(
        "tile-scopes-vram",
        &src,
        &arts(&["ta", "tb", "tc"], 200),
        None,
    ) else {
        eprintln!("skipped tile-scopes-vram: no gbcli or RGBDS");
        return;
    };
    let scopes = r.lir.tile_scopes.as_ref().expect("the tilesets are scoped");
    assert!(scopes.sets.iter().all(|s| s.first == 1 && s.tiles == 200));
    assert_eq!(r.lir.tile_runs.len(), 3);
    let records = interpreted(&src, 140);
    let (b, c) = (landed(&records, "B"), landed(&records, "C"));
    assert_eq!(
        r.tiles_at(3, 1, 200),
        tile_bytes(200, 10),
        "A's, loaded at start"
    );
    assert_ne!(
        r.tiles_at(started(&records, "B") + 4, 1, 200),
        tile_bytes(200, 90),
        "B's tiles are still arriving while it is loading"
    );
    assert_eq!(
        r.tiles_at(b + 1, 1, 200),
        tile_bytes(200, 90),
        "B's, once landed"
    );
    assert_eq!(
        r.tiles_at(c + 1, 1, 200),
        tile_bytes(200, 170),
        "C's, once landed"
    );
}

/// A scene started through a plain `goto`, with the display off, loads its
/// own tiles too, and a scene with no map between two with maps leaves
/// the tiles alone: A to B plain, B to D (no map) seamless, D to C plain,
/// C back to A seamless.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_tile_scopes_a_cut_start_loads_the_scenes_tiles() {
    let src = format!(
        "{GAME}{}{}{}\
         scene A {{\n  map m_ta\n  wait 3\n  goto B\n}}\n\
         scene B {{\n  map m_tb\n  wait 3\n  goto D seamless\n}}\n\
         scene D {{\n  wait 6\n  goto C\n}}\n\
         scene C {{\n  map m_tc\n  wait 3\n  goto A seamless fade 3\n}}\nstart A\n",
        tileset("ta", 200),
        tileset("tb", 200),
        tileset("tc", 200),
    );
    must_agree("tile-scopes-cuts", &src, &ticks(110));
    let Some(r) = rom(
        "tile-scopes-cuts-vram",
        &src,
        &arts(&["ta", "tb", "tc"], 200),
        None,
    ) else {
        eprintln!("skipped tile-scopes-cuts-vram: no gbcli or RGBDS");
        return;
    };
    let rs = interpreted(&src, 110);
    let at = |scene: &str, then: usize| started(&rs, scene) + then;
    assert_eq!(
        r.tiles_at(at("B", 1), 1, 200),
        tile_bytes(200, 90),
        "B's, from a cut"
    );
    assert_eq!(
        r.tiles_at(at("D", 3), 1, 200),
        tile_bytes(200, 90),
        "a scene with no map leaves B's tiles in place"
    );
    assert_eq!(
        r.tiles_at(at("C", 1), 1, 200),
        tile_bytes(200, 170),
        "C's, from a cut"
    );
    assert_eq!(
        r.tiles_at(landed(&rs[at("C", 0)..], "A") + at("C", 0) + 1, 1, 200),
        tile_bytes(200, 10),
        "A's again, streamed"
    );
}

/// Scenes A and C hold one tileset and B another: A to C by a goto in a
/// proc both A and B run streams nothing, B to C streams the shared
/// tileset (the ROM reads the old scene when the goto runs), and a scene
/// choosing between two maps holds both tilesets.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_tile_scopes_a_shared_tileset_does_not_stream_and_a_shared_goto_has_a_set_for_each_scene()
 {
    let src = format!(
        "{GAME}{}{}{}var t: u8 = 0\n\
         proc leave() {{\n  goto C seamless\n}}\n\
         scene A {{\n  map m_ta\n  wait 3\n  leave()\n}}\n\
         scene C {{\n  map m_ta\n  wait 20\n  goto B\n}}\n\
         scene B {{\n  map m_tb\n  wait 3\n  leave()\n}}\nstart A\n",
        tileset("ta", 200),
        tileset("tb", 200),
        tileset("tx", 100),
    );
    must_agree("tile-scopes-shared", &src, &ticks(110));
    let Some(r) = rom(
        "tile-scopes-shared-vram",
        &src,
        &arts(&["ta", "tb", "tx"], 200),
        None,
    ) else {
        eprintln!("skipped tile-scopes-shared-vram: no gbcli or RGBDS");
        return;
    };
    let scopes = r.lir.tile_scopes.as_ref().expect("scoped");
    let named = |n: &str| scopes.sets.iter().position(|s| s.tileset == n).unwrap();
    assert_eq!(scopes.scenes[0], scopes.scenes[1], "A and C hold one set");
    assert!(scopes.scenes[0].contains(&named("ta")));
    let rs = interpreted(&src, 110);
    let c_streamed = rs[started(&rs, "C")..]
        .iter()
        .take_while(|x| x.stream.as_ref().is_some_and(|s| s.loading))
        .count();
    assert!(
        c_streamed < 6,
        "A to C streams no tile: {c_streamed} loading ticks"
    );
    let second = rs
        .iter()
        .enumerate()
        .skip(started(&rs, "B"))
        .find(|(_, x)| x.scene == "C")
        .map(|(i, _)| i)
        .expect("B goes back to C");
    let held = rs[second..]
        .iter()
        .take_while(|x| x.stream.as_ref().is_some_and(|s| s.loading))
        .count();
    assert!(held >= 30, "B to C streams ta: {held} loading ticks");
    assert_eq!(
        r.tiles_at(second + held + 1, 1, 200),
        tile_bytes(200, 10),
        "ta is back in C's slots"
    );
}

/// A scene that picks its map at its start holds the tilesets of every map
/// it can show, in slots of their own, so each picked map's tiles are
/// loaded whichever is chosen.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_tile_scopes_a_scene_holds_the_tilesets_of_every_map_it_can_pick() {
    let src = format!(
        "{GAME}{}{}{}let MS: map[2] = [m_ta, m_tb]\nvar pick: u8 = 1\n\
         scene P {{\n  map MS[pick]\n  wait 3\n  goto Q\n}}\n\
         scene Q {{\n  map m_tc\n  wait 3\n  pick = 0\n  goto P\n}}\nstart P\n",
        tileset("ta", 120),
        tileset("tb", 120),
        tileset("tc", 150),
    );
    must_agree("tile-scopes-pick", &src, &ticks(40));
    let Some(r) = rom(
        "tile-scopes-pick-vram",
        &src,
        &arts(&["ta", "tb", "tc"], 120),
        None,
    ) else {
        eprintln!("skipped tile-scopes-pick-vram: no gbcli or RGBDS");
        return;
    };
    let scopes = r.lir.tile_scopes.as_ref().expect("scoped");
    assert_eq!(scopes.scenes[0].len(), 2, "P holds both tilesets");
    let (a, b) = (
        &scopes.sets[scopes.scenes[0][0]],
        &scopes.sets[scopes.scenes[0][1]],
    );
    assert_eq!(
        u16::from(b.first),
        u16::from(a.first) + a.tiles,
        "apart, one after the other"
    );
    assert_eq!(
        r.tiles_at(2, u16::from(b.first), 120),
        tile_bytes(120, 90),
        "the tileset of the map picked is loaded"
    );
    assert_eq!(
        r.tiles_at(2, u16::from(a.first), 120),
        tile_bytes(120, 10),
        "and the other beside it"
    );
}

/// Banked: each tileset's art in a bank of its own, mapped around each
/// load and each queued tile; the descriptors hold each bank.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_tile_scopes_banked_art_loads_and_streams() {
    let src = three(200);
    let banks = |p: &lir::Program| {
        let mut places = BTreeMap::new();
        for (s, script) in p.scripts.iter().enumerate() {
            let place = match script.owner {
                ScriptOwner::Scene(0) => Place::Bank(2),
                ScriptOwner::Scene(1) => Place::Bank(5),
                ScriptOwner::Scene(_) => Place::Bank(6),
                ScriptOwner::Kind(_) => Place::Rom0,
            };
            places.insert(Unit::Script(s), place);
        }
        for (i, bank) in [(0, 3), (1, 4), (2, 7)] {
            places.insert(Unit::Tiles(i), Place::Bank(bank));
        }
        BankPlan {
            scene_banks: vec![2, 5, 6],
            places,
            used: Vec::new(),
        }
    };
    let Some(r) = rom(
        "tile-scopes-banked",
        &src,
        &arts(&["ta", "tb", "tc"], 200),
        Some(&banks),
    ) else {
        eprintln!("skipped tile-scopes-banked: no gbcli or RGBDS");
        return;
    };
    let records = interpreted(&src, 140);
    let (b, c) = (landed(&records, "B"), landed(&records, "C"));
    assert_eq!(
        r.tiles_at(3, 1, 200),
        tile_bytes(200, 10),
        "A's, loaded from bank 3"
    );
    assert_eq!(
        r.tiles_at(b + 1, 1, 200),
        tile_bytes(200, 90),
        "B's, streamed from bank 4"
    );
    assert_eq!(
        r.tiles_at(c + 1, 1, 200),
        tile_bytes(200, 170),
        "C's, streamed from bank 7"
    );
}

/// A `cut fade N { goto X }` starts X with the display off as any cut
/// start does: X's tilesets load behind the fade, over the old scene's.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_tile_scopes_a_goto_in_a_cut_body_loads_the_new_scenes_tiles() {
    let src = format!(
        "{GAME}{}{}\
         scene A {{\n  map m_ta\n  wait 3\n  cut fade 2 {{ goto B }}\n}}\n\
         scene B {{\n  map m_tb\n  loop {{ yield }}\n}}\nstart A\n",
        tileset("ta", 200),
        tileset("tb", 200),
    );
    must_agree("tile-scopes-cutgoto", &src, &ticks(40));
    let Some(r) = rom(
        "tile-scopes-cutgoto-vram",
        &src,
        &arts(&["ta", "tb"], 200),
        None,
    ) else {
        eprintln!("skipped tile-scopes-cutgoto-vram: no gbcli or RGBDS");
        return;
    };
    let rs = interpreted(&src, 40);
    assert_eq!(
        r.tiles_at(started(&rs, "B") + 2, 1, 200),
        tile_bytes(200, 90),
        "B's tiles, loaded behind the fade"
    );
}
