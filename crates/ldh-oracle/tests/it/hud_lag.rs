//! Leaf xuQDza (review rv141 F1): with a HUD the split's STAT interrupt
//! wakes MainLoop's `halt` as well as VBlank, and a tick must not start
//! while its predecessor's published frame is untaken (04 §7, the
//! tick-locked drain). rv141_probes.rs holds the case the review found (a
//! lagging `allow tear` scene); these are the other shapes the wait meets:
//! a scene that may not tear, a scene change out of a lagging scene (the
//! VBlank's cut with a frame still published), a lag on a scene's first
//! tick after its display-off tick 0, and a HUD scene that never lags.

use crate::rv114_probes::{must_agree, ticks};
use crate::text_cells::cell_differences;

/// Each tick busy-waits a little longer than the last, so ticks end all
/// over the frame, the split line's window included, and from tick 1 on
/// ticks of `first`'s loop count or more overrun a frame.
fn lagging(scene: &str, first: u16, after: &str) -> String {
    format!(
        r#"game HudLag {{ target: dmg, edition: 1 }}
var n: u8 = 0
var i: u16 = 0
var lim: u16 = {first}
scene S{scene} {{
  hud top 2
  text "ABCDEFGHIJKLMNOPQRST" at (0, 3) on bg
  text "UVWXYZABCDEFGHIJKLMN" at (0, 4) on bg
  loop {{
    n += 1
    lim += 12
    i = 0
    while i < lim max 4000 {{ i += 1 }}
    text "N{{n}}" at (0, 5) on bg
    text "M{{n}}" at (0, 6) on bg
{after}    yield
  }}
}}
scene T {{
  hud top 1
  text "SCENE T" at (0, 4) on bg
  loop {{
    n += 1
    text "T{{n}}" at (0, 6) on bg
    yield
  }}
}}
start S
"#
    )
}

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_lagging_scene_that_may_not_tear_agrees() {
    must_agree("hudlagnotear", &lagging("", 0, ""), &ticks(120));
}

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_lagging_scene_that_may_not_tear_draws_what_the_interpreter_draws() {
    let Some(differ) = cell_differences("hud-lag-no-tear", &lagging("", 0, ""), 120) else {
        return;
    };
    assert!(differ.is_empty(), "{}", differ.join("\n"));
}

/// The scene change comes from a tick that overran, so its cut meets a
/// published frame the VBlank has not taken.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_scene_change_out_of_a_lagging_tick_agrees() {
    let src = lagging(" allow tear", 0, "    if n == 40 { goto T }\n");
    must_agree("hudlaggoto", &src, &ticks(90));
}

/// Every tick from the first (after the display-off tick 0) overruns.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_lag_on_the_first_tick_agrees() {
    must_agree("hudlagfirst", &lagging(" allow tear", 700, ""), &ticks(60));
}

/// A HUD scene whose ticks all fit their frame: the wait for the frame to
/// be taken must not cost it a frame.
#[test]
fn a_hud_scene_that_never_lags_agrees() {
    let src = r#"game HudFits { target: dmg, edition: 1 }
var n: u8 = 0
scene S {
  hud top 1
  loop {
    n += 1
    text "N{n}" at (0, 4) on bg
    yield
  }
}
start S
"#;
    must_agree("hudfits", src, &ticks(60));
}
