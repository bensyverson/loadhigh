//! Checker gaps, unit 4 (project/2026-11-10-checker-gap-audit.md; leaf
//! `hMtGeg`): a sprite's frames and animations typed by their sprite (03 ▸
//! Asset handles), D-UNKNOWN-FRAME for a frame or an animation a known
//! sprite lacks (rulings ▸ Forty-third round 1, question 147), an unknown
//! sound, song, kind, scene or tile kind with the nearest name of its kind
//! (Forty-third round 2, question 148), and a raster band's target and
//! values (D-RASTER-TARGET; 04 §7 ▸ Raster bands).

use ldh_diag::Diagnostic;

fn checked(src: &str) -> Vec<Diagnostic> {
    let parse = ldh_syntax::check("t.ldh", src);
    assert!(parse.errors().is_empty(), "{src}\n{:?}", parse.errors());
    let parses = [parse];
    ldh_check::check(&parses).diagnostics
}

fn all(src: &str) -> Vec<String> {
    checked(src)
        .iter()
        .map(|d| {
            format!(
                "{}: {} | {}",
                d.code.name(),
                d.message,
                d.remedy.as_deref().unwrap_or("")
            )
        })
        .collect()
}

/// Two sprites (one with an animation), a tileset, a sound, a song, an
/// actor of the second sprite, a scene and a byte.
const DECLS: &str = "game Drawing { target: dmg, edition: 1 }
sprite hero 8x8 (stand, walk1, jump) {
  walk: [stand, walk1] every 8
}
sprite foe 8x8 (idle, hop)
tiles ts (water, water2, wall)
sfx blip from \"a.sfx\"
song tune from \"a.uge\"
actor Foe 8x8 sprite foe { }
scene Play { }
var g: u8 = 0
";

fn with(body: &str) -> String {
    format!("{DECLS}{body}")
}

/// `body` as the `every frame` handler of actor Hero, drawn with `hero`.
fn in_hero(body: &str) -> String {
    with(&format!(
        "actor Hero 8x8 sprite hero {{\n  every frame {{\n{body}\n  }}\n}}\n"
    ))
}

fn one(src: &str, starts: &str) {
    let got = all(src);
    assert_eq!(got.len(), 1, "{src}\n{got:#?}");
    assert!(got[0].starts_with(starts), "{got:#?}");
}

#[test]
fn the_declarations_check_clean() {
    let src = with(
        "animtiles waves (water, water2) every 16
raster road scroll.x {
  lines 0..16: 0
  lines 16..144: g
}
raster curtain show {
  lines 0..8: true
}
actor Hero 8x8 sprite hero {
  on hit Foe as c { }
  every frame {
    frame = stand
    frame = hero.jump
    frame = if frame == stand { walk1 } else { stand }
    frame = hero.frames[1]
    if anim == walk { anim none }
    anim walk
    play blip
    music tune
  }
}
proc animate(h: Hero) {
  h.frame = hero.jump
}
test T \"x\" in Play {
  tick 1
}
",
    );
    assert_eq!(all(&src), Vec::<String>::new());
}

// ---- D-UNKNOWN-FRAME (question 147) ------------------------------------

#[test]
fn a_bare_unknown_frame_where_a_frame_is_expected_is_d_unknown_frame() {
    one(
        &in_hero("    frame = jmup"),
        "D-UNKNOWN-FRAME: sprite hero has no frame jmup; nearest: jump | fix the spelling, or add the frame to sprite hero",
    );
}

#[test]
fn its_one_nearest_name_is_a_suggestion() {
    // Rulings ▸ Hundred-twenty-first round 1: a near miss can be another
    // real name whose target went away, so the edit was a default fix and
    // is now a suggestion, applied only by `ldh fix --all`.
    let d = checked(&in_hero("    frame = jmup"));
    assert_eq!(d.len(), 1, "{d:#?}");
    assert!(d[0].fixes.is_empty(), "{d:#?}");
    assert_eq!(d[0].suggestions.len(), 1, "{d:#?}");
    assert_eq!(d[0].suggestions[0].replacement, "jump");
}

#[test]
fn a_qualified_unknown_frame_is_d_unknown_frame() {
    one(
        &in_hero("    frame = hero.jmup"),
        "D-UNKNOWN-FRAME: sprite hero has no frame or animation jmup; nearest: jump",
    );
}

#[test]
fn a_qualified_unknown_frame_outside_an_actor_is_d_unknown_frame() {
    one(
        &with("proc p(h: Hero) {\n  h.frame = hero.jmup\n}\nactor Hero 8x8 sprite hero { }\n"),
        "D-UNKNOWN-FRAME: sprite hero has no frame or animation jmup; nearest: jump",
    );
}

#[test]
fn an_unknown_animation_is_d_unknown_frame() {
    one(
        &in_hero("    anim wlak"),
        "D-UNKNOWN-FRAME: sprite hero has no animation wlak; nearest: walk",
    );
}

#[test]
fn an_unknown_frame_in_an_animation_is_d_unknown_frame() {
    let src = "game Drawing { target: dmg, edition: 1 }\nsprite hero 8x8 (stand, walk1, jump) {\n  walk: [walk1, jmup] every 8\n}\n";
    one(
        src,
        "D-UNKNOWN-FRAME: sprite hero has no frame jmup; nearest: jump",
    );
}

#[test]
fn with_no_near_name_d_unknown_frame_names_none() {
    one(
        &in_hero("    frame = nosuchthing"),
        "D-UNKNOWN-FRAME: sprite hero has no frame nosuchthing | fix the spelling",
    );
}

#[test]
fn an_unknown_name_where_no_frame_is_expected_stays_d_unknown_name() {
    one(
        &in_hero("    let x = jmup"),
        "D-UNKNOWN-NAME: jmup is not declared",
    );
}

// ---- A frame's type ----------------------------------------------------

#[test]
fn a_frame_is_typed_by_its_sprite() {
    one(
        &in_hero("    let n: u8 = stand"),
        "D-TYPE-MISMATCH: expected u8 in local n, found frame of hero (stand)",
    );
}

#[test]
fn an_animation_is_typed_by_its_sprite() {
    one(
        &in_hero("    let n: u8 = walk"),
        "D-TYPE-MISMATCH: expected u8 in local n, found animation of hero (walk)",
    );
}

#[test]
fn a_qualified_frame_is_typed_by_its_sprite() {
    one(
        &in_hero("    let n: u8 = hero.jump"),
        "D-TYPE-MISMATCH: expected u8 in local n, found frame of hero (hero.jump)",
    );
}

#[test]
fn a_frame_list_is_an_array_of_frames() {
    one(
        &in_hero("    let n: u8 = hero.frames[g]"),
        "D-TYPE-MISMATCH: expected u8 in local n, found frame of hero (hero.frames[g])",
    );
}

#[test]
fn another_sprites_frame_is_a_mismatch_naming_both() {
    one(
        &in_hero("    frame = foe.idle"),
        "D-TYPE-MISMATCH: expected frame of hero in field frame, found frame of foe (foe.idle)",
    );
}

#[test]
fn another_sprites_frame_through_a_kind_reference_is_a_mismatch() {
    one(
        &with("proc p(h: Hero) {\n  h.frame = foe.idle\n}\nactor Hero 8x8 sprite hero { }\n"),
        "D-TYPE-MISMATCH: expected frame of hero in field h.frame, found frame of foe (foe.idle)",
    );
}

#[test]
fn the_frame_field_is_typed_by_the_actors_sprite() {
    one(
        &in_hero("    let n: u8 = frame"),
        "D-TYPE-MISMATCH: expected u8 in local n, found frame of hero (frame)",
    );
}

// ---- Asset and kind names (question 148) -------------------------------

#[test]
fn an_unknown_sound_is_d_unknown_name_with_the_nearest_sound() {
    one(
        &in_hero("    play bilp"),
        "D-UNKNOWN-NAME: bilp is not declared; nearest: blip",
    );
}

#[test]
fn an_unknown_song_is_d_unknown_name_with_the_nearest_song() {
    one(
        &in_hero("    music tuen"),
        "D-UNKNOWN-NAME: tuen is not declared; nearest: tune",
    );
}

#[test]
fn an_unknown_kind_hit_is_d_unknown_name_with_the_nearest_kind() {
    one(
        &with("actor Hero 8x8 sprite hero {\n  on hit Fo as c { }\n}\n"),
        "D-UNKNOWN-NAME: Fo is not declared; nearest: Foe",
    );
}

#[test]
fn an_unknown_kind_hit_without_a_binder_is_d_unknown_name() {
    one(
        &with("actor Hero 8x8 sprite hero {\n  on hit Fo { }\n}\n"),
        "D-UNKNOWN-NAME: Fo is not declared; nearest: Foe",
    );
}

#[test]
fn an_unknown_scene_of_a_test_is_d_unknown_name_with_the_nearest_scene() {
    one(
        &with("test T \"x\" in Plya {\n  tick 1\n}\n"),
        "D-UNKNOWN-NAME: Plya is not declared; nearest: Play",
    );
}

#[test]
fn an_unknown_animated_tile_is_d_unknown_name_with_the_nearest_kind() {
    one(
        &with("animtiles waves (water, watr2) every 16\n"),
        "D-UNKNOWN-NAME: watr2 is not declared; nearest: water2",
    );
}

// ---- Raster ------------------------------------------------------------

#[test]
fn a_band_on_another_target_is_d_raster_target() {
    one(
        &with("raster road scroll.z {\n  lines 0..16: 0\n}\n"),
        "D-RASTER-TARGET: raster road scroll.z: a band moves scroll.x, scroll.y or show",
    );
}

#[test]
fn a_scroll_bands_value_is_a_byte() {
    one(
        &with("raster road scroll.x {\n  lines 0..64: true\n}\n"),
        "D-TYPE-MISMATCH: expected u8 in band road, found bool (true)",
    );
}

#[test]
fn a_scroll_bands_literal_must_fit_a_byte() {
    one(
        &with("raster road scroll.y {\n  lines 0..64: 300\n}\n"),
        "D-LITERAL-RANGE",
    );
}

#[test]
fn a_show_bands_value_is_a_bool() {
    one(
        &with("raster curtain show {\n  lines 0..8: g\n}\n"),
        "D-TYPE-MISMATCH: expected bool in band curtain, found u8 (g)",
    );
}

#[test]
fn a_bands_names_are_resolved() {
    one(
        &with("raster road scroll.x {\n  lines 0..8: nosuch\n}\n"),
        "D-UNKNOWN-NAME: nosuch is not declared",
    );
}
