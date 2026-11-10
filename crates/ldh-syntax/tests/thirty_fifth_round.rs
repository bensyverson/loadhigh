//! Rulings ▸ Thirty-fifth round 1 (open question 75), syntax side, as
//! scripts/test_ldh_grammar_thirty_fifth.py pins them for the Python
//! checker: `voices NAME, …` or `voices all` is a scene setting beside
//! `map`, `hud`, `messages` and `sprites` (02 ▸ Revision 27). `voices` is
//! contextual exactly as `sprites` is: at an owner member's start the
//! keyword wins (D-KEYWORD-AS-NAME), and everywhere else it is an ordinary
//! name. Which names are voices is ldh-check's rule (D-VOICE-UNKNOWN).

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

fn scene(member: &str) -> String {
    format!("scene Play {{\n  {member}\n}}\n")
}

fn actor(member: &str) -> String {
    format!("actor Ship 16x16 {{\n  {member}\n}}\n")
}

#[test]
fn a_scene_may_own_one_voice() {
    assert_parses(&scene("voices pulse2"));
}

#[test]
fn a_scene_may_own_several_voices() {
    assert_parses(&scene("voices pulse2, noise"));
}

#[test]
fn a_scene_may_own_all_four() {
    assert_parses(&scene("voices all"));
}

#[test]
fn the_voice_list_may_wrap_after_a_comma() {
    assert_parses(&scene("voices pulse1,\n    wave"));
}

#[test]
fn voices_sits_beside_the_other_settings() {
    assert_parses(
        "scene Play {\n  map stage1\n  hud bottom 2\n  sprites cycle\n  voices all\n  score: u16 = 0\n  every frame { score += 1 }\n}\n",
    );
}

#[test]
fn voices_reads_as_a_scene_setting_with_its_names_or_all() {
    let src = "scene Play {\n  voices pulse2, noise\n}\nscene Band {\n  voices all\n}\n";
    let p = parse("t.ldh", src);
    assert!(p.errors().is_empty(), "{:?}", p.errors());
    let file = p.file();
    let scenes: Vec<_> = file.items().collect();
    let members = scenes[0].members();
    assert_eq!(
        members[0].kind,
        MemberKind::SceneSetting(SceneSetting::Voices)
    );
    assert_eq!(SceneSetting::Voices.word(), "voices");
    let play: Vec<_> = scenes[0].voices_settings().collect();
    assert_eq!(play.len(), 1);
    assert!(!play[0].all());
    let names: Vec<_> = play[0].names().iter().map(|n| n.text).collect();
    assert_eq!(names, ["pulse2", "noise"]);
    let band: Vec<_> = scenes[1].voices_settings().collect();
    assert!(band[0].all());
    assert!(band[0].names().is_empty());
}

#[test]
fn every_voices_line_of_a_scene_is_read() {
    let p = parse("t.ldh", "scene Play {\n  voices pulse1\n  voices wave\n}\n");
    assert!(p.errors().is_empty(), "{:?}", p.errors());
    let scenes: Vec<_> = p.file().items().collect();
    assert_eq!(scenes[0].voices_settings().count(), 2);
}

#[test]
fn voices_in_an_actor_is_a_scene_setting_in_actor() {
    assert_error_at(&actor("voices all"), Code::SceneSettingInActor, (2, 3));
}

#[test]
fn voices_alone_is_refused() {
    assert_error_at(&scene("voices"), Code::KeywordAsName, (2, 3));
}

#[test]
fn all_stands_alone_after_voices() {
    assert_eq!(only_error(&scene("voices all, wave")).code, Code::Syntax);
}

#[test]
fn a_trailing_comma_after_the_voices_is_refused() {
    // Guard.
    assert_eq!(only_error(&scene("voices pulse1,")).code, Code::Syntax);
}

#[test]
fn a_voice_given_as_a_number_is_refused() {
    // Guard.
    assert_eq!(only_error(&scene("voices 2")).code, Code::Syntax);
}

#[test]
fn voices_as_a_field_at_a_member_start_is_keyword_as_name() {
    let d = assert_error_at(&scene("voices: u8 = 0"), Code::KeywordAsName, (2, 3));
    assert_eq!(d.remedy.as_deref(), Some("rename the field"));
    assert_error_at(&actor("voices: u8 = 0"), Code::KeywordAsName, (2, 3));
}

#[test]
fn voices_assigned_at_a_member_start_is_keyword_as_name() {
    let d = assert_error_at(&scene("voices = 3"), Code::KeywordAsName, (2, 3));
    assert_eq!(d.remedy.as_deref(), Some("rename the variable"));
}

#[test]
fn voices_and_all_are_names_elsewhere() {
    // Guard.
    assert_parses("proc p() {\n  let voices = 3\n  let all = 1\n  voices = all + 4\n}\n");
    assert_parses(&scene("every frame {\n    voices = 3\n  }"));
    assert_parses("record R { voices: u8, all: u8 }\nvar voices: u8 = 4\n");
}
