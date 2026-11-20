//! ldh-gbcli's measuring library without gbcli (leaf IWNaTi): each tick's
//! cost folded into the worst tick per scene, scene-change ticks exempt
//! (06 ▸ Budgets), overruns counted (rulings ▸ Twelfth round 25); and what
//! a layout map tells a measurement to read.

use ldh_gbcli::measure::{Counter, Probe, SceneByte, TickCost, report};
use ldh_ir::Layout;

const FRAME_M: u64 = 17_556;

/// A resolver for layouts that name absolute addresses only; it has no
/// symbols.
fn absolute(a: &ldh_ir::Address) -> Result<u16, ldh_gbcli::HarnessError> {
    match a.base {
        ldh_ir::AddressBase::Absolute(n) => Ok(n + a.offset as u16),
        // `hTickOff`, which the probe asks for by symbol: a ROM with none.
        ldh_ir::AddressBase::Symbol(_) => Err(ldh_gbcli::HarnessError::Layout("no symbols".into())),
    }
}

fn names(list: &[&str]) -> Vec<String> {
    list.iter().map(|s| (*s).to_owned()).collect()
}

fn tick(tick: u32, scene: u8, next: u8, m: u64) -> TickCost {
    TickCost {
        tick,
        scene: Some(scene),
        next: Some(next),
        scene_started: scene != next,
        display_off: None,
        cut_wait: 0,
        m,
    }
}

#[test]
fn each_scene_reports_its_worst_tick_and_its_share_of_the_frame() {
    let costs = [
        tick(0, 0, 0, 1_000),
        tick(1, 0, 0, 12_330),
        tick(2, 0, 0, 900),
        tick(3, 1, 1, 7_387),
        tick(4, 1, 1, 7_000),
    ];
    let r = report(&costs, &names(&["Level", "TheEnd"]), FRAME_M);
    assert_eq!(r.frame_m, FRAME_M);
    assert_eq!(r.scenes.len(), 2);
    let level = &r.scenes[0];
    assert_eq!(level.scene, "Level");
    assert_eq!(level.ticks, 3);
    let worst = level.worst.expect("a worst tick");
    assert_eq!((worst.tick, worst.m), (1, 12_330));
    // 12,330 / 17,556 = 70.23%: tenths of a percent, rounded.
    assert_eq!(worst.per_mille, 702);
    let end = &r.scenes[1];
    assert_eq!(end.scene, "TheEnd");
    assert_eq!(
        end.worst.map(|w| (w.tick, w.m, w.per_mille)),
        Some((3, 7_387, 421))
    );
}

/// The tick that applies a `goto` runs behind the display-off cut, so it is
/// reported but never the scene's worst (06 ▸ Budgets).
#[test]
fn a_scene_change_tick_is_reported_and_exempt() {
    let costs = [
        tick(0, 0, 0, 5_000),
        tick(1, 0, 1, 15_944),
        tick(2, 1, 1, 3_000),
    ];
    let r = report(&costs, &names(&["Level", "GameOver"]), FRAME_M);
    let level = &r.scenes[0];
    assert_eq!(level.ticks, 1);
    assert_eq!(level.worst.map(|w| (w.tick, w.m)), Some((0, 5_000)));
    assert_eq!(level.changes.len(), 1);
    let change = &level.changes[0];
    assert_eq!(
        (change.tick, change.m, change.to.as_str()),
        (1, 15_944, "GameOver")
    );
    assert_eq!(change.per_mille, 908);
    assert!(r.scenes[1].changes.is_empty());
}

/// A tick over the frame counts as an overrun; an exempt one never does.
#[test]
fn overruns_are_counted_per_scene_and_the_worst_is_named() {
    let costs = [
        tick(0, 0, 0, 18_000),
        tick(1, 0, 0, 18_940),
        tick(2, 0, 0, 17_556),
        tick(3, 0, 1, 30_000),
    ];
    let r = report(&costs, &names(&["Level", "GameOver"]), FRAME_M);
    let level = &r.scenes[0];
    assert_eq!(level.overran, 2, "17,556 fits the frame exactly");
    let over = r.overruns();
    assert_eq!(over.len(), 1, "one warning per scene, on its worst tick");
    assert_eq!(over[0].0, "Level");
    assert_eq!((over[0].1.tick, over[0].1.m), (1, 18_940));
}

#[test]
fn a_scene_never_entered_is_listed_with_no_ticks() {
    let costs = [tick(0, 0, 0, 100)];
    let r = report(&costs, &names(&["A", "B"]), FRAME_M);
    assert_eq!(r.scenes[1].scene, "B");
    assert_eq!(r.scenes[1].ticks, 0);
    assert!(r.scenes[1].worst.is_none());
}

/// A scene byte past the layout's names is shown by its number, never
/// dropped or folded into another scene.
#[test]
fn a_scene_byte_with_no_name_is_shown_by_number() {
    let costs = [tick(0, 0, 0, 100), tick(1, 7, 7, 200)];
    let r = report(&costs, &names(&["A"]), FRAME_M);
    assert_eq!(r.scenes.len(), 2);
    assert_eq!(r.scenes[1].scene, "#7");
    assert_eq!(r.scenes[1].worst.map(|w| w.m), Some(200));
}

/// A ROM whose scene is not read is one scene, the game.
#[test]
fn without_a_scene_byte_the_game_is_one_scene() {
    let costs = [
        TickCost {
            tick: 0,
            scene: None,
            next: None,
            scene_started: false,
            display_off: None,
            cut_wait: 0,
            m: 40,
        },
        TickCost {
            tick: 1,
            scene: None,
            next: None,
            scene_started: false,
            display_off: None,
            cut_wait: 0,
            m: 50,
        },
    ];
    let r = report(&costs, &[], FRAME_M);
    assert_eq!(r.scenes.len(), 1);
    assert_eq!(r.scenes[0].scene, "game");
    assert_eq!(r.scenes[0].worst.map(|w| w.tick), Some(1));
}

/// On a tie the first tick is the worst, so the report is stable.
#[test]
fn the_first_of_equal_ticks_is_the_worst() {
    let costs = [tick(0, 0, 0, 500), tick(1, 0, 0, 500)];
    let r = report(&costs, &names(&["A"]), FRAME_M);
    assert_eq!(r.scenes[0].worst.map(|w| w.tick), Some(0));
}

const LAYOUT: &str = r#"{
  "$ready": "[wReady] == 1",
  "ticks": { "address": "$C001", "type": "u32" },
  "scene": { "address": "$C005", "type": "enum:A,B" },
  "vars.gy": { "address": "$C010", "type": "u8" }
}"#;

#[test]
fn a_layout_names_the_ready_test_the_tick_counter_and_the_scene() {
    let layout = Layout::from_json(LAYOUT).unwrap();
    let probe = Probe::from_layout(&layout, absolute).unwrap();
    assert_eq!(probe.ready.as_deref(), Some("[wReady] == 1"));
    assert_eq!(probe.counter, Counter::U32(0xC001));
    assert_eq!(
        probe.scene,
        Some(SceneByte {
            at: 0xC005,
            names: names(&["A", "B"])
        })
    );
}

#[test]
fn a_symbol_address_resolves_through_the_callers_symbols() {
    let text = r#"{
  "ticks": { "address": "wTicks", "type": "u16" },
  "scene": { "address": "wScene", "type": "enum:Level" }
}"#;
    let layout = Layout::from_json(text).unwrap();
    let probe = Probe::from_layout(&layout, |a| match &a.base {
        ldh_ir::AddressBase::Symbol(s) if s == "wTicks" => Ok(0xC000),
        ldh_ir::AddressBase::Symbol(s) if s == "wScene" => Ok(0xC002),
        _ => Err(ldh_gbcli::HarnessError::Layout("no such symbol".into())),
    })
    .unwrap();
    assert_eq!(probe.counter, Counter::U16(0xC000));
    assert_eq!(probe.scene.unwrap().at, 0xC002);
    assert_eq!(probe.ready, None);
}

#[test]
fn a_layout_without_a_tick_counter_cannot_be_measured() {
    let text = r#"{ "scene": { "address": "$C005", "type": "enum:A" } }"#;
    let layout = Layout::from_json(text).unwrap();
    let e = Probe::from_layout(&layout, absolute).unwrap_err();
    assert!(e.to_string().contains("ticks"), "{e}");
    assert_eq!(e.exit_code(), 4);
}

#[test]
fn a_tick_counter_of_another_width_is_refused() {
    let text = r#"{ "ticks": { "address": "$C001", "type": "u8" } }"#;
    let layout = Layout::from_json(text).unwrap();
    let e = Probe::from_layout(&layout, absolute).unwrap_err();
    assert!(e.to_string().contains("u16 or u32"), "{e}");
}

#[test]
fn a_scene_that_is_not_an_enum_is_refused() {
    let text = r#"{
  "ticks": { "address": "$C001", "type": "u16" },
  "scene": { "address": "$C005", "type": "u8" }
}"#;
    let layout = Layout::from_json(text).unwrap();
    let e = Probe::from_layout(&layout, absolute).unwrap_err();
    assert!(e.to_string().contains("enum"), "{e}");
}

#[test]
fn the_counter_names_the_boundary_a_tick_ends_on() {
    let p16 = Probe {
        ready: None,
        counter: Counter::U16(0xC000),
        scene: None,
        scene_starts: None,
        tick_off: None,
        cut: None,
    };
    assert_eq!(p16.counter.reads(9).unwrap(), "u16[$C000] == 9");
    assert!(p16.counter.reads(0x1_0000).is_err());
    let p32 = Counter::U32(0xC001);
    assert_eq!(
        p32.reads(0x1_0002).unwrap(),
        "u16[$C001] == 2 && u16[$C003] == 1"
    );
}
