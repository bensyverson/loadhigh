//! The platformer's layout keys, gbcli-free: `$display` (read after the
//! drain, by its `how`), `$measured` (the ROM's u16 counters, reported),
//! `$scoped` (a path compared only in its scene), and a camera the layout
//! holds in whole pixels (question 452 (d)).

use ldh_ir::{Display, Layout, Measured, Poke};
use ldh_oracle::gbcli::{HarnessError, Plan, Symbols};

const SYM: &str = "00:0200 MainLoop\n00:C000 wTicks\n00:C002 wScene\n00:C003 wCamX\n00:C005 wTear\n00:C007 wVBlanks\n00:C009 wTearUnallowed\nFF:FF90 hMapSelect\nFF:FF91 hDrainCount\n";

const LAYOUT: &str = r#"{
  "$ready": "pc == MainLoop",
  "ticks": {"address": "wTicks", "type": "u16"},
  "scene": {"address": "wScene", "type": "enum:Level,GameOver"},
  "camera.x": {"address": "wCamX", "type": "i16"},
  "scene_fields.won": {"address": "$D001", "type": "bool"},
  "maps.level.r3c2": {"address": "$D13E", "type": "u8"},
  "$display": {
    "tear": {"address": "wTear", "type": "u16", "how": "exact"},
    "shown": {"address": "hMapSelect", "type": "u8", "how": "bit3"},
    "backlog.visible": {"address": "hDrainCount", "type": "u8", "how": "empty"}
  },
  "$measured": {"vblanks": "wVBlanks", "tear_unallowed": "wTearUnallowed"},
  "$scoped": {"scene_fields.won": "Level", "maps.level.": "Level"}
}"#;

fn plan(layout: &str) -> Result<Plan, HarnessError> {
    Plan::new(&Layout::from_json(layout).unwrap(), &Symbols::parse(SYM))
}

fn layout_error(layout: &str) -> String {
    match plan(layout) {
        Err(e @ HarnessError::Layout(_)) => e.to_string(),
        other => panic!("expected a layout error, got {other:?}"),
    }
}

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_display_and_measured_are_read_after_the_fields() {
    let p = plan(LAYOUT).unwrap();
    // 2 + 1 + 2 + 1 + 1 field bytes, then tear (2), shown, backlog, then
    // two u16 counters.
    assert_eq!(p.read_count(), 7 + 4 + 4);
    let r = p.boundary(0, vec![], &[]).unwrap();
    assert_eq!(
        r.read[7..],
        [
            "[$C005]", "[$C006]", "[$FF90]", "[$FF91]", "[$C007]", "[$C008]", "[$C009]", "[$C00A]"
        ]
        .map(String::from)
    );
    assert!(p.reads_after_drain());
    let bare = LAYOUT.replace(
        r#""tear": {"address": "wTear", "type": "u16", "how": "exact"},
    "shown": {"address": "hMapSelect", "type": "u8", "how": "bit3"},
    "backlog.visible": {"address": "hDrainCount", "type": "u8", "how": "empty"}"#,
        "",
    );
    assert!(!plan(&bare).unwrap().reads_after_drain());
}

/// The 15 values of LAYOUT's reads.
fn values() -> Vec<i64> {
    vec![
        7, 0, // ticks
        0, // scene: Level
        0xFE, 0xFF, // camera.x: -2 px
        1,    // won
        4,    // r3c2
        0x05, 0x01, // tear: 261
        0x08, // hMapSelect: bit 3 set
        3,    // hDrainCount: 3 records left
        0x0A, 0x00, // vblanks: 10
        0x02, 0x00, // tear_unallowed: 2
    ]
}

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_display_is_decoded_by_its_how_and_measured_carries_the_counters() {
    let r = plan(LAYOUT).unwrap().decode(&values()).unwrap();
    assert_eq!(
        r.display,
        Some(Display {
            tear: 261,
            shown: 1,
            backlog: ldh_ir::Backlog {
                visible: 3,
                double: 0
            },
            blocked: 0,
            pending: 0,
        })
    );
    // lag is this boundary's frames past its ticks (10 - 7); run_rom makes
    // it the run's.
    assert_eq!(
        r.measured,
        Some(Measured {
            lag: 3,
            lcd_off: 0,
            tear_unallowed: 2
        })
    );
}

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_whole_pixel_camera_is_decoded_as_px_raw_and_poked_back_in_whole_pixels() {
    let p = plan(LAYOUT).unwrap();
    assert_eq!(p.decode(&values()).unwrap().camera.x, -512);
    let poke = |raw| {
        p.boundary(
            1,
            vec![],
            &[Poke {
                path: "camera.x".into(),
                raw,
            }],
        )
    };
    assert_eq!(poke(-512).unwrap().writes[0].bytes, [0xFE, 0xFF]);
    match poke(-500) {
        Err(HarnessError::Layout(why)) => assert!(why.contains("whole pixels"), "{why}"),
        other => panic!("{other:?}"),
    }
    let raw = LAYOUT.replace(r#""wCamX", "type": "i16""#, r#""wCamX", "type": "px""#);
    let mut v = values();
    v.insert(5, 0xFF);
    assert_eq!(plan(&raw).unwrap().decode(&v).unwrap().camera.x, -2);
    let flag = LAYOUT.replace(r#""wCamX", "type": "i16""#, r#""wCamX", "type": "bool""#);
    assert!(layout_error(&flag).contains("camera.x"));
}

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_the_scope_carries_the_display_paths_the_empty_tests_and_the_scoped_paths() {
    let s = plan(LAYOUT).unwrap().scope();
    for p in ["display.tear", "display.shown", "display.backlog.visible"] {
        assert!(s.fields.contains(p), "{p}");
    }
    assert_eq!(
        s.empty.iter().collect::<Vec<_>>(),
        ["display.backlog.visible"]
    );
    assert_eq!(
        s.scoped,
        [
            ("scene_fields.won".to_owned(), "Level".to_owned()),
            ("maps.level.".to_owned(), "Level".to_owned())
        ]
    );
}

/// S0's `$at` form, which the platformer's layout uses: an owner's named
/// map names its trails. Only the owner `scene` keys a map by scene (S2's
/// form, `{scene: address, "*": address}`).
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_named_trail_map_names_trails_except_under_the_owner_scene() {
    let at = LAYOUT.replacen(
        '{',
        r#"{"$at": {"Hero": {"main": "$D029", "race.2": "$D02D"}},"#,
        1,
    );
    let p = plan(&at).unwrap();
    let mut v = values();
    v.splice(7..7, [0x02, 0x00, 0x00, 0x00]); // main: MainLoop; race.2: null
    let r = p.decode(&v).unwrap();
    assert_eq!(
        r.at["Hero"].iter().collect::<Vec<_>>(),
        [(&"main".to_owned(), &"MainLoop".to_owned())]
    );
}

#[test]
fn a_display_measured_or_scoped_entry_the_harness_cannot_read_is_refused() {
    let odd = LAYOUT.replace(r#""tear": {"#, r#""lanes": {"#);
    assert!(layout_error(&odd).contains("display.lanes"));
    let counter = LAYOUT.replace(r#""vblanks": "wVBlanks""#, r#""frames": "wVBlanks""#);
    assert!(layout_error(&counter).contains("frames"));
    let typo = LAYOUT.replace(r#""maps.level.": "Level""#, r#""maps.levl.": "Level""#);
    assert!(layout_error(&typo).contains("maps.levl."));
    let nowhere = LAYOUT.replace(r#""maps.level.": "Level""#, r#""maps.level.": "Lvl""#);
    assert!(layout_error(&nowhere).contains("Lvl"));
}

/// `$measured`'s `scene_starts` is `ldh measure`'s (review rv116 F1), not a
/// trace field: the oracle accepts it and reads nothing for it.
#[test]
fn the_scene_start_counter_is_accepted_and_not_read() {
    let with = LAYOUT.replace(
        r#""$measured": {"vblanks": "wVBlanks","#,
        r#""$measured": {"scene_starts": "$C00B", "vblanks": "wVBlanks","#,
    );
    assert_ne!(with, LAYOUT);
    let p = plan(&with).unwrap();
    assert_eq!(p.read_count(), plan(LAYOUT).unwrap().read_count());
    let r = p.decode(&values()).unwrap();
    assert_eq!(r, plan(LAYOUT).unwrap().decode(&values()).unwrap());
}
