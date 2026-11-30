//! Question 640 (a), rulings ▸ Ninety-fifth round 1 (leaf cJbnRh): a tick
//! that runs with the display off (the ROM's `hTickOff`: power-on's first
//! tick, and a cut scene's first tick, which draws its picture) is listed
//! apart and exempt from the budget, like a scene-change tick. A `goto X
//! seamless` keeps the display on, so neither its change tick nor the new
//! scene's first tick is exempt (06 ▸ Budgets, Revision 460). The cases
//! that run need gbcli: `LDH_GBCLI`, else a sibling checkout's debug
//! build; without one they say so and pass.

use std::path::{Path, PathBuf};
use std::process::Command;

use gbcli_protocol::{WriteArg, WriteKind};
use ldh_gbcli::Serve;
use ldh_gbcli::measure::report;
use ldh_gbcli::measure::{Counter, Probe, SceneByte, Script, TICK_OFF, TickCost, measure_ticks};
use ldh_ir::Layout;

const FRAME_M: u64 = 17_556;

fn names(list: &[&str]) -> Vec<String> {
    list.iter().map(|s| (*s).to_owned()).collect()
}

/// A tick of scene `scene` that leaves it in `next`, a scene start when
/// they differ, with the display off or on as `off` says.
fn t(tick: u32, scene: u8, next: u8, off: bool, m: u64) -> TickCost {
    TickCost {
        tick,
        scene: Some(scene),
        next: Some(next),
        scene_started: scene != next,
        display_off: Some(off),
        cut_wait: 0,
        m,
    }
}

#[test]
fn a_display_off_tick_is_listed_apart_and_never_gated() {
    let costs = [
        t(0, 0, 0, true, 20_845),
        t(1, 0, 0, false, 16_091),
        t(2, 0, 0, false, 15_880),
    ];
    let r = report(&costs, &names(&["Level"]), FRAME_M);
    let level = &r.scenes[0];
    assert_eq!(level.ticks, 2, "the display-off tick is not a gated tick");
    assert_eq!(level.worst.map(|w| (w.tick, w.m)), Some((1, 16_091)));
    assert_eq!(
        level.overran, 0,
        "an exempt tick over the frame is no overrun"
    );
    assert_eq!(
        level
            .display_off
            .iter()
            .map(|f| (f.tick, f.m, f.per_mille))
            .collect::<Vec<_>>(),
        [(0, 20_845, 1187)]
    );
    assert!(level.changes.is_empty());
    assert!(r.overruns().is_empty());
}

/// A cut scene change: the `goto` tick is a change, and the new scene's
/// first tick, with the display off, is listed under the new scene.
#[test]
fn a_cut_starts_the_new_scene_with_an_exempt_display_off_tick() {
    let costs = [
        t(0, 0, 0, false, 900),
        t(1, 0, 1, false, 8_000),
        t(2, 1, 1, true, 21_127),
        t(3, 1, 1, false, 3_000),
    ];
    let r = report(&costs, &names(&["Level", "Over"]), FRAME_M);
    assert_eq!(r.scenes[0].changes.len(), 1);
    assert_eq!(r.scenes[0].changes[0].tick, 1);
    assert_eq!(r.scenes[0].ticks, 1);
    let over = &r.scenes[1];
    assert_eq!(over.ticks, 1);
    assert_eq!(over.worst.map(|w| w.tick), Some(3));
    assert_eq!(
        over.display_off.iter().map(|f| f.tick).collect::<Vec<_>>(),
        [2]
    );
}

/// A seamless change keeps the display on: the tick after the `goto` runs
/// with it on, so the change tick is gated in the old scene and the new
/// scene's first tick is gated in the new one.
#[test]
fn a_seamless_change_and_its_first_tick_stay_gated() {
    let costs = [
        t(0, 0, 0, false, 900),
        t(1, 0, 1, false, 13_500),
        t(2, 1, 1, false, 19_000),
        t(3, 1, 1, false, 3_000),
    ];
    let r = report(&costs, &names(&["Level", "Over"]), FRAME_M);
    let level = &r.scenes[0];
    assert!(level.changes.is_empty(), "a seamless change is not exempt");
    assert_eq!(level.ticks, 2);
    assert_eq!(level.worst.map(|w| w.tick), Some(1));
    let over = &r.scenes[1];
    assert!(over.display_off.is_empty());
    assert_eq!(over.ticks, 2);
    assert_eq!(over.worst.map(|w| (w.tick, w.m)), Some((2, 19_000)));
    assert_eq!(over.overran, 1);
    assert_eq!(r.overruns().len(), 1);
}

/// A ROM that keeps no `hTickOff` (no write queue; S7's) never turns the
/// display off for a tick: every scene change stays exempt, as before.
#[test]
fn without_tick_off_every_scene_change_stays_exempt() {
    let mut costs = [
        t(0, 0, 0, false, 900),
        t(1, 0, 1, false, 8_000),
        t(2, 1, 1, false, 3_000),
    ];
    for c in &mut costs {
        c.display_off = None;
    }
    let r = report(&costs, &names(&["A", "B"]), FRAME_M);
    assert_eq!(r.scenes[0].changes.len(), 1);
    assert_eq!(r.scenes[1].ticks, 1);
    assert!(r.scenes[1].display_off.is_empty());
}

/// A change on the last tick measured: no later tick shows whether it cut,
/// and every change the backend builds cuts, so it stays exempt.
#[test]
fn a_change_on_the_last_tick_stays_exempt() {
    let costs = [t(0, 0, 0, false, 900), t(1, 0, 1, false, 8_000)];
    let r = report(&costs, &names(&["A", "B"]), FRAME_M);
    assert_eq!(r.scenes[0].changes.len(), 1);
    assert_eq!(r.scenes[0].ticks, 1);
}

/// A scene change in a display-off tick (a `goto` in a scene's first
/// tick) is listed once, as the change.
#[test]
fn a_change_in_a_display_off_tick_is_listed_as_the_change() {
    let costs = [t(0, 0, 1, true, 20_000), t(1, 1, 1, true, 9_000)];
    let r = report(&costs, &names(&["A", "B"]), FRAME_M);
    assert_eq!(r.scenes[0].changes.len(), 1);
    assert!(r.scenes[0].display_off.is_empty());
    assert_eq!(r.scenes[1].display_off.len(), 1);
}

/// The probe reads `hTickOff` by its symbol when the ROM keeps one, and
/// none when its `.sym` has no such label.
#[test]
fn the_probe_reads_tick_off_by_its_symbol() {
    let text = r#"{ "ticks": { "address": "wTicks", "type": "u32" } }"#;
    let layout = Layout::from_json(text).unwrap();
    let with = Probe::from_layout(&layout, |a| match &a.base {
        ldh_ir::AddressBase::Symbol(s) if s == "wTicks" => Ok(0xC000),
        ldh_ir::AddressBase::Symbol(s) if s == TICK_OFF => Ok(0xFF83),
        _ => Err(ldh_gbcli::HarnessError::Layout("no such symbol".into())),
    })
    .unwrap();
    assert_eq!(TICK_OFF, "hTickOff");
    assert_eq!(with.tick_off, Some(0xFF83));
    let without = Probe::from_layout(&layout, |a| match &a.base {
        ldh_ir::AddressBase::Symbol(s) if s == "wTicks" => Ok(0xC000),
        _ => Err(ldh_gbcli::HarnessError::Layout("no such symbol".into())),
    })
    .unwrap();
    assert_eq!(without.tick_off, None);
}

fn gbcli() -> Option<PathBuf> {
    if let Some(p) = std::env::var_os("LDH_GBCLI") {
        return Some(PathBuf::from(p));
    }
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .map(|a| a.join("gbcli/target/debug/gbcli"))
        .find(|p| p.is_file())
}

fn scratch(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("display-off-{name}"));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// A hand ROM shaped as ldh-gb's runtime with a write queue (runtime.asm ▸
/// MainLoop and VBlank, lifecycle.rs's cut): tick 0 runs with the LCD off;
/// a tick that finds `wGoto` set changes scene and bumps `wSceneStarts`,
/// spinning `GOTO_SPIN`, and arms the implicit cut (spinning `CUT_SPIN`
/// more) only for a cut goto (1), not a seamless one (2); the VBlank after
/// an armed cut turns the LCD off, and the main loop then spins
/// `PICTURE_SPIN` (the scene-start picture's gap) and runs the next tick,
/// which copies that into `hTickOff` and turns the LCD on after it; a
/// scene's first tick spins `FIRST_SPIN`. ldh-lower refuses
/// `goto … seamless` today, so no built ROM can show this.
const HAND: &str = "SECTION \"header\", ROM0[$0100]
\tnop
\tjp Start
\tds $0150 - @, 0
SECTION \"vblank vector\", ROM0[$0040]
\tjp VBlank
SECTION \"wram\", WRAM0[$C000]
wTicks:: ds 4
wReady:: db
wScene:: db
wSceneStarts:: dw
wGoto:: db
wFirst:: db
SECTION \"hram\", HRAM[$FF80]
hTickReady:: db
hLcdOff:: db
hTickOff:: db
hCutPending:: db
SECTION \"code\", ROM0[$0150]
DEF GOTO_SPIN EQU 1000
DEF FIRST_SPIN EQU 1500
DEF CUT_SPIN EQU 100
DEF PICTURE_SPIN EQU 300
Start:
\tdi
\tld sp, $E000
\tld hl, $C000
\tld b, 10
\txor a
.clr
\tld [hl+], a
\tdec b
\tjr nz, .clr
\tldh [hTickReady], a
\tldh [hTickOff], a
\tldh [hCutPending], a
.vblank
\tldh a, [$FF44]
\tcp 144
\tjr c, .vblank
\txor a
\tldh [$FF40], a
\tinc a
\tldh [hLcdOff], a
\tld [wReady], a
\txor a
\tldh [$FF0F], a
\tinc a
\tldh [$FFFF], a
\tei
MainLoop:
\tldh a, [hLcdOff]
\tand a
\tjr nz, .off
\thalt
\tldh a, [hLcdOff]
\tand a
\tjr nz, .off
\tldh a, [hTickReady]
\tand a
\tjr z, MainLoop
\tjr .tick
.off
\tld bc, PICTURE_SPIN
\tcall Spin
.tick
\tldh a, [hLcdOff]
\tldh [hTickOff], a
\txor a
\tldh [hTickReady], a
\tld a, [wFirst]
\tand a
\tjr z, .goto
\txor a
\tld [wFirst], a
\tld bc, FIRST_SPIN
\tcall Spin
.goto
\tld a, [wGoto]
\tand a
\tjr z, .count
\tcp 1
\tjr nz, .seamless
\tldh [hCutPending], a
\tld bc, CUT_SPIN
\tcall Spin
.seamless
\txor a
\tld [wGoto], a
\tld a, [wScene]
\txor 1
\tld [wScene], a
\tld hl, wSceneStarts
\tinc [hl]
\tld a, 1
\tld [wFirst], a
\tld bc, GOTO_SPIN
\tcall Spin
.count
\tld hl, wTicks
\tinc [hl]
\tjr nz, .ticked
\tinc hl
\tinc [hl]
.ticked
\tldh a, [hTickOff]
\tand a
\tjr z, MainLoop
\tld a, $91
\tldh [$FF40], a
\txor a
\tldh [hLcdOff], a
\tjr MainLoop
Spin:
\tdec bc
\tld a, b
\tor c
\tjr nz, Spin
\tret
VBlank:
\tpush af
\tldh a, [hCutPending]
\tand a
\tjr z, .ready
\tldh a, [$FF40]
\tres 7, a
\tldh [$FF40], a
\txor a
\tldh [hCutPending], a
\tinc a
\tldh [hLcdOff], a
\tpop af
\treti
.ready
\tld a, 1
\tldh [hTickReady], a
\tpop af
\treti
";

fn goto(kind: u8) -> Vec<WriteArg> {
    vec![WriteArg {
        kind: WriteKind::Poke,
        target: "$C008".to_owned(),
        bytes: vec![kind],
    }]
}

/// QIh: on a ROM shaped as ldh-gb's, a seamless `goto` at tick 3 and a cut
/// one at tick 7. The seamless change tick (3) is gated and is A's worst,
/// and B's first tick (4), with the display on, is gated and is B's worst;
/// the cut's change tick (7), back to A, is listed as B's change and A's first tick
/// after it (8), with the display off, is listed apart, though both cost
/// more than either gated worst. Power-on's tick 0 is listed apart too.
#[test]
fn a_seamless_start_is_gated_and_a_cut_start_is_listed_apart_on_a_rom() {
    let Some(bin) = gbcli() else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    let dir = scratch("hand");
    let rom = dir.join("hand.gb");
    ldh_gbcli::build_asm(&bin, &dir.join("build"), HAND, &rom).unwrap();
    std::fs::create_dir_all(dir.join(".gbcli")).unwrap();
    let mut serve = Serve::start(&bin, &dir, Some(("hand", &rom))).unwrap();
    let probe = Probe {
        ready: Some("[$C004] == 1".to_owned()),
        counter: Counter::U32(0xC000),
        scene: Some(SceneByte {
            at: 0xC005,
            names: names(&["A", "B"]),
        }),
        scene_starts: Some(0xC006),
        tick_off: Some(0xFF82),
        cut: None,
    };
    let script = Script {
        ticks: 12,
        keys: Vec::new(),
        pokes: vec![(3, goto(2)), (7, goto(1))],
    };
    let costs = measure_ticks(&mut serve, &probe, &script).unwrap();
    drop(serve);
    let offs: Vec<u32> = costs
        .iter()
        .filter(|c| c.display_off == Some(true))
        .map(|c| c.tick)
        .collect();
    assert_eq!(offs, [0, 8], "{costs:?}");
    let r = report(&costs, &names(&["A", "B"]), FRAME_M);
    let (a, b) = (&r.scenes[0], &r.scenes[1]);
    assert_eq!(a.worst.map(|w| w.tick), Some(3), "{r:?}");
    assert_eq!(b.worst.map(|w| w.tick), Some(4), "{r:?}");
    assert!(a.changes.is_empty(), "{r:?}");
    assert_eq!(b.changes.iter().map(|c| c.tick).collect::<Vec<_>>(), [7]);
    assert_eq!(
        a.display_off.iter().map(|f| f.tick).collect::<Vec<_>>(),
        [0, 8]
    );
    // A runs 1, 2, 3, 9, 10 and 11 gated; B 4, 5 and 6.
    assert_eq!((a.ticks, b.ticks), (6, 3), "{r:?}");
    let m = |tick: u32| costs[tick as usize].m;
    assert!(m(7) > m(3) && m(8) > m(4), "{costs:?}");
}

/// wCw: `ldh measure` on the built platformer reports its gameplay worst,
/// not power-on's display-off tick 0, which it lists apart. Tick 0 was
/// 20,845 M until leaf a640Bz: the platformer's sfx are declared with no
/// tone, so its `play`s are silent and now lower to nothing (patterns.md
/// Errata 48), saving tick 0's one `play`'s K11 store, 6 M.
#[test]
fn measure_of_the_platformer_reports_its_gameplay_worst() {
    let Some(bin) = gbcli() else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    let o = Command::new(env!("CARGO_BIN_EXE_ldh"))
        .args([
            "measure",
            "fixtures/programs/plat.ldh",
            // The figures are the lowering's own ROM's, before ldh-opt's passes
            // (2026-11-15-r7-passes.md has the optimized ones); ldh-gb's
            // peephole, the backend's, runs on it too (2026-11-16-r7-passes-2.md).
            "--passes",
            "none",
            "--logic-ticks",
            "20",
            "--json",
        ])
        .current_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("../.."))
        .env("LDH_GBCLI", &bin)
        .output()
        .unwrap();
    let out = String::from_utf8_lossy(&o.stdout).into_owned();
    assert_eq!(
        o.status.code(),
        Some(0),
        "{out}{}",
        String::from_utf8_lossy(&o.stderr)
    );
    let v: serde_json::Value = serde_json::from_str(out.trim()).unwrap();
    let level = &v["result"]["scenes"][0];
    assert_eq!(level["scene"], "Level", "{out}");
    assert_eq!(level["display_off"][0]["tick"], 0, "{out}");
    // Levers (c), the OAM tail clear, and (d), the cheaper appends
    // (2026-11-16, leaves rLOhJN and tsDkvT; the lowering's own ROM, so
    // the figures move with any runtime change: project/gotchas.md), then
    // ldh-gb's flat wide rows and register tracking (leaf 6VaFD7), which
    // run on every build, leaf xuQDza's Publish (-4 on tick 0), and leaf WcEyHo's wait with
    // interrupts off (+10), and review rv149 F1's `jp z` into the scene's
    // picture (+1), and leaf N9UfZG's `played` mark on tick 0's `play` (+6,
    // project/design/patterns.md Errata 97), and leaf f9OhQn's `display` kept at the
    // tick's start (+24, queue.asm ▸ QTickBegin), and leaf hfn8bI's blocked
    // count kept beside it there (+12), and question 917 (a)'s blank of
    // the window's HUD row in the off gap with the HUD's table named by a
    // byte (+113, hud.asm ▸ HudBlank, HudTable), and leaf Z0fLkr's window
    // staged at the scene start and taken with the frame, its words in
    // WRAM (+3), and leaf nm5d5K's wait on one byte (-3: the display-off
    // dispatch tests hTickReady's value, not hLcdOff), and leaf zfeQSz's
    // `display` words in WRAM, written through HL (-3, queue.asm ▸
    // QTickBegin; Errata 402): 19,176 before them. Then leaf PvAxmT's
    // kernel audit (+184): the hero's intent built by `platformer.pad()`
    // and passed to `try_jump`, which returns whether it jumped, and the
    // game's own hazard flag read from `Hit.hazard`. Then leaf BMbKFl's
    // in-place wide add (-87, ldh-gb chain.rs ▸ in_place): the hero's
    // `pos += vel` adds through HL without the round trip through hWide.
    // Then leaf nWdjSb's pointer tracking (-174, ldh-gb track/ind.rs): a field
    // read through a pointer after another through the same one steps HL
    // instead of loading the pointer again. Then leaf Im7MIu's meet (-62,
    // ldh-gb track/meet.rs): a label whose every way in is a forward jump
    // in its section or the line before starts from what they agree on.
    // Then leaf g1BPEM's forward solver (-5, ldh-gb track/walk.rs): loop
    // heads and layout-only back edges meet too, at the fixpoint, and the
    // meet keeps equalities each way in holds under its own numbers.
    // Then leaf mvgVEu's selection rules (-25, ldh-gb code.rs, cond.rs,
    // track/holds.rs): constants stored as `ld [hl], n`, compares
    // through C alone or swapped, `and a` for `cp 0`, and a constant A
    // holds not loaded again. Then leaf Ed4VPL's dead temporary stores
    // (-237, ldh-gb sm83/temps.rs): a store to hT0..hWide no way on reads
    // is deleted. Then leaf Y0tol5's jumps (-165, ldh-gb jumps.rs): a jump
    // to a jump threaded, a conditional pair inverted onto A's code laid
    // out after it, and `jr` where a label is in reach. Then leaf apJsSU's
    // second pointer held in `DE` (ldh-gb track/region.rs, hold.rs), and leaf
    // hcT1Nr's contract at exits (ldh-gb sm83/temps.rs): no temporary is live
    // at a return, so a store no way on reads before one is dead. Then leaf
    // xtKc8F's bytes held in B and C (-226, ldh-gb track/bytes.rs): a byte
    // or temporary loaded again comes from the copy the plant left in a
    // dead register, and its dead store goes. Then leaf waj8Ce's first
    // pointer argument in HL (-19, ldh-gb hlargs.rs): the caller's stores
    // into the callee's first pointer slot go, the callee spills HL there at
    // entry and serves its first prologue from HL. Then leaf RI4cLy's cheaper
    // object table (-219, ldh-gb sprites.asm).
    assert_eq!(level["display_off"][0]["m"], 16_429, "{out}");
    assert_eq!(level["ticks"], 19, "{out}");
    assert_ne!(level["worst"]["tick"], 0, "{out}");
    assert!(
        level["worst"]["m"].as_u64().unwrap() < 17_349,
        "the gameplay worst, not the picture: {out}"
    );
    assert_eq!(level["overran"], 0, "{out}");
    assert_eq!(v["warnings"], serde_json::json!([]), "{out}");
}

/// The text form lists a display-off tick under its scene, as it lists a
/// scene change. (Leaf zfeQSz moved tick 1 from 13,066 to 13,055 and tick
/// 0 from 17,505 to 17,502: QTickBegin's `display` words through HL are 3
/// M cheaper; the other 8 M are inferred, not profiled before the change:
/// the tick starting 3 M sooner moves where the HUD's STAT interrupt lands
/// in its line, and R7's profiles show STAT_vector at 89 or 97 M by that
/// phase, 89 in this tick after.) Leaf PvAxmT's kernel audit moved tick 1
/// to 13,247 and tick 0 to 17,686: `platformer.pad()`'s `Controls`, passed
/// to `try_jump`, its result, and the game's flag from `Hit.hazard`. Leaf
/// BMbKFl's in-place wide add (`pos += vel` through HL, with no round trip
/// through hWide) moved tick 1 to 13,160 and tick 0 to 17,599. Leaf nWdjSb's
/// pointer tracking (track/ind.rs: HL stepped from one field through a
/// pointer to the next) moved them to 12,978 and 17,425. Leaf Im7MIu's meet
/// (track/meet.rs: what every way into a label agrees on is kept there)
/// moved them to 12,940 and 17,363. Leaf g1BPEM's forward solver (loop
/// heads and layout-only back edges meet at its fixpoint, and the meet
/// keeps equalities by relation) moved them to 12,927 and 17,358. Leaf
/// mvgVEu's selection rules (`ld [hl], n`, compares through C alone or
/// swapped, `and a` for `cp 0`, a constant A holds not loaded again)
/// moved them to 12,910 and 17,333. Leaf Ed4VPL's dead temporary stores
/// (sm83/temps.rs: a store to hT0..hWide no way on reads is deleted) moved
/// them to 12,681 and 17,096. Leaf Y0tol5's jumps (threading, the
/// conditional pairs inverted onto A's code laid out after them, `jr` in
/// reach) moved them to 12,510 and 16,931. Leaf apJsSU's second pointer
/// held in `DE` (track/region.rs, track/hold.rs) and leaf hcT1Nr's
/// contract at exits (a store no way on reads before a return is dead)
/// moved them to 12,480 and 16,893. Leaf xtKc8F's bytes held in B and C
/// (track/bytes.rs: a reload served from a copy planted in a dead register)
/// moved them to 12,254 and 16,667. Leaf waj8Ce's first pointer argument in
/// HL (hlargs.rs: the caller's stores into the callee's first pointer slot
/// go, the callee spills HL there at entry) moved them to 12,227 and 16,648.
/// Leaf RI4cLy's cheaper object table (ldh-gb sprites.asm: the hero and the
/// walkers placed with the position held in registers) moved them to 12,008
/// and 16,429, 219 M each.
#[test]
fn measure_prints_a_display_off_tick_under_its_scene() {
    let Some(bin) = gbcli() else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    let o = Command::new(env!("CARGO_BIN_EXE_ldh"))
        .args([
            "measure",
            "fixtures/programs/plat.ldh",
            // The figures are the lowering's own ROM's, before ldh-opt's passes
            // (2026-11-15-r7-passes.md has the optimized ones); ldh-gb's
            // peephole, the backend's, runs on it too (2026-11-16-r7-passes-2.md).
            "--passes",
            "none",
            "--logic-ticks",
            "4",
        ])
        .current_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("../.."))
        .env("LDH_GBCLI", &bin)
        .output()
        .unwrap();
    let out = String::from_utf8_lossy(&o.stdout).into_owned();
    assert_eq!(o.status.code(), Some(0), "{out}");
    assert_eq!(
        out,
        "measured fixtures/programs/plat.ldh on dmg: 4 logic ticks, frame 17,556 M-cycles
scene Level: worst tick 1, 12,008 M-cycles (68.4%), of 3 ticks
  display-off tick 0: 16,429 M-cycles (93.6%), exempt
scene GameOver: not reached
"
    );
}
