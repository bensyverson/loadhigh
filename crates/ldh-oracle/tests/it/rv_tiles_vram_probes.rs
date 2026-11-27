//! Review probes (reviewer-tiles) for d51f66f3: scoped tilesets' VRAM
//! contents after each seamless change, for scenes holding two tilesets.

use std::path::PathBuf;

use ldh_gb::BankPlan;

use ldh_ir::lir::{self, TilesetArt};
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
#[allow(dead_code)]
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
#[allow(dead_code)]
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
#[allow(dead_code)]
fn landed(records: &[TraceRecord], scene: &str) -> usize {
    records
        .iter()
        .position(|r| r.scene == scene && r.stream.as_ref().is_some_and(|s| !s.loading))
        .unwrap_or_else(|| panic!("scene {scene} never finishes loading"))
}

/// The tick scene `scene` first runs.
#[allow(dead_code)]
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

fn sets4() -> String {
    format!(
        "{GAME}{}{}{}{}let M12: map[2] = [m_t1, m_t2]\nlet M23: map[2] = [m_t2, m_t3]\nlet M34: map[2] = [m_t3, m_t4]\n\
         var pick: u8 = 0\n\
         scene S1 {{\n  map M12[pick]\n  wait 3\n  goto S2 seamless fade 2\n}}\n\
         scene S2 {{\n  map M23[pick]\n  wait until !loading\n  wait 4\n  goto S3 seamless fade 2\n}}\n\
         scene S3 {{\n  map M34[pick]\n  wait until !loading\n  wait 4\n  pick = 1\n  goto S1 seamless\n}}\nstart S1\n",
        tileset("t1", 100),
        tileset("t2", 60),
        tileset("t3", 60),
        tileset("t4", 100),
    )
}

/// After every change has landed, every tileset the current scene holds is
/// in its slots, whichever map is shown.
#[test]
#[ignore = "pre-release: builds ROMs"]
fn prerelease_every_tileset_a_scene_holds_is_in_its_slots_once_the_change_lands() {
    let src = sets4();
    let names = ["t1", "t2", "t3", "t4"];
    let sizes = [100usize, 60, 60, 100];
    let tiles: Vec<TilesetArt> = names
        .iter()
        .enumerate()
        .map(|(i, n)| TilesetArt {
            name: (*n).into(),
            side: 1,
            tiles: tile_bytes(sizes[i], 10 + 80 * i),
        })
        .collect();
    let Some(r) = rom("rv-tiles-sets4", &src, &tiles, None) else {
        eprintln!("skipped: no gbcli");
        return;
    };
    must_agree("rv-tiles-sets4-agree", &src, &ticks(160));
    let sc = r.lir.tile_scopes.as_ref().expect("scoped").clone();
    eprintln!("sets {:?}\nscenes {:?}", sc.sets, sc.scenes);
    let rs = interpreted(&src, 160);
    let mut checked = 0;
    let mut prev = String::new();
    for (t, rec) in rs.iter().enumerate() {
        let landed = rec.stream.as_ref().is_some_and(|s| !s.loading);
        if rec.scene == prev || !landed {
            continue;
        }
        prev = rec.scene.clone();
        let si = r
            .lir
            .scenes
            .iter()
            .position(|s| s.name == rec.scene)
            .unwrap();
        for &set in &sc.scenes[si] {
            let s = &sc.sets[set];
            let i = names.iter().position(|n| *n == s.tileset).unwrap();
            let got = r.tiles_at(t + 2, u16::from(s.first), s.tiles as usize);
            assert_eq!(
                got,
                tile_bytes(sizes[i], 10 + 80 * i),
                "scene {} at tick {t}: tileset {} in slots {}..",
                rec.scene,
                s.tileset,
                s.first
            );
            checked += 1;
        }
    }
    assert!(checked >= 6, "checked {checked}");
}
