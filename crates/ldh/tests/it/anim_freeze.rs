//! The reach of "an actor frozen by `suspend` stops animating" (04 §5, §7 ▸
//! Animation) across the shapes of an actor: with a `main` script or only
//! handlers, single or pooled, frozen by a cut, by `suspend others` from
//! the scene, by a named `suspend`, or by its own handler. Each case runs
//! `ldh test --on both` and must report 0 diverged
//! (haiku_divergences.rs ▸ `on_both`); the animation steps at ticks 9, 17
//! and 25, and `over` is set at tick 22. Two shapes stay warm, beside the finding's
//! own case (haiku_divergences.rs); the rest are pre-release.

use crate::haiku_divergences::{AGREE, on_both};

/// How the scene freezes the actor once `over` is set.
enum Freezer {
    Cut,
    SuspendOthers,
    SuspendNamed(&'static str),
}

impl Freezer {
    fn stmt(&self) -> String {
        match self {
            Freezer::Cut => "cut fade 16 { goto S2 }".into(),
            Freezer::SuspendOthers => "suspend others { wait 12 }".into(),
            Freezer::SuspendNamed(k) => format!("suspend {k} {{ wait 12 }}"),
        }
    }
}

/// A game whose actor `H` (body `h_body`) animates from tick 9 on, the
/// scene (spawning `spawn`) freezing it with `freezer` after `over`.
fn game(h_body: &str, spawn: &str, pools: &str, freezer: &Freezer) -> String {
    format!(
        "game G {{ target: dmg, edition: 1 }}\n\
         sprite w 8x8 from \"w.pixels\" (a, b) {{\n  step: [a, b] every 8\n}}\n\
         var over: bool = false\n\
         actor H 8x8 sprite w {{\n  every frame {{\n    if !over {{ anim step }}\n  }}\n{h_body}}}\n\
         actor K 8x8 sprite w {{\n  every frame {{\n    anim step\n  }}\n  wait 1000\n}}\n\
         {pools}\
         scene S {{\n  {spawn}\n  wait until over\n  {}\n  wait 100\n}}\n\
         scene S2 {{\n  loop {{ yield }}\n}}\n\
         start S\n\
         test T1 \"the freeze stops the animation\" in S {{\n  tick 22\n  set over = true\n  tick 12\n  expect over\n}}\n",
        freezer.stmt()
    )
}

fn agrees(case: &str, source: &str) {
    let out = on_both(case, source);
    assert!(out.contains(AGREE), "{case}:\n{out}");
}

const SPAWN_H: &str = "spawn H(pos: (40, 40))\n  spawn K(pos: (60, 40))";
const POOL_H: &str = "pool hs: H[2]\n";
const SPAWN_POOL: &str =
    "spawn H(pos: (40, 40)) in hs\n  spawn H(pos: (60, 40)) in hs\n  spawn K(pos: (80, 40))";

#[test]
fn a_scene_suspend_freezes_the_animation_of_an_actor_with_no_script() {
    agrees(
        "susp-handler-only",
        &game("", SPAWN_H, "", &Freezer::SuspendOthers),
    );
}

#[test]
#[ignore = "pre-release: builds a ROM; the reach of haiku_divergences' finding, two of whose shapes stay warm"]
fn prerelease_a_cut_freezes_a_pooled_actor_with_no_script() {
    agrees("cut-pooled", &game("", SPAWN_POOL, POOL_H, &Freezer::Cut));
}

#[test]
#[ignore = "pre-release: builds a ROM; the reach of haiku_divergences' finding, two of whose shapes stay warm"]
fn prerelease_a_scene_suspend_freezes_a_pooled_actor_with_no_script() {
    agrees(
        "susp-pooled",
        &game("", SPAWN_POOL, POOL_H, &Freezer::SuspendOthers),
    );
}

#[test]
#[ignore = "pre-release: builds a ROM; the reach of haiku_divergences' finding, two of whose shapes stay warm"]
fn prerelease_a_cut_freezes_an_actor_with_several_handlers_and_no_script() {
    let handlers = "  every 3 {\n    anim step\n  }\n  when over {\n    anim step\n  }\n";
    agrees(
        "cut-many-handlers",
        &game(handlers, SPAWN_H, "", &Freezer::Cut),
    );
}

#[test]
#[ignore = "pre-release: builds a ROM; the reach of haiku_divergences' finding, two of whose shapes stay warm"]
fn prerelease_a_named_suspend_freezes_the_named_kind_with_no_script() {
    agrees(
        "named-h",
        &game("", SPAWN_H, "", &Freezer::SuspendNamed("H")),
    );
}

#[test]
#[ignore = "pre-release: builds a ROM; the reach of haiku_divergences' finding, two of whose shapes stay warm"]
fn prerelease_a_named_suspend_leaves_an_unnamed_kind_animating() {
    agrees(
        "named-k",
        &game("", SPAWN_H, "", &Freezer::SuspendNamed("K")),
    );
}

#[test]
#[ignore = "pre-release: builds a ROM; the reach of haiku_divergences' finding, two of whose shapes stay warm"]
fn prerelease_a_scene_suspend_freezes_a_pooled_actor_with_a_script() {
    agrees(
        "susp-pooled-script",
        &game(
            "  wait until over\n",
            SPAWN_POOL,
            POOL_H,
            &Freezer::SuspendOthers,
        ),
    );
}

#[test]
#[ignore = "pre-release: builds a ROM; the reach of haiku_divergences' finding, two of whose shapes stay warm"]
fn prerelease_a_cut_freezes_an_actor_with_a_script_and_a_handler() {
    agrees(
        "cut-script-handler",
        &game(
            "  when over {\n    anim step\n  }\n  wait until over\n",
            SPAWN_H,
            "",
            &Freezer::Cut,
        ),
    );
}

/// A game whose actor `H` issues the suspension itself, from `h_body`,
/// when `over` is set; the scene only waits.
fn self_freeze(h_fields: &str, h_body: &str, spawn: &str, pools: &str) -> String {
    format!(
        "game G {{ target: dmg, edition: 1 }}\n\
         sprite w 8x8 from \"w.pixels\" (a, b) {{\n  step: [a, b] every 8\n}}\n\
         var over: bool = false\n\
         actor H 8x8 sprite w {{\n{h_fields}  every frame {{\n    anim step\n  }}\n{h_body}}}\n\
         {pools}\
         scene S {{\n  {spawn}\n  wait 100\n}}\n\
         start S\n\
         test T1 \"the issuer's own animation\" in S {{\n  tick 22\n  set over = true\n  tick 12\n  expect over\n}}\n"
    )
}

const TWO_SLOTS: &str =
    "spawn H(pos: (40, 40), id: 0) in hs\n  spawn H(pos: (60, 40), id: 1) in hs";

#[test]
#[ignore = "pre-release: builds a ROM; the reach of haiku_divergences' finding, two of whose shapes stay warm"]
fn prerelease_a_handler_that_issues_a_suspend_freezes_its_own_animation_with_no_script() {
    let body = "  when over {\n    suspend others { wait 12 }\n  }\n";
    agrees(
        "self-handler-only",
        &self_freeze("", body, "spawn H(pos: (40, 40))", ""),
    );
}

#[test]
#[ignore = "pre-release: builds a ROM; the reach of haiku_divergences' finding, two of whose shapes stay warm"]
fn prerelease_a_handler_that_issues_a_suspend_freezes_its_own_animation_with_a_script() {
    let body = "  when over {\n    suspend others { wait 12 }\n  }\n  wait 1000\n";
    agrees(
        "self-handler-script",
        &self_freeze("", body, "spawn H(pos: (40, 40))", ""),
    );
}

#[test]
#[ignore = "pre-release: builds a ROM; the reach of haiku_divergences' finding, two of whose shapes stay warm"]
fn prerelease_a_script_that_issues_a_suspend_keeps_its_own_animation() {
    let body = "  wait until over\n  suspend others { wait 12 }\n";
    agrees(
        "self-script",
        &self_freeze("", body, "spawn H(pos: (40, 40))", ""),
    );
}

#[test]
#[ignore = "pre-release: builds a ROM; the reach of haiku_divergences' finding, two of whose shapes stay warm"]
fn prerelease_a_pooled_script_that_issues_a_suspend_freezes_the_other_slots_animation() {
    let body = "  wait until over && id == 0\n  suspend others { wait 12 }\n";
    agrees(
        "self-pooled-script",
        &self_freeze("  id: u8 = 0\n", body, TWO_SLOTS, POOL_H),
    );
}

#[test]
fn a_pooled_handler_that_issues_a_suspend_freezes_every_slots_animation() {
    let body = "  when over && id == 0 {\n    suspend others { wait 12 }\n  }\n";
    agrees(
        "self-pooled-handler",
        &self_freeze("  id: u8 = 0\n", body, TWO_SLOTS, POOL_H),
    );
}
