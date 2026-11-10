//! Rulings ▸ Thirty-first round and Twenty-eighth round 6, syntax side, as
//! scripts/test_ldh_grammar_thirty_first.py pins them for the Python
//! checker: a type may be `pool P`, a pool parameter; a top-level pool may
//! end in `recycle`; and `sprites cycle`, optionally `keep K, K2`, is a scene
//! setting beside `map`, `hud` and `messages`. `recycle`, `sprites`, `cycle`
//! and `keep` are contextual keywords: at an owner member's start `sprites`
//! is the keyword and wins (D-KEYWORD-AS-NAME, as `anim`), and everywhere
//! else each is an ordinary name. Where a pool type may stand is ldh-check's
//! rule, not the grammar's.

use ldh_diag::{Code, Diagnostic};
use ldh_syntax::ast::{ItemKind, MemberKind, SceneSetting, TypeShape};
use ldh_syntax::{check, parse};

const SHOT: &str = "actor Shot 8x8 {\n  vel: v2\n}\n";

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

// ---- `pool P`, a pool parameter (Twenty-eighth round 6) --------------------

#[test]
fn a_task_may_take_a_pool_parameter() {
    assert_parses(&format!(
        "{SHOT}task spiral(into: pool Shot, from: v2, n: u8) {{\n  spawn Shot(pos: from) in into\n}}\n"
    ));
}

#[test]
fn a_proc_may_kill_through_a_pool_parameter() {
    assert_parses("proc cull(into: pool Actor) {\n  for b in into {\n    kill b\n  }\n}\n");
}

#[test]
fn a_pool_type_takes_a_path() {
    assert_parses("proc cull(into: pool foes.Foe) {\n}\n");
}

#[test]
fn a_pool_type_may_stand_wherever_a_type_may() {
    assert_parses("proc p() {\n  let q: pool Shot = shots\n}\n");
}

#[test]
fn an_optional_pool_type_is_refused() {
    assert_error_at("proc cull(into: pool Actor?) {\n}\n", Code::Syntax, (1, 27));
}

#[test]
fn a_pool_type_needs_a_kind() {
    assert_error_at("proc cull(into: pool) {\n}\n", Code::Syntax, (1, 21));
}

#[test]
fn a_pool_type_reads_as_the_pool_shape_with_its_path() {
    let p = parse("t.ldh", "proc cull(into: pool foes.Foe, n: Shot) {\n}\n");
    assert!(p.errors().is_empty(), "{:?}", p.errors());
    let file = p.file();
    let c = file.items().next().unwrap().callable().unwrap();
    let shapes: Vec<_> = c.params().map(|p| p.ty().unwrap().shape()).collect();
    match &shapes[0] {
        TypeShape::Pool { path } => {
            let words: Vec<_> = path.iter().map(|n| n.text).collect();
            assert_eq!(words, ["foes", "Foe"]);
        }
        _ => panic!("a pool type"),
    }
    assert!(matches!(
        &shapes[1],
        TypeShape::Named {
            optional: false,
            ..
        }
    ));
}

// ---- `recycle` on a pool ---------------------------------------------------

#[test]
fn a_pool_may_recycle() {
    assert_parses("pool shots: Shot[64] recycle\n");
}

#[test]
fn a_pool_sized_by_a_let_may_recycle() {
    assert_parses("let N = 8\npool shots: Shot[N] recycle\n");
}

#[test]
fn a_pool_without_recycle_still_parses() {
    // Guard.
    assert_parses("pool shots: Shot[64]\npool foes: Foe[8]\n");
}

#[test]
fn a_pool_reads_whether_it_recycles() {
    let p = parse(
        "t.ldh",
        "pool shots: Shot[64] recycle\npool foes: Foe[8]\npool recycle: Shot[4]\n",
    );
    assert!(p.errors().is_empty(), "{:?}", p.errors());
    let file = p.file();
    let pools: Vec<_> = file
        .items()
        .filter(|i| i.kind == ItemKind::Pool)
        .map(|i| i.pool_recycles())
        .collect();
    assert_eq!(pools, [true, false, false]);
}

#[test]
fn recycle_misspelled_is_refused() {
    // Guard.
    assert_error_at("pool shots: Shot[64] recyle\n", Code::Syntax, (1, 22));
}

#[test]
fn recycle_before_the_size_is_refused() {
    // Guard.
    assert_eq!(
        only_error("pool shots: Shot recycle[64]\n").code,
        Code::Syntax
    );
}

#[test]
fn a_reserved_word_as_a_pool_size_is_a_reserved_name() {
    // A name may stand there (a top-level let), so the word is named, as
    // ldh_grammar_check names it; found by the drift run's --report.
    assert_error_at(
        "pool shots: Shot[pool] recycle\n",
        Code::ReservedName,
        (1, 18),
    );
}

#[test]
fn recycle_is_an_ordinary_name_elsewhere() {
    // Guard.
    assert_parses("let recycle = 3\nproc p(recycle: u8) {\n  let n = recycle + 1\n}\n");
}

// ---- `sprites cycle` -------------------------------------------------------

#[test]
fn a_scene_may_cycle_its_sprites() {
    assert_parses(&scene("sprites cycle"));
}

#[test]
fn a_scene_may_keep_one_kind_out_of_the_cycle() {
    assert_parses(&scene("sprites cycle keep Ship"));
}

#[test]
fn a_scene_may_keep_several_kinds() {
    assert_parses(&scene("sprites cycle keep Ship, Boss"));
}

#[test]
fn the_kept_list_may_wrap_after_a_comma() {
    assert_parses(&scene("sprites cycle keep Ship,\n    Boss"));
}

#[test]
fn sprites_cycle_sits_beside_the_other_settings() {
    assert_parses(
        "scene Play {\n  map stage1\n  hud bottom 2\n  sprites cycle keep Ship\n  score: u16 = 0\n  every frame { score += 1 }\n}\n",
    );
}

#[test]
fn sprites_cycle_reads_as_a_scene_setting_with_its_kept_kinds() {
    let src =
        "scene Play {\n  sprites cycle keep Ship, Boss\n}\nscene Calm {\n  sprites cycle\n}\n";
    let p = parse("t.ldh", src);
    assert!(p.errors().is_empty(), "{:?}", p.errors());
    let file = p.file();
    let scenes: Vec<_> = file.items().collect();
    let members = scenes[0].members();
    assert_eq!(
        members[0].kind,
        MemberKind::SceneSetting(SceneSetting::Sprites)
    );
    assert_eq!(SceneSetting::Sprites.word(), "sprites");
    let decl = scenes[0].sprites_setting().expect("a sprites setting");
    let kept: Vec<_> = decl.kept().iter().map(|n| n.text).collect();
    assert_eq!(kept, ["Ship", "Boss"]);
    let calm = scenes[1].sprites_setting().expect("a sprites setting");
    assert!(calm.kept().is_empty());
}

#[test]
fn sprites_cycle_in_an_actor_is_a_scene_setting_in_actor() {
    assert_error_at(
        &actor("sprites cycle keep Ship"),
        Code::SceneSettingInActor,
        (2, 3),
    );
}

#[test]
fn sprites_alone_is_refused() {
    // At a member's start the keyword wins, so a line of `sprites` alone
    // is the word written as a name, as `anim` alone is.
    assert_error_at(&scene("sprites"), Code::KeywordAsName, (2, 3));
}

#[test]
fn keep_with_no_kind_is_refused() {
    // Guard.
    assert_eq!(only_error(&scene("sprites cycle keep")).code, Code::Syntax);
}

#[test]
fn keep_without_cycle_is_refused() {
    // Guard.
    assert_error_at(&scene("sprites keep Ship"), Code::Syntax, (2, 11));
}

#[test]
fn a_trailing_comma_after_the_kept_kinds_is_refused() {
    // Guard.
    assert_eq!(
        only_error(&scene("sprites cycle keep Ship,")).code,
        Code::Syntax
    );
}

#[test]
fn sprites_as_a_field_at_a_member_start_is_keyword_as_name() {
    let d = assert_error_at(&scene("sprites: u8 = 0"), Code::KeywordAsName, (2, 3));
    assert_eq!(d.remedy.as_deref(), Some("rename the field"));
    assert_error_at(&actor("sprites: u8 = 0"), Code::KeywordAsName, (2, 3));
}

#[test]
fn sprites_assigned_at_a_member_start_is_keyword_as_name() {
    let d = assert_error_at(&scene("sprites = 3"), Code::KeywordAsName, (2, 3));
    assert_eq!(d.remedy.as_deref(), Some("rename the variable"));
}

#[test]
fn sprites_cycle_and_keep_are_names_elsewhere() {
    // Guard.
    assert_parses(
        "proc p() {\n  let sprites = 3\n  let cycle = 1\n  let keep = 2\n  x = cycle + keep\n  sprites = 4\n}\n",
    );
    assert_parses(&scene("every frame {\n    sprites = 3\n  }"));
    assert_parses("record R { sprites: u8, cycle: u8, keep: u8 }\n");
}

#[test]
fn sprites_is_still_a_screen_mask_name() {
    // Guard: `screen … masking sprites, hud` (07 ▸ ldh test).
    assert_parses(
        "scene Title {\n}\ntest t \"x\" in Title {\n  screen \"a.png\" masking sprites, hud\n}\n",
    );
}
