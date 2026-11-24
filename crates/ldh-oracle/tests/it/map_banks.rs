//! Leaf VwEHhF (question 753 (a); 06 ▸ Banking, Revision 747; patterns.md
//! Errata 168 to 170): maps in switchable banks. In a banked game each
//! map's rows and cells are a movable unit of their own, which the plan
//! first-fits into the switchable banks (the maps naming one `bank NAME`
//! together), and every read of a map's cells switches its bank in around
//! the read by the handle (`MapBanks`, a bank byte a map beside
//! `MapTable`) and maps the caller's bank again. An unbanked game is
//! unchanged. The plan's tests take sizes by hand (no gbcli); the ROM
//! tests compare a hand-placed game and a game whose maps pass ROM0, built
//! through the whole pipeline, with the interpreter.

use std::collections::BTreeMap;
use std::path::Path;

use ldh_gb::{BANK_BYTES, BankPlan, Banked, Place, Switch, Unit};
use ldh_ir::Input;
use ldh_ir::lir::Program;
use ldh_oracle::compare;
use ldh_oracle::gbcli::{Plan, Serve, Symbols, run_rom};

use crate::banks_rom::build_banked;
use crate::built_roms::build;
use crate::support::{Case, gbcli, interpret, workdir};

/// `source` checked and lowered, optimized or not.
pub(crate) fn lowered(name: &str, source: &str, optimize: bool) -> Program {
    let parses = vec![ldh_syntax::check(&format!("{name}.ldh"), source)];
    assert!(parses[0].errors().is_empty(), "{:?}", parses[0].errors());
    let checked = ldh_check::check(&parses);
    let errs: Vec<_> = checked
        .diagnostics
        .iter()
        .filter(|d| d.severity == ldh_diag::Severity::Error)
        .map(|d| format!("{:?} {}", d.code, d.message))
        .collect();
    assert!(errs.is_empty(), "{name}: checker errors {errs:?}");
    let lir = ldh_lower::lower(&checked).unwrap_or_else(|e| panic!("{name}: {e}"));
    if optimize {
        crate::built_roms::optimized(lir)
    } else {
        lir
    }
}

/// An rgblink `.map` listing every ROM section of `banked`, each of the
/// bytes `size` gives its name.
fn map(banked: &Banked, size: impl Fn(&str) -> u32) -> String {
    let mut out = String::from("SUMMARY:\n\nROMX bank #1:\n");
    for line in banked.asm.lines().filter(|l| l.starts_with("SECTION ")) {
        if line.contains("WRAM") || line.contains("HRAM") {
            continue;
        }
        let name = line.split('"').nth(1).unwrap();
        out.push_str(&format!(
            "\tSECTION: $4000-$4000 (${:04x} bytes) [\"{name}\"]\n",
            size(name)
        ));
    }
    out
}

/// The unit a section of `banked` holds.
fn unit(banked: &Banked, name: &str) -> Option<Unit> {
    banked
        .units
        .iter()
        .find(|(n, _)| n == name)
        .map(|(_, u)| *u)
}

/// The handle of map `name`.
fn handle(p: &Program, name: &str) -> usize {
    p.maps.iter().position(|m| m.name == name).unwrap()
}

/// A `cols` × `rows` map's text over kinds a to d, each cell a function
/// of its column and row.
pub(crate) fn pattern(cols: usize, rows: usize, seed: usize) -> String {
    (0..rows)
        .map(|r| {
            (0..cols)
                .map(|c| ['a', 'b', 'c', 'd'][(7 * c + 3 * r + c / 32 + seed) % 4])
                .collect::<String>()
        })
        .collect::<Vec<_>>()
        .join("\n")
}

pub(crate) const LEGEND: &str = "legend { 'a': a, 'b': b, 'c': c, 'd': d }";

/// Three small maps, two naming bank `Levels`; scene S shows `c`.
fn three() -> String {
    format!(
        r#"game Three {{ target: dmg, edition: 1 }}
tiles ts (a, b, c, d)
tileprops ts {{ solid: [b] }}
map a cell 8 bank Levels {LEGEND} """
{}
"""
map b cell 8 {LEGEND} """
{}
"""
map c cell 8 ram bank Levels {LEGEND} """
{}
"""
var k: ts.Tile = ts.a
var s: bool = false
scene S {{
  map c
  every frame {{
    k = tile_at(a, 0, 0)
    s = props_at(b, 1, 1).solid
    settile(c, 0, 0, ts.d)
  }}
}}
start S
"#,
        pattern(4, 2, 0),
        pattern(4, 2, 1),
        pattern(4, 2, 2)
    )
}

/// The measuring assembly gives each map's rows and cells a section of
/// their own, a unit the plan places; its table, descriptors and flag
/// tables stay in ROM0 sections, and `MapBanks` holds each map's bank.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_the_measuring_assembly_gives_each_maps_cells_a_section() {
    let p = lowered("three", &three(), false);
    let banked = ldh_gb::emit_measuring(&p).unwrap();
    for h in 0..p.maps.len() {
        let (name, _) = banked
            .units
            .iter()
            .find(|(_, u)| *u == Unit::Map(h))
            .unwrap_or_else(|| panic!("no unit for map {h}: {:?}", banked.units));
        let body = banked
            .asm
            .split(&format!("SECTION \"{name}\""))
            .nth(1)
            .unwrap();
        let body = body.split("\nSECTION ").next().unwrap();
        assert!(body.contains(&format!("MapRows{h}:")), "{body}");
        assert!(body.contains(&format!("MapCells{h}:")), "{body}");
        assert!(!body.contains(&format!("MapDesc{h}:")), "{body}");
    }
    assert!(banked.asm.contains("MapBanks:"));
    assert!(
        banked
            .asm
            .contains("db BANK(MapRows0), BANK(MapRows1), BANK(MapRows2)")
    );
}

/// The maps naming one bank share it, though first-fit alone would split
/// them; a map naming none first-fits; small maps join the bank of the
/// scene showing them.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_maps_naming_one_bank_share_it() {
    let p = lowered("three", &three(), false);
    let banked = ldh_gb::emit_measuring(&p).unwrap();
    let (a, b, c) = (handle(&p, "a"), handle(&p, "b"), handle(&p, "c"));
    let size = |name: &str| match unit(&banked, name) {
        Some(Unit::Map(h)) if h == a => 9_000,
        Some(Unit::Map(_)) => 6_000,
        Some(_) => 50,
        None => 1,
    };
    let plan = ldh_gb::plan_banks(&p, &banked, &map(&banked, size)).unwrap();
    let (Place::Bank(pa), Place::Bank(pb), Place::Bank(pc)) = (
        plan.place(Unit::Map(a)),
        plan.place(Unit::Map(b)),
        plan.place(Unit::Map(c)),
    ) else {
        panic!("a map in ROM0: {plan:?}");
    };
    assert_eq!(pa, pc, "{plan:?}");
    assert_ne!(pa, pb, "{plan:?}");
    assert!(
        plan.used.iter().skip(1).all(|&u| u <= BANK_BYTES),
        "{plan:?}"
    );

    let small = ldh_gb::plan_banks(&p, &banked, &map(&banked, |_| 40)).unwrap();
    let home = Place::Bank(small.scene_banks[0]);
    for h in [a, b, c] {
        assert_eq!(small.place(Unit::Map(h)), home, "{small:?}");
    }
}

/// The maps naming one bank past 16 KB together: D-ROM-OVERFLOW naming
/// the bank's group and its maps.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_bank_names_maps_past_one_bank_is_an_overflow() {
    let p = lowered("three", &three(), false);
    let banked = ldh_gb::emit_measuring(&p).unwrap();
    let size = |name: &str| match unit(&banked, name) {
        Some(Unit::Map(_)) => 9_000,
        Some(_) => 50,
        None => 1,
    };
    let e = ldh_gb::plan_banks(&p, &banked, &map(&banked, size)).unwrap_err();
    assert_eq!(e.group, "bank Levels", "{e:?}");
    let names: Vec<&str> = e.contents.iter().map(|(n, _)| n.as_str()).collect();
    assert!(
        names.contains(&"map a") && names.contains(&"map c"),
        "{e:?}"
    );
}

/// An unbanked game reads its maps with no switch: maps.asm's switching
/// is not assembled (MAP_BANKS undefined), no read switches in place, and
/// each map's rows and cells follow its descriptor in the one section.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_an_unbanked_game_switches_no_bank_for_a_map() {
    let p = lowered("three", &three(), false);
    let asm = ldh_gb::emit(&p).unwrap();
    for word in ["DEF MAP_BANKS", "MapBanks:", "BANK(MapRows", ":map cells"] {
        assert!(!asm.contains(word), "{word}");
    }
}

/// `ldh budget`'s switches count each map read that switches: each call
/// of a map routine (a banked `props_at` on a constant map calls
/// MapPropsAt, since code in a switchable bank cannot switch it), and each
/// switch emitted in place in ROM0 (the scene start's shadow load, the
/// picture).
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_the_budget_counts_each_map_reads_switch() {
    let p = lowered("three", &three(), true);
    let mut places = BTreeMap::new();
    for h in 0..p.maps.len() {
        places.insert(Unit::Map(h), Place::Bank(3));
    }
    for s in 0..p.scripts.len() {
        places.insert(Unit::Script(s), Place::Bank(2));
    }
    let plan = BankPlan {
        scene_banks: vec![2; p.scenes.len()],
        places,
        used: Vec::new(),
    };
    let asm = ldh_gb::emit_banked(&p, &plan).unwrap();
    let sites = ldh_gb::switch_sites(&p, &asm);
    let count = |want: &dyn Fn(&Switch) -> bool| -> u32 {
        sites
            .iter()
            .filter(|s| want(&s.switch))
            .map(|s| s.sites)
            .sum()
    };
    let routine = |name: &'static str| move |s: &Switch| matches!(s, Switch::MapRead { routine } if routine == name);
    assert_eq!(count(&routine("MapTileAt")), 1, "{sites:?}");
    assert_eq!(count(&routine("MapSetTile")), 1, "{sites:?}");
    assert_eq!(count(&routine("MapPropsAt")), 1, "{sites:?}");
    // The shadow load and the picture's draw.
    assert_eq!(
        count(&|s: &Switch| matches!(s, Switch::MapInline)),
        2,
        "{sites:?}"
    );
    assert!(
        Switch::MapInline.cost_m()
            < Switch::MapRead {
                routine: "MapTileAt".into()
            }
            .cost_m()
    );
    let flat = ldh_gb::emit(&p).unwrap();
    assert!(ldh_gb::switch_sites(&p, &flat).is_empty());
}

/// The verdict's text where the ROM built from `lir` diverges from the
/// interpreter on `source` for `n` ticks; None where it agrees.
pub(crate) fn diverges(
    bin: &Path,
    work: &Path,
    name: &str,
    source: &str,
    lir: &Program,
    rom: &Path,
    n: u32,
) -> Option<String> {
    let layout = ldh_lower::layout_map(lir);
    let sym = std::fs::read_to_string(rom.with_extension("sym")).expect("the ROM's .sym");
    let plan = Plan::new(&layout, &Symbols::parse(&sym)).expect("the lowered layout");
    let input = Input::from_json(&format!(r#"{{"ticks": {n}, "keys": [], "pokes": []}}"#)).unwrap();
    let mut serve =
        Serve::start(bin, work, Some((&format!("mapbanks-{name}"), rom))).expect("gbcli serve");
    let records = match run_rom(&mut serve, &plan, &input) {
        Ok(r) => r,
        Err(e) => return Some(format!("the ROM did not run: {e:?}")),
    };
    let c = Case {
        name: name.into(),
        program: name.into(),
        input,
        layout,
    };
    let v = compare(&interpret(&c, source), &records, &plan.scope(), "rom");
    assert!(v.fields > 0, "{name}: nothing compared");
    (!v.agrees()).then(|| format!("{v}"))
}

/// The bank a label of the ROM's `.sym` is in.
fn bank_of(rom: &Path, label: &str) -> Option<u16> {
    let sym = std::fs::read_to_string(rom.with_extension("sym")).ok()?;
    sym.lines().find_map(|l| {
        let (at, name) = l.split_once(' ')?;
        (name.trim() == label).then(|| u16::from_str_radix(at.split(':').next()?, 16).ok())?
    })
}

/// A streamed `edits` map read by `props_at` and `tile_at` from the
/// scene's script and from a `proc`, `settile` on it past the hardware
/// map, then a seamless change to a scene showing a `ram` map, its shadow
/// loaded and drawn, read by `props_at` on a constant map (inline when
/// unbanked) and written by `settile`.
fn hand() -> String {
    format!(
        r#"game MapBanks {{ target: dmg, edition: 1 }}
tiles ts (a, b, c, d)
tileprops ts {{ solid: [b, d] }}
map wide cell 8 edits 4 bank Levels {LEGEND} """
{}
"""
map room cell 8 ram {LEGEND} """
{}
"""
var t: u8 = 0
var x: i16 = 0
var k0: ts.Tile = ts.a
var s0: bool = false
var s1: bool = false
var far: bool = false
var farkind: ts.Tile = ts.a
proc probe(cx: i16) {{
  far = props_at(wide, cx, 5).solid
  farkind = tile_at(wide, cx, 9)
}}
scene Level {{
  map wide
  every frame {{
    t += 1
    x += 1
    camera.x += 3
    s0 = props_at(wide, x, 2).solid
    k0 = tile_at(wide, x, 7)
    if t == 4 {{ settile(wide, 40, 3, ts.d) }}
    if t == 9 {{ settile(wide, 2, 3, ts.b) }}
    probe(x + 7)
  }}
  wait 70
  goto Room seamless fade 2
}}
scene Room {{
  map room
  every frame {{
    t += 1
    x += 1
    if t == 76 {{ settile(room, 2, 2, ts.b) }}
    k0 = tile_at(room, 2, 2)
    s1 = props_at(room, x - 70, 3).solid
    probe(x - 60)
  }}
}}
start Level
"#,
        pattern(96, 18, 0),
        pattern(20, 18, 3)
    )
}

/// [`hand`] with each `settile` of a map written through a handle, a `map`
/// parameter of a `proc` (leaf DDhKVq): MapSetTileAny looks the map's
/// storage up, then the `ram` map's routine switches its bank in.
fn hand_with_handles() -> String {
    let src = hand()
        .replace(
            "if t == 4 { settile(wide, 40, 3, ts.d) }",
            "if t == 4 { put(wide, 40, ts.d) }",
        )
        .replace(
            "if t == 76 { settile(room, 2, 2, ts.b) }",
            "if t == 76 { put(room, 2, ts.b) }",
        );
    assert!(
        src.contains("put(room"),
        "the replacements found their text"
    );
    src.replace(
        "proc probe(cx: i16) {",
        "proc put(m: map, cx: i16, k: ts.Tile) {\n  var row: i16 = 3\n  repeat 1 {\n    settile(m, cx, row, k)\n    row += 1\n  }\n}\nproc probe(cx: i16) {",
    )
}

/// Criterion Tzb's mechanism, placed by hand: the scripts in bank 2, the
/// routines in bank 3 (behind their trampolines), both maps in bank 4,
/// so every map read crosses a bank, from banked code and from a routine
/// in a third bank.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_maps_in_their_own_bank_read_from_banked_code_agree() {
    let Some(bin) = gbcli() else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    hand_agrees(&bin, "hand", &hand());
}

/// The same game with its `settile`s through a handle.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_handle_settile_in_a_banked_game_agrees() {
    let Some(bin) = gbcli() else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    hand_agrees(&bin, "handhandle", &hand_with_handles());
}

pub(crate) fn hand_agrees(bin: &Path, name: &str, src: &str) {
    let p = lowered(name, src, false);
    assert!(!p.routines.is_empty(), "probe stays a routine");
    let mut places = BTreeMap::new();
    for s in 0..p.scripts.len() {
        places.insert(Unit::Script(s), Place::Bank(2));
    }
    for r in 0..p.routines.len() {
        places.insert(Unit::Routine(r), Place::Bank(3));
    }
    for t in 0..p.tables.len() {
        places.insert(Unit::Table(t), Place::Bank(3));
    }
    for h in 0..p.maps.len() {
        places.insert(Unit::Map(h), Place::Bank(4));
    }
    let plan = BankPlan {
        scene_banks: vec![2; p.scenes.len()],
        places,
        used: Vec::new(),
    };
    let asm = ldh_gb::emit_banked(&p, &plan).expect("banked assembly");
    let work = workdir("mapbanks", name);
    let Some(rom) = build(bin, &work, name, &asm) else {
        return;
    };
    for h in 0..p.maps.len() {
        assert_eq!(
            bank_of(&rom, &format!("MapCells{h}")),
            Some(4),
            "MapCells{h}"
        );
    }
    if let Some(v) = diverges(bin, &work, name, src, &p, &rom, 110) {
        panic!("diverges:\n{v}");
    }
    // The picture, the streamed columns (cell 40's logged kind among
    // them) and the seamless draw of the `ram` map, by the tile map.
    tiles_agree(bin, &work, name, src, &p, &rom, &[1, 30, 60, 69, 80, 100]);
}

/// The hardware tile map of the ROM built from `lir` agrees with the
/// interpreter's after each tick of `at`: every cell the interpreter has
/// drawn a map tile in holds that tile (the map's first tile plus its
/// kind; both maps share one tileset).
pub(crate) fn tiles_agree(
    bin: &Path,
    work: &Path,
    name: &str,
    source: &str,
    lir: &Program,
    rom: &Path,
    at: &[u32],
) {
    const MAP0: u16 = 0x9800;
    let first = lir.maps[0].first_tile;
    assert!(lir.maps.iter().all(|m| m.first_tile == first));
    let layout = ldh_lower::layout_map(lir);
    let sym = std::fs::read_to_string(rom.with_extension("sym")).unwrap();
    let plan = Plan::new(&layout, &Symbols::parse(&sym)).unwrap();
    let mut serve =
        Serve::start(bin, work, Some((&format!("tiles-{name}"), rom))).expect("gbcli serve");
    serve.call(gbcli_protocol::Op::Run(plan.ready())).unwrap();
    // Read as the interpreter's screen after k ticks (streamer.rs).
    let maps = crate::streamer::hardware_maps(&mut serve, &plan, &sym, at);
    let parses = vec![ldh_syntax::check(&format!("{name}.ldh"), source)];
    let checked = ldh_check::check(&parses);
    let mut run = ldh_interp::Interp::new(&checked).expect("starts");
    let mut at: Vec<(u32, Vec<u8>)> = at.iter().copied().zip(maps).collect();
    at.sort_by_key(|(k, _)| *k);
    let mut wrong = Vec::new();
    for (tick, rom_map) in at {
        while run.ticks() < tick {
            run.tick(&[]).expect("ticks");
        }
        let mut drawn = 0;
        for i in 0..1024u16 {
            if let Some(kind) = run.tile_kind_at(MAP0 + i) {
                drawn += 1;
                if rom_map[usize::from(i)] != first + kind as u8 {
                    wrong.push(format!(
                        "after {tick} ticks, cell ({}, {}): ROM tile {}, interpreter kind {kind}",
                        i % 32,
                        i / 32,
                        rom_map[usize::from(i)]
                    ));
                }
            }
        }
        assert!(drawn > 0, "{name}: no map tile after {tick} ticks");
    }
    assert!(
        wrong.is_empty(),
        "{name}: {} cells differ (first tile {first}):\n{}",
        wrong.len(),
        wrong[..wrong.len().min(20)].join("\n")
    );
}

/// Three maps of 200 × 28 cells, 16,800 bytes, past ROM0's 16 KB alone:
/// one shown and streamed, the two naming bank `Far` read through a
/// handle chosen from an array (`MapPropsAt`), by `tile_at` and from a
/// `proc`.
fn past_rom0() -> String {
    format!(
        r#"game PastRom0 {{ target: dmg, edition: 1 }}
tiles ts (a, b, c, d)
tileprops ts {{ solid: [b, d] }}
map m1 cell 8 {LEGEND} """
{}
"""
map m2 cell 8 bank Far {LEGEND} """
{}
"""
map m3 cell 8 bank Far {LEGEND} """
{}
"""
let OTHERS: map[2] = [m2, m3]
var t: u8 = 0
var j: u8 = 0
var x: i16 = 0
var s0: bool = false
var s1: bool = false
var k0: ts.Tile = ts.a
var k1: ts.Tile = ts.a
proc probe(cx: i16) {{
  k1 = tile_at(m3, cx, 20)
}}
scene Level {{
  map m1
  every frame {{
    t += 1
    j = t % 2
    x += 2
    camera.x += 4
    s0 = props_at(OTHERS[j], x, 11).solid
    s1 = props_at(m1, x + 3, 4).solid
    k0 = tile_at(m2, x + 1, 27)
    probe(x + 5)
  }}
}}
start Level
"#,
        pattern(200, 28, 0),
        pattern(200, 28, 1),
        pattern(200, 28, 2)
    )
}

/// Criterion Tzb: a banked game whose maps pass ROM0 builds through `ldh
/// build`'s pipeline (the measuring build, the plan, the banked build),
/// its maps outside ROM0 and the two naming bank `Far` in one bank, and
/// agrees with the interpreter.
#[test]
fn a_game_whose_maps_pass_rom0_builds_banked_and_agrees() {
    let Some(bin) = gbcli() else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    let src = past_rom0();
    let p = lowered("pastrom0", &src, true);
    let cells: usize = p.maps.iter().map(|m| m.cells.len()).sum();
    assert!(cells > 16 * 1024, "{cells}");
    let work = workdir("mapbanks", "pastrom0");
    let Some((rom, plan)) = build_banked(&bin, &work, "pastrom0", &p) else {
        return;
    };
    let (m2, m3) = (handle(&p, "m2"), handle(&p, "m3"));
    assert_eq!(
        plan.place(Unit::Map(m2)),
        plan.place(Unit::Map(m3)),
        "{plan:?}"
    );
    for h in 0..p.maps.len() {
        let bank = bank_of(&rom, &format!("MapCells{h}"));
        assert!(bank.is_some_and(|b| b > 0), "MapCells{h} in bank {bank:?}");
    }
    if let Some(v) = diverges(&bin, &work, "pastrom0", &src, &p, &rom, 80) {
        panic!("diverges:\n{v}");
    }
    tiles_agree(&bin, &work, "pastrom0", &src, &p, &rom, &[1, 20, 40, 79]);
}
