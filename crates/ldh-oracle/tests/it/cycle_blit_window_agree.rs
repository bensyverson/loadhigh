//! `sprites cycle`, the window blank and races in procs (from review rv177): `sprites cycle` under churn, across scenes that
//! hold different groups, with zero or one ordinal; compared with the
//! interpreter entry by entry, as sprite_cycle_rom.rs compares.

use std::collections::BTreeMap;

use gbcli_protocol::{ImageAsset, ImageKind, ObjectSize, TileEntry};
use ldh_interp::{Art, ConvertedImage, Interp, Placement, TraceShape};
use ldh_ir::Input;
use ldh_ir::lir::{ArtObject, SheetArt};
use ldh_oracle::compare;
use ldh_oracle::gbcli::{Plan, Serve, Steps, Symbols, run_rom};

use crate::built_roms::{build, optimized};
use crate::support::{gbcli, workdir};

fn lowering_art(sheets: &[(&str, u16)]) -> Vec<SheetArt> {
    sheets
        .iter()
        .map(|&(name, cols)| SheetArt {
            name: name.into(),
            tiles: vec![0x55; usize::from(cols) * 32],
            width: 8 * cols,
            height: 16,
            frames: vec![
                (0..cols)
                    .map(|c| ArtObject {
                        dx: 8 * c,
                        dy: 0,
                        tile: 2 * c,
                        flip_x: false,
                        flip_y: false,
                    })
                    .collect(),
            ],
        })
        .collect()
}

fn interp_art(sheets: &[(&str, u16)]) -> Art {
    let image = |name: &str, cols: u32| ConvertedImage {
        asset: ImageAsset {
            kind: ImageKind::Sprites,
            source: format!("assets/sprites/{name}.png"),
            label: name.to_owned(),
            width: cols,
            height: 2,
            tiles: cols * 2,
            frames: Some(1),
            objects: Some(cols),
            object_size: Some(ObjectSize::Tall),
            obp: None,
            preview: String::new(),
            tile_map: (0..cols)
                .map(|c| {
                    Some(TileEntry {
                        index: c * 2,
                        flip: Default::default(),
                        palette: None,
                    })
                })
                .collect(),
            gbc: None,
        },
        data: vec![0x55; cols as usize * 32],
    };
    Art {
        shades: Vec::new(),
        palettes: Default::default(),
        images: sheets
            .iter()
            .map(|&(n, c)| (n.to_owned(), image(n, u32::from(c))))
            .collect::<BTreeMap<_, _>>(),
        fonts: BTreeMap::new(),
    }
}

fn visible(oam: &[u8]) -> Vec<(i32, i32)> {
    oam.chunks(4)
        .filter(|e| e[0] != 0)
        .map(|e| (i32::from(e[1]) - 8, i32::from(e[0]) - 16))
        .collect()
}

/// The ROM's shadow OAM against the interpreter's table at every tick,
/// and the traces; returns how many distinct orders were seen.
fn cycle_agrees(name: &str, source: &str, sheets: &[(&str, u16)], ticks: u32) -> usize {
    let Some(bin) = gbcli() else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return 0;
    };
    let work = workdir("rv177", name);
    let parses = Box::leak(Box::new(vec![ldh_syntax::check("cycle.ldh", source)]));
    let checked = ldh_check::check(parses);
    assert!(checked.runnable().is_some(), "{:?}", checked.diagnostics);
    let lir =
        optimized(ldh_lower::lower_with_art(&checked, &lowering_art(sheets)).expect("lowers"));
    let oam_at = lir.memory.symbol("wOAM").expect("a shadow OAM").address;
    let layout = ldh_lower::layout_map(&lir);
    let asm = ldh_gb::emit(&lir).expect("emits");
    let Some(rom) = build(&bin, &work, name, &asm) else {
        panic!("no rom");
    };
    let sym = std::fs::read_to_string(rom.with_extension("sym")).unwrap();
    let plan = Plan::new(&layout, &Symbols::parse(&sym)).unwrap();
    let art = interp_art(sheets);
    let mut interp = Interp::new(&checked).unwrap();
    let mut shape = TraceShape::from_layout(&layout);
    shape.lines = shape.display;
    interp.set_shape(shape);
    interp.set_placement(Placement {
        sheets: art.images.clone(),
        ..Placement::default()
    });
    let mut serve = Serve::start(&bin, &work, Some((&format!("{name}-oam"), &rom))).unwrap();
    let (mut steps, _) = Steps::start(&mut serve, &plan).unwrap();
    let reads: Vec<u16> = (0..160).map(|i| oam_at + i).collect();
    let mut differ = Vec::new();
    let mut orders = std::collections::BTreeSet::new();
    let mut records = Vec::new();
    for t in 0..ticks {
        interp.tick(&[]).unwrap();
        records.push(interp.record());
        let want = interp.object_positions(&art);
        let stop = steps
            .tick_writing(&mut serve, &plan, &[], &[], &[], &reads)
            .unwrap();
        let got = visible(&stop.reads);
        if got != want {
            differ.push(format!("tick {t}:\n  rom    {got:?}\n  interp {want:?}"));
        }
        orders.insert(want);
    }
    assert!(differ.is_empty(), "{}", differ.join("\n"));
    let mut serve = Serve::start(&bin, &work, Some((&format!("{name}-trace"), &rom))).unwrap();
    let input = Input {
        ticks,
        keys: Vec::new(),
        pokes: Vec::new(),
    };
    let rom_records = run_rom(&mut serve, &plan, &input).unwrap();
    let v = compare(&records, &rom_records, &plan.scope(), "rom");
    assert!(v.agrees(), "{v}");
    orders.len()
}

const DOTS: [(&str, u16); 3] = [("dot", 1), ("wide", 2), ("ship", 2)];

/// Dots that walk right off the screen and die, respawned in the gaps;
/// wides that blink `visible`; a kept ship pool of two; all mid-cycle.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_churn_spawn_kill_and_blink_mid_cycle_agrees() {
    let src = "game C { target: dmg, edition: 1 }
sprite dot 8x16 (a)
sprite wide 16x16 (a)
sprite ship 16x16 (a)
var t: u8 = 0
actor Dot 8x16 sprite dot {
  sp: u8 = 1
  loop {
    pos.x += sp as px
    if pos.x > 168 { kill }
    yield
  }
}
actor Wide 16x16 sprite wide {
  k: u8 = 0
  loop {
    k += 1
    visible = (k & 3) != 0
    yield
  }
}
actor Ship 16x16 sprite ship {
  loop { yield }
}
pool ships: Ship[2]
pool dots: Dot[30]
pool wides: Wide[8]
scene First {
  sprites cycle keep Ship
  spawn Ship(pos: (72, 120)) in ships
  spawn Ship(pos: (40, 40)) in ships
  for i in 0..8 {
    spawn Wide(pos: ((i * 18) as px, 40), k: i) in wides
  }
  loop {
    t += 1
    if (t & 1) == 0 {
      spawn Dot(pos: (-6, 40), sp: (t & 7) + 1) in dots else { }
      spawn Dot(pos: (-3, 30), sp: (t & 3) + 1) in dots else { }
    }
    yield
  }
}
start First
";
    let n = cycle_agrees("churn", src, &DOTS, 120);
    assert!(n > 8, "{n} orders");
}

/// Two scenes that hold different groups: First holds `dots` and Wide's
/// pool, Second holds `wides2` and Dot's single slot and no ship, so its
/// walk is other; the goto lands on an odd tick (mid-sweep).
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_goto_between_scenes_holding_different_groups_agrees() {
    let src = "game C { target: dmg, edition: 1 }
sprite dot 8x16 (a)
sprite wide 16x16 (a)
sprite ship 16x16 (a)
actor Dot 8x16 sprite dot {
  loop { yield }
}
actor Wide 16x16 sprite wide {
  loop { yield }
}
actor Ship 16x16 sprite ship {
  loop { yield }
}
pool dots: Dot[24]
pool wides: Wide[8]
pool wides2: Wide[20]
scene First {
  sprites cycle keep Ship
  spawn Ship(pos: (72, 40))
  for i in 0..24 {
    spawn Dot(pos: ((i * 6) as px, 40)) in dots
  }
  for i in 0..8 {
    spawn Wide(pos: ((i * 18) as px, 40)) in wides
  }
  wait 23
  goto Second
}
scene Second {
  sprites cycle
  spawn Dot(pos: (4, 40))
  for i in 0..20 {
    spawn Wide(pos: ((i * 7) as px, 40)) in wides2
  }
  wait 27
  goto First
}
start First
";
    let n = cycle_agrees("scenes", src, &DOTS, 110);
    assert!(n > 8, "{n} orders");
}

/// Every drawing kind kept: no ordinal at all.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_cycle_with_no_ordinal_agrees() {
    let src = "game C { target: dmg, edition: 1 }
sprite ship 16x16 (a)
actor Ship 16x16 sprite ship {
  loop { pos.x += 1 \n yield }
}
pool ships: Ship[3]
scene First {
  sprites cycle keep Ship
  spawn Ship(pos: (72, 40)) in ships
  spawn Ship(pos: (10, 40)) in ships
  loop { yield }
}
start First
";
    cycle_agrees("none", src, &[("ship", 2)], 30);
}

/// One ordinal, which is dead half the time.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_cycle_of_one_ordinal_agrees() {
    let src = "game C { target: dmg, edition: 1 }
sprite dot 8x16 (a)
actor Dot 8x16 sprite dot {
  k: u8 = 0
  loop {
    k += 1
    visible = (k & 2) != 0
    yield
  }
}
scene First {
  sprites cycle
  spawn Dot(pos: (72, 40))
  loop { yield }
}
start First
";
    cycle_agrees("one", src, &[("dot", 1)], 30);
}

/// A cycled scene beside an uncycled one: going to the uncycled scene
/// and back resets the cycle on both.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_cycled_and_an_uncycled_scene_agree() {
    let src = "game C { target: dmg, edition: 1 }
sprite dot 8x16 (a)
actor Dot 8x16 sprite dot {
  loop { yield }
}
pool dots: Dot[30]
scene First {
  sprites cycle
  for i in 0..30 {
    spawn Dot(pos: ((i * 5) as px, 40)) in dots
  }
  wait 13
  goto Plain
}
scene Plain {
  for i in 0..30 {
    spawn Dot(pos: ((i * 5) as px, 40)) in dots
  }
  wait 5
  goto First
}
start First
";
    cycle_agrees("plain", src, &[("dot", 1)], 60);
}

/// The ROM's frames for each of `ticks` ticks of `source`, the sheets
/// given (display-off ticks included).
fn screens_agree(name: &str, source: &str, ticks: &[u32]) {
    for &t in ticks {
        let Some(d) =
            crate::window_screens::screen_differences(&format!("rv177-{name}-{t}"), source, t)
        else {
            return;
        };
        assert!(d.is_empty(), "{name} after {t} ticks:\n{}", d.join("\n"));
    }
}

/// A `cut`'s body that goes to a scene with another window: the display-off
/// start blanks B's window rows after the body.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_goto_in_a_cut_body_blanks_the_new_window_rows() {
    let src = r#"game WinCut { target: dmg, edition: 1 }
scene A {
  hud bottom 2
  text "F16ABCD" at (1, 16) on fixed
  text "F17CDEF" at (1, 17) on fixed
  wait 2
  cut { goto B }
}
scene B {
  hud top 2
  text "G0" at (1, 0) on fixed
  text "C5XYZ" at (6, 5) on bg
  loop { yield }
}
start A
"#;
    screens_agree("cut-goto", src, &[4, 6]);
}

/// A display-off `cut` with no scene change blanks nothing: the window's
/// text stays on both.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_cut_without_a_goto_blanks_nothing() {
    let src = r#"game WinCutStay { target: dmg, edition: 1 }
var n: u8 = 0
scene A {
  hud top 2
  text "F0ABCD" at (1, 0) on fixed
  wait 3
  cut { n += 1 }
  text "G1" at (1, 1) on fixed
  loop { yield }
}
start A
"#;
    screens_agree("cut-stay", src, &[9, 11]);
}

/// A restart of the running scene (a goto to itself) blanks its own
/// window rows: the text drawn before the restart is gone on both.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_restart_blanks_its_own_window_rows() {
    let src = r#"game WinRestart { target: dmg, edition: 1 }
var n: u8 = 0
scene A {
  hud top 2
  if n == 0 {
    text "F0ABCD" at (1, 0) on fixed
    text "F1ABCD" at (1, 1) on fixed
  }
  n += 1
  wait 2
  if n < 2 { goto A }
  loop { yield }
}
start A
"#;
    screens_agree("restart", src, &[2, 3, 4, 6]);
}

/// A messages box over a top hud: window rows from two settings.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_goto_to_a_hud_and_messages_scene_blanks_both() {
    let src = r#"game WinMsgs { target: dmg, edition: 1 }
scene A {
  hud top 4
  text "F0ABCDEFGH" at (1, 0) on fixed
  text "F1ABCDEFGH" at (1, 1) on fixed
  text "F2ABCDEFGH" at (1, 2) on fixed
  text "F3ABCDEFGH" at (1, 3) on fixed
  wait 2
  goto B
}
scene B {
  hud top 1
  messages rows 3 at row 15
  text "G" at (1, 0) on fixed
  text "M" at (1, 15) on fixed
  loop { yield }
}
start A
"#;
    screens_agree("msgs", src, &[4, 6]);
}

use crate::rv114_probes::{agrees_or_is_refused, must_agree, ticks};

/// A proc's race placed in a script's own race branch that waits, and
/// lost by it: the proc's race runs in the branch's turn, then the outer
/// race goes on and its `finally` runs once.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_procs_race_inside_a_waiting_race_branch_agrees() {
    let src = "game G { target: dmg, edition: 1 }
var n: u8 = 0
var m: u8 = 0
var f: u8 = 0
proc step() {
  race { n += 1 } with { n = 99 } finally { m += 1 }
}
scene S {
  race {
    loop {
      step()
      yield
    }
  } with {
    wait 4
  } finally { f += 1 }
  step()
  loop { yield }
}
start S
";
    must_agree("rv177-prace-in-race", src, &ticks(9));
}

/// A `return` from the first branch of a proc's race with no `finally`,
/// the proc placed inside a script race whose `finally` must still run
/// once, later.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_return_out_of_a_procs_race_inside_a_script_race_agrees() {
    let src = "game G { target: dmg, edition: 1 }
var n: u8 = 0
var f: u8 = 0
proc early(k: u8) {
  race {
    if k > 1 { return }
    n += 10
  } with { n = 99 }
  n += 1
}
scene S {
  race {
    early(2)
    early(0)
    wait 3
  } with {
    wait 2
  } finally { f += 1 }
  early(5)
  loop { yield }
}
start S
";
    agrees_or_is_refused("rv177-prace-return", src, &ticks(7), "return");
}

/// A `par` in a fn whose value is used: every branch, then the result.
#[test]
fn a_par_in_a_fn_with_a_result_agrees() {
    let src = "game G { target: dmg, edition: 1 }
var n: u8 = 0
var r: u8 = 0
fn twice(k: u8) -> u8 {
  var a: u8 = 1
  par { a += k } with { a = a * 2 } finally { a += 1 }
  race { a += 3 } with { a = 0 }
  return a
}
scene S {
  r = twice(3)
  wait 1
  r = twice(r)
  loop { yield }
}
start S
";
    agrees_or_is_refused("rv177-par-fn", src, &ticks(4), "fn");
}
