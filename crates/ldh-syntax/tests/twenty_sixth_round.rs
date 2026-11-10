//! Rulings ▸ Twenty-sixth round 2 (the S4 corpus's `use_raster`, gap G51),
//! syntax side, as scripts/test_ldh_grammar_twenty_sixth.py pins them for
//! the Python checker: `raster NAME` in a scene's body is a scene setting
//! beside `map`, `hud`, `messages`, `sprites` and `voices`, selecting a band
//! declared at the top level (02 ▸ Revision 28). A scene may name several
//! (rulings ▸ Thirty-third round 4, question 70). `raster` is reserved, so
//! the setting takes no name from any correct program; a member that starts
//! with `raster` and does not go on as a setting stays D-RESERVED-NAME.
//! Which names are bands, and two bands on one target's line, are
//! ldh-check's rules (D-UNKNOWN-NAME, D-RASTER-TARGET-TWICE).

use ldh_diag::{Code, Diagnostic};
use ldh_syntax::ast::{MemberKind, SceneSetting};
use ldh_syntax::{check, parse};

fn errors(src: &str) -> Vec<Diagnostic> {
    check("t.ldh", src).errors().to_vec()
}

#[track_caller]
fn assert_parses(src: &str) {
    let errs = errors(src);
    let described: Vec<String> = errs
        .iter()
        .map(|d| format!("{}:{}: {}", d.primary.line, d.primary.col, d.message))
        .collect();
    assert!(errs.is_empty(), "{src:?}: {described:?}");
}

/// The one error `src` has; it must have exactly one.
#[track_caller]
fn only_error(src: &str) -> Diagnostic {
    let errs = errors(src);
    assert_eq!(errs.len(), 1, "{src:?}: {errs:#?}");
    errs.into_iter().next().unwrap()
}

#[track_caller]
fn assert_error_at(src: &str, code: Code, at: (u32, u32)) -> Diagnostic {
    let d = only_error(src);
    assert_eq!(d.code, code, "{src:?}: {d:#?}");
    assert_eq!((d.primary.line, d.primary.col), at, "{src:?}: {d:#?}");
    d
}

const BAND: &str = "raster road scroll.x {\n  lines 0..144: 0\n}\n";

fn scene(member: &str) -> String {
    format!("{BAND}scene Play {{\n  {member}\n}}\n")
}

fn actor(member: &str) -> String {
    format!("{BAND}actor Ship 16x16 {{\n  {member}\n}}\n")
}

#[test]
fn a_scene_may_name_a_band() {
    assert_parses(&scene("raster road"));
}

#[test]
fn a_scene_may_name_several_bands() {
    assert_parses(&scene("raster road\n  raster hills"));
}

#[test]
fn raster_sits_beside_the_other_settings() {
    assert_parses(&format!(
        "{BAND}scene Play {{\n  map stage1\n  hud top 2\n  raster road\n  sprites cycle\n  voices all\n  t: u8 = 0\n  every frame {{ t += 1 }}\n}}\n"
    ));
}

#[test]
fn raster_reads_as_a_scene_setting_naming_its_band() {
    let p = parse("t.ldh", &scene("raster road\n  raster hills"));
    assert!(p.errors().is_empty(), "{:?}", p.errors());
    let file = p.file();
    let items: Vec<_> = file.items().collect();
    let play = &items[1];
    assert_eq!(
        play.members()[0].kind,
        MemberKind::SceneSetting(SceneSetting::Raster)
    );
    assert_eq!(SceneSetting::Raster.word(), "raster");
    let bands: Vec<&str> = play
        .raster_settings()
        .filter_map(|r| r.band())
        .map(|n| n.text)
        .collect();
    assert_eq!(bands, ["road", "hills"]);
}

#[test]
fn raster_in_an_actor_is_a_scene_setting_in_actor() {
    assert_error_at(&actor("raster road"), Code::SceneSettingInActor, (5, 3));
}

#[test]
fn raster_alone_is_still_a_reserved_name() {
    // Guard: it was D-RESERVED-NAME before the setting existed.
    assert_error_at(&scene("raster"), Code::ReservedName, (5, 3));
}

#[test]
fn raster_assigned_at_a_member_start_is_still_a_reserved_name() {
    // Guard.
    assert_error_at(&scene("raster = 3"), Code::ReservedName, (5, 3));
}

#[test]
fn a_band_declared_inside_a_scene_is_refused() {
    // Guard: a band is a top-level item; the setting takes a name only.
    assert_eq!(
        only_error(&scene("raster sea scroll.x { lines 0..8: 0 }")).code,
        Code::Syntax
    );
}

#[test]
fn the_setting_takes_one_name() {
    // Guard.
    assert_eq!(only_error(&scene("raster road, hills")).code, Code::Syntax);
}

#[test]
fn a_qualified_band_name_is_refused() {
    // Guard: bands are the program's own top-level items.
    assert_eq!(only_error(&scene("raster bands.road")).code, Code::Syntax);
}

#[test]
fn a_broken_top_level_band_is_still_a_syntax_error() {
    // Guard: the reserved-name reading is an owner body's only.
    assert_eq!(errors("raster = 3\n")[0].code, Code::Syntax);
    let d = &errors("raster = 3\n")[0];
    assert_eq!((d.primary.line, d.primary.col), (1, 8));
    let d = &errors("raster\n")[0];
    assert_eq!(
        (d.code, d.primary.line, d.primary.col),
        (Code::Syntax, 1, 7)
    );
}

#[test]
fn the_top_level_band_still_parses() {
    // Guard.
    assert_parses(BAND);
    assert_parses("raster curtain show {\n  lines 8..144: true\n}\n");
}
