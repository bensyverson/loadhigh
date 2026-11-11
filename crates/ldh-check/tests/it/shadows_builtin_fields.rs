//! D-SHADOWS-BUILTIN for fields (leaf `QOglyj`; rulings ▸ Twenty-ninth
//! round 10, question 45): an actor's or a scene's field is read bare in
//! its owner's bodies, so one named like a global built-in hides it there,
//! as a local would. A record's field is reached only through a dot and
//! hides nothing (question 271).

use ldh_diag::Diagnostic;

fn checked(src: &str) -> Vec<Diagnostic> {
    let parse = ldh_syntax::check("t.ldh", src);
    assert!(parse.errors().is_empty(), "{src}\n{:?}", parse.errors());
    let parses = [parse];
    ldh_check::check(&parses).diagnostics
}

/// Each diagnostic as code, line, column and message.
fn all(src: &str) -> Vec<(String, u32, u32, String)> {
    checked(src)
        .iter()
        .map(|d| {
            let code = d.code.name().to_owned();
            (code, d.primary.line, d.primary.col, d.message.clone())
        })
        .collect()
}

fn shadows(src: &str) -> Vec<(u32, u32, String)> {
    all(src)
        .into_iter()
        .filter(|(c, ..)| c == "D-SHADOWS-BUILTIN")
        .map(|(_, l, k, m)| (l, k, m))
        .collect()
}

#[test]
fn an_actor_field_named_like_a_global_built_in_is_refused() {
    let src = "actor Hero 16x16 {\n  ticks: u16 = 0\n}\n";
    assert_eq!(
        shadows(src),
        [(2, 3, "field ticks shadows the built-in ticks".to_owned())]
    );
}

#[test]
fn a_scene_field_named_like_a_global_built_in_is_refused() {
    let src = "scene Play {\n  camera: u8 = 0\n  held: bool = false\n}\n";
    assert_eq!(
        shadows(src),
        [
            (2, 3, "field camera shadows the built-in camera".to_owned()),
            (3, 3, "field held shadows the built-in held".to_owned()),
        ]
    );
}

/// The leaf's repro, with the counter as a scene's field.
#[test]
fn a_scene_counter_named_ticks_is_refused_once() {
    let src = "scene Play {\n  ticks: u16 = 0\n  every 60 { ticks += 1 }\n}\n";
    assert_eq!(
        shadows(src),
        [(2, 3, "field ticks shadows the built-in ticks".to_owned())]
    );
}

#[test]
fn a_record_field_named_like_a_built_in_is_allowed() {
    let src = "record Run { ticks: u16 = 0, line: u8 = 0, pos: v2 = (0, 0) }\n";
    assert_eq!(all(src), Vec::new());
}

#[test]
fn a_scene_field_named_like_an_actor_built_in_is_allowed() {
    let src = "scene Play {\n  frame: u8 = 0\n  visible: bool = true\n}\n";
    assert_eq!(all(src), Vec::new());
}

/// An actor's field named like one of the actor's own built-ins is one
/// mistake, and gets one diagnostic: whichever code already refuses it.
#[test]
fn an_actor_field_named_like_its_own_built_in_is_refused_once() {
    for name in ["pos: v2 = (0, 0)", "frame: u8 = 0", "self: u8 = 0"] {
        let src = format!("actor Hero 16x16 {{\n  {name}\n}}\n");
        let got = all(&src);
        assert_eq!(got.len(), 1, "{src}\n{got:#?}");
        assert_eq!((got[0].1, got[0].2), (2, 3), "{src}\n{got:#?}");
    }
}

#[test]
fn ordinary_fields_stay_clean() {
    let src = "actor Hero 16x16 {\n  tick: u16 = 0\n}\nscene Play {\n  cam: u8 = 0\n}\n";
    assert_eq!(all(src), Vec::new());
}
