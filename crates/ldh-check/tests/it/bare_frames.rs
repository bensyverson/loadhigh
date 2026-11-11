//! A bare frame or animation name inside an actor resolves to that actor's
//! sprite's (03 ▸ Asset handles: "inside an actor whose sprite is `hero`,
//! bare `run1` resolves to it"; 09 ▸ `self.anim == run`; leaf `TffoXe`).
//! A local, a field or a top-level declaration of the same name is found
//! first, so no name that resolved before changes meaning (question 134,
//! ruled in rulings ▸ Forty-second round 4, which adds L-SHADOWS-FRAME).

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
        .map(|d| format!("{}: {}", d.code.name(), d.message))
        .collect()
}

const HEAD: &str = "game Drawing { target: dmg, edition: 1 }\nsprite hero 8x8 (stand, walk1) {\n  walk: [stand, walk1] every 8\n}\n";

#[test]
fn a_bare_frame_inside_the_actor_is_its_sprites_frame() {
    let src =
        format!("{HEAD}actor Hero 8x8 sprite hero {{\n  every frame {{ frame = stand }}\n}}\n");
    assert_eq!(all(&src), Vec::<String>::new());
}

#[test]
fn a_bare_frame_in_a_comparison_and_a_bare_animation_resolve() {
    let src = format!(
        "{HEAD}actor Hero 8x8 sprite hero {{\n  every frame {{\n    frame = if frame == stand {{ walk1 }} else {{ stand }}\n    if anim == walk {{ anim none }}\n  }}\n}}\n"
    );
    assert_eq!(all(&src), Vec::<String>::new());
}

/// Another sprite's frame where the actor's frame is expected names none
/// of the actor's sprite's looks: D-UNKNOWN-FRAME since rulings ▸
/// Forty-third round 1 (question 147); this test counted two D-UNKNOWN-NAME
/// before. Outside the actor, where nothing expects a frame, the name stays
/// D-UNKNOWN-NAME.
#[test]
fn a_frame_name_outside_the_actor_or_of_another_sprite_is_unknown() {
    let src = format!(
        "{HEAD}sprite dot 8x8 (lit, dim)\nactor Hero 8x8 sprite hero {{\n  every frame {{ frame = lit }}\n}}\nproc p() {{\n  let x = stand\n}}\n"
    );
    let codes: Vec<String> = all(&src)
        .into_iter()
        .map(|d| d.split(':').next().unwrap_or("").to_owned())
        .collect();
    assert_eq!(
        codes,
        vec!["D-UNKNOWN-FRAME", "D-UNKNOWN-NAME"],
        "{:#?}",
        all(&src)
    );
}

/// The actor's field `stand` is found first: `stand = true` writes the
/// field. Since rulings ▸ Forty-second round 4 (question 134) the pair is
/// named by the lint L-SHADOWS-FRAME (tests/shadows_frame.rs); this test
/// asserted no diagnostic at all before the lint existed.
#[test]
fn a_field_named_like_a_frame_wins() {
    let src = format!(
        "{HEAD}actor Hero 8x8 sprite hero {{\n  stand: bool = false\n  every frame {{\n    stand = true\n    let s: bool = stand\n  }}\n}}\n"
    );
    let codes: Vec<String> = all(&src)
        .into_iter()
        .map(|d| d.split(':').next().unwrap_or("").to_owned())
        .collect();
    assert_eq!(codes, vec!["L-SHADOWS-FRAME"]);
}
