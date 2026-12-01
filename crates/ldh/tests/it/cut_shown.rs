//! `shown(t)` through a `cut`'s fade reads the same tick by tick on both
//! executors: a faded-blank screen shows nothing (07 ▸ `shown`), and a
//! cut's fade steps the palette by the seamless fade's levels, ⌊3i ÷ N⌋
//! after its i-th tick out and 3 − ⌊3i ÷ N⌋ in (05 ▸ Fades and flicker,
//! Revision 596). The interpreter used to leave a cut's fade out of the
//! screen, so `shown` was true all through it (haiku_divergences.rs).
//!
//! Each case reads `shown` of the old and the new scene's text after
//! every tick from the cut's on, and `--on both` reports the first tick
//! they differ at. The first case stays warm, beside the finding's own
//! (haiku_divergences.rs); the rest are pre-release.

use crate::haiku_divergences::{AGREE, on_both};

/// A test body that reads both texts after each of `ticks` ticks without
/// asserting either, so only a divergence fails it.
fn reads(ticks: u32) -> String {
    (0..ticks)
        .map(|_| {
            "  tick 1\n  expect shown(\"OLD\") || !shown(\"OLD\")\n  \
             expect shown(\"NEW\") || !shown(\"NEW\")\n"
        })
        .collect()
}

fn game(cut: &str, new_scene: &str, ticks: u32) -> String {
    format!(
        "game G {{ target: dmg, edition: 1 }}\n\
         var over: bool = false\n\
         scene S {{\n  center(\"OLD\", 7)\n  wait until over\n  {cut}\n  loop {{ yield }}\n}}\n\
         scene S2 {{\n{new_scene}  loop {{ yield }}\n}}\n\
         scene S3 {{\n  loop {{ yield }}\n}}\n\
         start S\n\
         test T1 \"reads\" in S {{\n  tick 3\n  set over = true\n{}}}\n",
        reads(ticks)
    )
}

const NEW: &str = "  center(\"NEW\", 9)\n";

fn agrees(case: &str, source: &str) {
    let out = on_both(case, source);
    assert!(out.contains(AGREE), "{case}:\n{out}");
}

#[test]
fn a_cut_fade_blanks_the_old_text_at_its_last_fade_out_tick() {
    agrees("out-16", &game("cut fade 16 { goto S2 }", NEW, 20));
}

#[test]
#[ignore = "pre-release: builds ROMs; the reach of haiku_divergences' finding, one case of which stays warm"]
fn prerelease_a_cut_fade_hides_the_new_text_until_the_fade_in_lightens() {
    agrees("in-16", &game("cut fade 16 { goto S2 }", NEW, 50));
}

#[test]
#[ignore = "pre-release: builds ROMs; the reach of haiku_divergences' finding, one case of which stays warm"]
fn prerelease_a_short_fade_agrees_tick_by_tick() {
    for n in [1u32, 2, 3, 4, 5, 6] {
        agrees(
            &format!("short-{n}"),
            &game(&format!("cut fade {n} {{ goto S2 }}"), NEW, 3 * n + 8),
        );
    }
}

#[test]
#[ignore = "pre-release: builds ROMs; the reach of haiku_divergences' finding, one case of which stays warm"]
fn prerelease_a_fade_of_a_cut_without_a_goto_blanks_and_lightens_the_same_scene() {
    agrees(
        "no-goto",
        &game("cut fade 8 { center(\"NEW\", 9) }", "", 30),
    );
}

#[test]
#[ignore = "pre-release: builds ROMs; the reach of haiku_divergences' finding, one case of which stays warm"]
fn prerelease_a_cut_without_a_fade_never_blanks() {
    agrees("bare", &game("cut { goto S2 }", NEW, 12));
}

#[test]
#[ignore = "pre-release: builds ROMs; the reach of haiku_divergences' finding, one case of which stays warm"]
fn prerelease_a_cut_issued_in_the_first_tick_after_a_cut_agrees() {
    // S2's first tick is S's fade-in freeze, in which S2's own cut stands
    // still (04 §7); its fade steps the palette after the first fade-in.
    agrees(
        "cut-in-first-tick",
        &game(
            "cut fade 4 { goto S2 }",
            "  center(\"NEW\", 9)\n  cut fade 4 { goto S3 }\n",
            40,
        ),
    );
}
