//! Review rv94's probes (leaf Tl7b7A) of 1a5dee9b (the platformer's
//! `$display`, `$measured`, `$scoped` and camera in ldh-oracle) and
//! 0093b91a (S7's ruled animation counter). Each says what it shows. Its
//! two probes that built S7's hand-lowered platformer ROM and mutated its
//! counter went with the spike's ROMs (2026-11-20): they exercised only that
//! ROM, which the compiled platformer (plat_built.rs) has replaced.

use ldh_ir::{Layout, TraceRecord};
use ldh_oracle::gbcli::{Plan, Symbols};
use ldh_oracle::{Scope, compare, scoped_by};

// ---- gbcli-free -----------------------------------------------------------

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv94_scoped_by_does_not_match_a_longer_name() {
    assert!(scoped_by("maps.level.r3c2", "maps.level."));
    assert!(!scoped_by("maps.levelx.r3c2", "maps.level."));
    assert!(!scoped_by("scene_fields.wonder", "scene_fields.won"));
    assert!(!scoped_by("maps.level", "maps.level."));
}

const SYM: &str =
    "00:0200 MainLoop\n00:C000 wTicks\n00:C002 wScene\n00:C003 wCamX\n00:C005 wTear\n";

fn plan(layout: &str) -> Result<Plan, ldh_oracle::gbcli::HarnessError> {
    Plan::new(&Layout::from_json(layout).unwrap(), &Symbols::parse(SYM))
}

/// A `$scoped` entry may not name `scene` or `ticks`, the fields that
/// guard every record: scoping `scene` hid a scene divergence, and every
/// scoped path with it (rv94 F2).
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv94_scoping_the_scene_or_ticks_field_is_refused() {
    for entry in ["scene", "ticks"] {
        let layout = format!(
            r#"{{
      "$ready": "pc == MainLoop",
      "ticks": {{"address": "wTicks", "type": "u16"}},
      "scene": {{"address": "wScene", "type": "enum:Level,GameOver"}},
      "$scoped": {{"{entry}": "Level"}}
    }}"#
        );
        let Err(err) = plan(&layout) else {
            panic!("`$scoped` on `{entry}` was accepted")
        };
        assert!(err.to_string().contains(entry), "{err}");
    }
}

/// A whole-pixel camera at the ends of i16, and an unsigned one, decode
/// to px raw with the right sign and scale.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv94_camera_extremes_decode_with_sign_and_scale() {
    let layout = |ty: &str| {
        format!(
            r#"{{"$ready": "pc == MainLoop",
              "ticks": {{"address": "wTicks", "type": "u16"}},
              "camera.x": {{"address": "wCamX", "type": "{ty}"}}}}"#
        )
    };
    let p = plan(&layout("i16")).unwrap();
    let x = |v: &[i64]| p.decode(&[[0, 0].as_slice(), v].concat()).unwrap().camera.x;
    assert_eq!(x(&[0x00, 0x80]), -32768 * 256);
    assert_eq!(x(&[0xFF, 0x7F]), 32767 * 256);
    assert_eq!(x(&[0xFF, 0xFF]), -256);
    let u = plan(&layout("u8")).unwrap();
    assert_eq!(u.decode(&[0, 0, 200]).unwrap().camera.x, 200 * 256);
    let f = plan(&layout("fx")).unwrap();
    assert_eq!(f.decode(&[0, 0, 0x80, 0xFF]).unwrap().camera.x, -128);
}

/// An `empty` field hides a count difference by design: 1 against 9
/// agrees.
#[test]
fn rv94_an_empty_field_agrees_on_any_two_nonzero_counts() {
    let base = r#"{"actors": [], "at": {}, "budget": null, "camera": {"x": 0, "y": 0}, "display": {"backlog": {"double": 0, "visible": 1}, "pending": 0, "shown": 0, "tear": 0}, "measured": null, "pools": {}, "rng": {}, "scene": "Level", "scene_fields": {}, "tick": 1, "vars": {}}"#;
    let ours = vec![TraceRecord::from_json_line(base).unwrap()];
    let mut theirs = ours.clone();
    theirs[0].display.as_mut().unwrap().backlog.visible = 9;
    let mut s = Scope::default();
    s.fields.insert("display.backlog.visible".into());
    s.empty.insert("display.backlog.visible".into());
    assert!(compare(&ours, &theirs, &s, "rom").agrees());
}
