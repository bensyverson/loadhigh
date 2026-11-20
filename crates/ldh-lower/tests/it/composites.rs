//! Leaf nKrsTG: a record or vector field is its leaves, each a LIR field
//! named by its path, placed in declaration order after the last (the
//! frozen platformer layout's Hero: `vel` at +14, `body` at +18, `dead` at
//! +23, `killed` at +24; fixtures/traces/plat-run/layout.json), and starts
//! from its folded default.

use ldh_tables::Scalar;

use crate::support::lower_text;

const HERO: &str = r"game HeroLike { target: dmg, edition: 1 }
record State {
  grounded: bool = false, was_grounded: bool = false,
  coyote_left: u8 = 6, buffer_left: u8 = 0, hurt: bool = false,
}
var gv: vel2 = (0.5, -1)
actor Hero 16x16 {
  vel: vel2 = (0, -3)
  body: State = State()
  dead: bool = false
  killed: bool = false
  every frame { body.hurt = dead; gv = vel }
}
scene Level {
  spawn Hero()
  loop { yield }
}
start Level
";

#[test]
fn a_record_or_vector_field_is_its_leaves_in_declaration_order() {
    let lir = lower_text("herolike", HERO).expect("lowers");
    let hero = lir.kinds.iter().find(|k| k.name == "Hero").expect("Hero");
    let own: Vec<(&str, u16, Scalar, i64)> = hero
        .fields
        .iter()
        .filter(|f| f.offset >= 14)
        .map(|f| (f.name.as_str(), f.offset, f.ty, f.start))
        .collect();
    assert_eq!(
        own,
        [
            ("vel.x", 14, Scalar::Fx, 0),
            ("vel.y", 16, Scalar::Fx, -3 * 256),
            ("body.grounded", 18, Scalar::Bool, 0),
            ("body.was_grounded", 19, Scalar::Bool, 0),
            ("body.coyote_left", 20, Scalar::U8, 6),
            ("body.buffer_left", 21, Scalar::U8, 0),
            ("body.hurt", 22, Scalar::Bool, 0),
            ("dead", 23, Scalar::Bool, 0),
            ("killed", 24, Scalar::Bool, 0),
        ]
    );
    let gv: Vec<(&str, Scalar, i64)> = lir
        .vars
        .iter()
        .map(|v| (v.name.as_str(), v.ty, v.start))
        .collect();
    assert_eq!(gv, [("gv.x", Scalar::Fx, 128), ("gv.y", Scalar::Fx, -256)]);
    assert_eq!(lir.vars[1].offset, lir.vars[0].offset + 2);
}

/// The root fields keep the base's bytes whatever their declared types:
/// `pos` two `px` at +2 and +5, `anim` a byte at +12.
#[test]
fn the_root_fields_keep_the_bases_bytes() {
    let lir = lower_text("herolike", HERO).expect("lowers");
    let hero = lir.kinds.iter().find(|k| k.name == "Hero").expect("Hero");
    let root: Vec<(&str, u16)> = hero
        .fields
        .iter()
        .filter(|f| f.offset < 14)
        .map(|f| (f.name.as_str(), f.offset))
        .collect();
    assert_eq!(
        root,
        [
            ("pos.x", 2),
            ("pos.y", 5),
            ("frame", 8),
            ("flip", 9),
            ("pal", 10),
            ("visible", 11),
            ("anim", 12),
        ]
    );
}

/// A scene setting no lowering builds is refused by name, never dropped:
/// before leaf nKrsTG a `hud` or `map` scene lowered as if it had none.
/// `map` and `hud top N` are built now (patterns.md Errata 20, 21),
/// `voices` (Errata 108), and every `hud` and `messages` form (Errata
/// 229, leaf VP90fG), `sprites cycle` (question 875; sprite_cycle.rs)
/// and `raster` (Errata 299, leaf wjjtq3), so a scene with both a
/// `raster` and a `hud`, whose STAT schedules ldh-gb does not merge,
/// stands for the unbuilt ones.
#[test]
fn an_unbuilt_scene_setting_is_refused_by_name() {
    let (setting, named) = (
        "raster water\n  hud top 2",
        "a scene with both a `raster` and a `hud`",
    );
    let src = format!(
        "game Settings {{ target: dmg, edition: 1 }}\nraster water scroll.x {{\n  lines 16..144: 0\n}}\nscene Main {{\n  {setting}\n  loop {{ yield }}\n}}\nstart Main\n"
    );
    match lower_text("settings", &src) {
        Err(ldh_lower::LowerError::Unsupported { what, .. }) => {
            assert!(what.starts_with(named), "{setting}: {what}");
        }
        other => panic!("{setting}: {other:?}"),
    }
}
