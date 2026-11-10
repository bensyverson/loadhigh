//! D-SHADOWS-BUILTIN after rulings ▸ Twenty-ninth round 10 (open question
//! 45): an actor's own built-ins (`self pos frame flip pal visible`) are
//! guarded only inside an actor, where a local would hide the actor's own
//! field; the global ones (`camera held pressed released it line ticks`)
//! everywhere, top-level declarations included.

use ldh_diag::Diagnostic;

fn checked(src: &str) -> Vec<Diagnostic> {
    let parse = ldh_syntax::check("t.ldh", src);
    assert!(parse.errors().is_empty(), "{src}\n{:?}", parse.errors());
    let parses = [parse];
    ldh_check::check(&parses).diagnostics
}

fn shadows(src: &str) -> Vec<String> {
    checked(src)
        .iter()
        .filter(|d| d.code.name() == "D-SHADOWS-BUILTIN")
        .map(|d| d.message.clone())
        .collect()
}

#[test]
fn a_top_level_callable_may_take_a_pos_parameter() {
    let src = "fn right(pos: v2) -> px {\n  return pos.x + 16\n}\n";
    assert_eq!(shadows(src), Vec::<String>::new());
}

#[test]
fn a_top_level_callable_may_bind_frame_and_visible() {
    let src = "proc f() {\n  let frame: u8 = 1\n  var visible = true\n  visible = false\n}\n";
    assert_eq!(shadows(src), Vec::<String>::new());
}

#[test]
fn a_local_named_pos_inside_an_actor_is_refused() {
    let src = "actor Hero 16x16 sprite hero {\n  every frame {\n    let pos = 3\n  }\n}\n";
    assert_eq!(shadows(src), ["let pos shadows the built-in pos"]);
}

#[test]
fn a_global_built_in_is_guarded_in_a_top_level_callable() {
    let src = "proc f(ticks: u8) {\n}\n";
    assert_eq!(shadows(src), ["parameter ticks shadows the built-in ticks"]);
}

#[test]
fn a_top_level_var_named_like_a_global_built_in_is_refused() {
    // QOglyj's repro: `var ticks` hid the built-in everywhere.
    let src = "var ticks: u16 = 0\n";
    assert_eq!(shadows(src), ["var ticks shadows the built-in ticks"]);
}

#[test]
fn a_top_level_let_named_like_a_global_built_in_is_refused() {
    let src = "let camera: u8 = 0\n";
    assert_eq!(shadows(src), ["let camera shadows the built-in camera"]);
}

#[test]
fn a_top_level_var_named_like_an_actor_built_in_is_allowed() {
    let src = "var frame: u8 = 0\n";
    assert_eq!(shadows(src), Vec::<String>::new());
}
