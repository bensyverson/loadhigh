//! Leaf VP90fG: `clear(fixed)` and `clear(bg)` on the ROM (04 §7;
//! question 812 (b); patterns.md Errata 230), each row one fill record of
//! the game font's space: the queue's charges and tears compared with the
//! interpreter's (programs after ldh-interp's clear.rs), and the screen
//! pixel for pixel (window_screens.rs's helper), with the display off (a
//! scene's first tick) and on (a later tick, `allow tear`).

use crate::rv114_probes::{agrees_or_is_refused, must_agree, ticks};
use crate::window_screens::screen_differences;

const GAME: &str = "game G { target: dmg, edition: 1 }\n";

/// The screens after each of `at` ticks; the ROM's is shot a frame
/// later, so each is a tick whose writes have landed and whose next tick
/// writes nothing.
fn screens_agree(name: &str, source: &str, at: &[u32]) {
    for &t in at {
        let Some(d) = screen_differences(&format!("{name}-{t}"), source, t) else {
            return;
        };
        assert!(d.is_empty(), "{name} after {t} ticks:\n{}", d.join("\n"));
    }
}

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_clear_bg_in_an_allow_tear_tick_agrees() {
    let src = format!(
        "{GAME}scene S allow tear {{\n  text \"HELLO\" at (0, 0)\n  text \"THERE\" at (3, 20)\n  wait 1\n  clear(bg)\n  wait 1\n  text \"AFTER\" at (2, 2)\n  wait 20\n}}\nstart S\n"
    );
    must_agree("clear-bg", &src, &ticks(14));
    screens_agree("clear-bg", &src, &[12]);
}

#[test]
fn clear_bg_in_the_first_tick_lands_at_once() {
    let src =
        format!("{GAME}scene S {{\n  clear(bg)\n  text \"HI\" at (1, 1)\n  wait 9\n}}\nstart S\n");
    must_agree("clear-first", &src, &ticks(6));
    screens_agree("clear-first", &src, &[2]);
}

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_clear_bg_inside_an_allow_tear_block_agrees() {
    let src = format!(
        "{GAME}scene S {{\n  text \"HELLO\" at (0, 0) on bg\n  wait 1\n  allow tear {{\n    clear(bg)\n  }}\n  wait 20\n}}\nstart S\n"
    );
    must_agree("clear-block", &src, &ticks(14));
    screens_agree("clear-block", &src, &[12]);
}

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_clear_fixed_under_a_top_hud_and_its_overlay_agrees() {
    let src = format!(
        "{GAME}scene S allow tear {{\n  hud top 1 overlay 9\n  text \"SCORE\" at (0, 0) on fixed\n  text \"BACK\" at (2, 4) on bg\n  wait 1\n  text \"PAUSE\" at (7, 9) on fixed\n  wait 1\n  clear(fixed)\n  wait 9\n}}\nstart S\n"
    );
    must_agree("clear-fixed", &src, &ticks(8));
    screens_agree("clear-fixed", &src, &[1, 2, 4]);
}

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_clear_fixed_with_a_bottom_hud_and_a_box_agrees() {
    let src = format!(
        "{GAME}scene S allow tear {{\n  hud bottom 1\n  messages rows 2 at row 10\n  text \"LOW\" at (0, 17) on fixed\n  text \"BOX\" at (0, 10) on fixed\n  wait 1\n  clear(fixed)\n  wait 9\n}}\nstart S\n"
    );
    must_agree("clear-fixed-box", &src, &ticks(8));
    screens_agree("clear-fixed-box", &src, &[1, 4]);
}

/// A clear in a proc called from scenes whose fixed layers differ: each
/// scene's rows are another number of window-map rows.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_clear_fixed_in_code_of_scenes_whose_windows_differ_agrees_or_is_refused() {
    let src = format!(
        "{GAME}proc wipe(n: u8) {{ if n > 0 {{ clear(fixed) }} }}\nscene A allow tear {{\n  hud top 1\n  wipe(1)\n  wait 2\n  goto B\n}}\nscene B allow tear {{\n  hud top 2\n  wipe(1)\n  wait 9\n}}\nstart A\n"
    );
    agrees_or_is_refused("clear-two", &src, &ticks(8), "a `clear(fixed)`");
}
