//! Rulings ▸ Fortieth round, names declared twice: a voice named twice is
//! D-MEMBER-TWICE and a second `voices` or `sprites cycle` line in a scene
//! D-SETTING-TWICE, at the later one (item 10, question 110); `_` may repeat
//! as a parameter (item 11); a protocol's field and two locals of one name
//! in one scope are D-MEMBER-TWICE (item 12). A local in a nested scope may
//! still hide an outer one: 03 does not say otherwise (question 125).

use ldh_diag::Diagnostic;

fn checked(src: &str) -> Vec<Diagnostic> {
    let parse = ldh_syntax::check("t.ldh", src);
    assert!(parse.errors().is_empty(), "{src}\n{:?}", parse.errors());
    let parses = [parse];
    ldh_check::check(&parses).diagnostics
}

/// Each diagnostic as `CODE message :line`.
fn all(src: &str) -> Vec<String> {
    checked(src)
        .iter()
        .map(|d| format!("{} {} :{}", d.code.name(), d.message, d.primary.line))
        .collect()
}

#[track_caller]
fn exactly(src: &str, want: &[&str]) {
    assert_eq!(all(src), want, "{src}");
}

// ---- item 10: voices and sprites cycle -------------------------------------

#[test]
fn a_voice_named_twice_is_member_twice() {
    exactly(
        "scene Stage {\n  voices pulse1, pulse1\n  wait 1\n}\nstart Stage\n",
        &["D-MEMBER-TWICE pulse1 is named twice in voices of scene Stage :2"],
    );
}

#[test]
fn a_second_voices_line_is_setting_twice() {
    exactly(
        "scene Stage {\n  voices pulse1\n  voices wave\n  wait 1\n}\nstart Stage\n",
        &["D-SETTING-TWICE scene Stage has a second voices line; the first is at :2 :3"],
    );
}

#[test]
fn a_second_sprites_cycle_line_is_setting_twice() {
    exactly(
        "scene Stage {\n  sprites cycle\n  sprites cycle\n  wait 1\n}\nstart Stage\n",
        &["D-SETTING-TWICE scene Stage has a second sprites cycle line; the first is at :2 :3"],
    );
}

#[test]
fn one_voices_line_and_one_sprites_line_are_clean() {
    exactly(
        "scene Stage {\n  voices pulse1, wave\n  sprites cycle\n  wait 1\n}\nstart Stage\n",
        &[],
    );
}

// ---- item 11: `_` as a parameter -------------------------------------------

#[test]
fn a_discard_parameter_may_repeat() {
    exactly("proc s(_: u8, _: u8) {\n}\n", &[]);
}

#[test]
fn a_named_parameter_twice_is_still_refused() {
    exactly(
        "proc s(n: u8, _: u8, n: u8) {\n}\n",
        &["D-MEMBER-TWICE n is named twice in the parameters of proc s :1"],
    );
}

// ---- item 12: a protocol's fields, and locals ------------------------------

#[test]
fn a_protocols_field_named_twice_is_member_twice() {
    exactly(
        "protocol Hp { hp: u8, hp: u8 }\n",
        &["D-MEMBER-TWICE hp is named twice in protocol Hp :1"],
    );
}

#[test]
fn two_lets_of_one_name_in_one_block_are_member_twice() {
    exactly(
        "proc p() {\n  let x: u8 = 1\n  let x: u8 = 2\n}\n",
        &["D-MEMBER-TWICE x is named twice in one scope of proc p :3"],
    );
}

#[test]
fn a_var_after_a_let_of_one_name_in_a_scene_script_is_member_twice() {
    exactly(
        "scene S {\n  let n: u8 = 1\n  var n: u8 = 2\n  wait 1\n}\nstart S\n",
        &["D-MEMBER-TWICE n is named twice in one scope of scene S :3"],
    );
}

#[test]
fn a_pattern_binding_one_name_twice_is_member_twice() {
    // Annotated: a tuple literal destructured with no type is
    // D-ANNOTATION-NEEDED since rulings ▸ Forty-sixth round 11.
    exactly(
        "proc p() {\n  let (a, a): v2 = (1, 2)\n}\n",
        &["D-MEMBER-TWICE a is named twice in one scope of proc p :2"],
    );
}

/// This program checked clean under the Fortieth round 12, which refused
/// only two locals in one scope; since the Forty-first round 2 (question
/// 125) a local may not hide an outer local or a parameter
/// (tests/shadows_local.rs).
#[test]
fn a_local_in_a_nested_block_hides_an_outer_one_since_the_forty_first_round() {
    exactly(
        "proc p(n: u8) {\n  let x: u8 = 1\n  if n > 0 {\n    let x: u8 = 2\n  }\n  for n in 0..3 {\n  }\n}\n",
        &[
            "D-SHADOWS-LOCAL local x hides the outer local x :4",
            "D-SHADOWS-LOCAL local n hides the parameter n :6",
        ],
    );
}

#[test]
fn discards_and_separate_arms_are_clean() {
    // Annotated, as above (Forty-sixth round 11).
    exactly(
        "union U { A(n: u8), B(n: u8) }\nproc p(u: U) {\n  let (_, _): v2 = (1, 2)\n  match u {\n    .A(n) => {}\n    .B(n) => {}\n  }\n}\n",
        &[],
    );
}
