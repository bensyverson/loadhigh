//! Review rv163's probes of the built-in waits on the ROM (commit
//! fe9eb722: `await fade`, `say`, `dialog`, `menu`, the `messages` box
//! through the window). Each probe asserts what the language requires
//! (the interpreter and the ROM agree), so a red probe is a finding.

use gbcli_protocol::{FontAsset, FontGlyph, GlyphOrigin};

use crate::cuts::{RBGP, lowered, register_trace};
use crate::rv114_probes::must_agree;
use crate::support::coded_game;

fn coded_font(chars: &[char]) -> FontAsset {
    FontAsset {
        source: "coded".into(),
        label: "Coded".into(),
        fixed: true,
        glyphs: chars
            .iter()
            .map(|&c| FontGlyph {
                key: c.to_string(),
                width: 8,
                rows: [(c as u32 & 0xFF) as u8, 0xFF, 0, 0, 0, 0, 0, 0],
                origin: GlyphOrigin::Drawn,
            })
            .collect(),
    }
}

/// The BGP each tick's frame shows on the interpreter, from the shift
/// read off cell (1, 1)'s full second row.
pub(crate) fn interp_bgp(source: &str, ticks: u32) -> Vec<i64> {
    let parses = vec![ldh_syntax::check("rv163.ldh", &coded_game(source))];
    let checked = ldh_check::check(&parses);
    let lir = ldh_lower::lower(&checked).expect("lowers");
    let mut art = ldh_interp::Art::default();
    art.fonts.insert("coded".into(), coded_font(&lir.font));
    let mut interp = ldh_interp::Interp::new(&checked).unwrap();
    let mut out = Vec::new();
    for _ in 0..ticks {
        interp.tick(&[]).unwrap();
        let frame = interp.frame(&art);
        let w = usize::from(frame.width);
        let s = 3 - frame.shades[(8 + 1) * w + 8];
        out.push(i64::from([0xE4u8, 0x90, 0x40, 0x00][usize::from(s)]));
    }
    out
}

/// Two fades at once: the scene's `fade in 3` runs before the actor's
/// `fade out 30` in each tick, so on the interpreter the actor's step,
/// which sets the shift in every tick it runs (waits.rs ▸ fade_step),
/// wins each tick. ldh-lower await_fade.rs shades only where the actor's
/// shift changes (i = 1, 10, 20, 30), so on the ROM the scene's shades
/// stand in the ticks between.
const TWO_FADES: &str = r#"game Rv163TwoFades { target: dmg, edition: 1 }
var k: u8 = 0
actor Fader 8x8 {
  await fade out 30
  loop { yield }
}
scene S {
  text "HI" at (1, 1)
  spawn Fader(pos: (0, 0))
  wait 3
  await fade in 3
  loop {
    k += 1
    yield
  }
}
start S
"#;

#[test]
fn rv163_two_fades_at_once_shade_as_the_interpreter() {
    let ticks = 16;
    let want = interp_bgp(TWO_FADES, ticks);
    let lir = lowered("rv163-twofades", TWO_FADES);
    let Some(bgp) = register_trace("rv163-twofades", &lir, RBGP, ticks + 1) else {
        eprintln!("skipped: no gbcli or RGBDS");
        return;
    };
    assert_eq!(bgp[1..].to_vec(), want, "ROM {bgp:x?}");
}

/// A menu, in an actor, down a two-row box with four items: its last two
/// rows are past the box, rows the fixed layer does not show. While the
/// checker could not place an actor's draw in a scene, the interpreter
/// stopped at them (debug check fixed_row_undeclared, draw.rs ▸
/// fixed_rows_shown) and the lowering, which had placed them in the
/// window's map (text_box.rs ▸ fixed_cell) and built, came to refuse them
/// by name (leaf qAXgQS); since leaf WnX6Em the checker refuses it first.
const MENU_PAST_BOX: &str = r#"game Rv163MenuPastBox { target: dmg, edition: 1 }
var step: u8 = 0
actor Asker 8x8 {
  await menu ["ONE", "TWO", "THREE", "FOUR"]
  step = 1
  loop { yield }
}
scene S {
  messages rows 2 at row 16
  wait 1
  spawn Asker(pos: (0, 0))
  loop { yield }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv163_a_menu_past_the_box_is_refused_before_both_sides() {
    refused_before_both_sides("rv163-menupastbox", MENU_PAST_BOX);
}

/// `source` is refused by the checker, D-FIXED-ROW-UNDECLARED alone, so
/// neither executor runs it: the checker judges an actor's draw by the
/// scenes that hold it (leaf WnX6Em). Before, it checked, the interpreter
/// stopped in its first ten ticks and the lowering refused it by name
/// (text_box.rs ▸ fixed_run), a refusal that stays as a guard.
pub(crate) fn refused_before_both_sides(name: &str, source: &str) {
    let parses = vec![ldh_syntax::check(&format!("{name}.ldh"), source)];
    assert!(parses[0].errors().is_empty(), "{:?}", parses[0].errors());
    let checked = ldh_check::check(&parses);
    let errs: Vec<&str> = checked
        .diagnostics
        .iter()
        .filter(|d| d.severity == ldh_diag::Severity::Error)
        .map(|d| d.code.name())
        .collect();
    assert_eq!(errs, ["D-FIXED-ROW-UNDECLARED"], "{source}");
    assert!(checked.runnable().is_none());
}

/// An actor's fade, then its say, frozen by the scene's `suspend others`
/// part way: the frozen trail's fade stands still on both sides
/// (await_fade.rs: its waits freeze), and so does its say's countdown.
const FROZEN: &str = r#"game Rv163Frozen { target: dmg, edition: 1 }
var step: u8 = 0
var k: u8 = 0
actor Fader 8x8 {
  await fade out 12
  step = 1
  await fade in 0
  await say "FROZEN LETTERS TYPE ON AFTER" speed 2
  step = 2
  loop { yield }
}
scene S {
  messages rows 2 at row 16
  text "HI" at (1, 1) on bg
  spawn Fader(pos: (0, 0))
  wait 4
  suspend others {
    wait 5
  }
  wait 14
  suspend others {
    wait 7
  }
  loop {
    k += 1
    yield
  }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv163_a_frozen_fade_and_say_agree() {
    let ticks = 60;
    let want = interp_bgp(FROZEN, ticks);
    let lir = lowered("rv163-frozen", FROZEN);
    let Some(bgp) = register_trace("rv163-frozen", &lir, RBGP, ticks + 1) else {
        eprintln!("skipped: no gbcli or RGBDS");
        return;
    };
    assert_eq!(bgp[1..].to_vec(), want, "ROM {bgp:x?}");
    must_agree(
        "rv163-frozen",
        FROZEN,
        r#"{"ticks": 70, "keys": [[50, ["a"]], [51, []], [60, ["a"]], [61, []]], "pokes": []}"#,
    );
}

/// A held for many ticks through a say and a menu, and Down held through
/// the menu: only the tick a button goes down presses it, on both sides
/// (runtime.asm ▸ hPressed; ldh-interp World::pressed).
const HELD: &str = r#"game Rv163Held { target: dmg, edition: 1 }
var step: u8 = 0
var k: u8 = 0
scene S {
  messages rows 4 at row 14
  wait 1
  await say "ONE TWO THREE FOUR FIVE SIX SEVEN EIGHT NINE TEN ELEVEN TWELVE" speed 1
  step = 1
  await menu ["A", "B", "C", "D"] wrap
  step = 2
  loop {
    k += 1
    yield
  }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv163_held_buttons_press_once_on_both_sides() {
    must_agree(
        "rv163-held",
        HELD,
        r#"{"ticks": 120, "keys": [[5, ["a"]], [40, []], [45, ["a"]], [80, ["down"]], [100, []], [102, ["down"]], [103, []], [106, ["a"]], [107, []]], "pokes": []}"#,
    );
}
