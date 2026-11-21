//! Review rv223's probes of d42da572 (a variable-font say's letters per
//! step capped at max) and a4956a8b (▼ blanked when the last page's A is
//! taken). Three scenarios no earlier test reaches:
//!
//! - A say typed straight from the scene's start puts its first step in
//!   the display-off flush, which bounds nothing (04 §7 ▸ Speed,
//!   Revision 1300): the whole first page and ▼ are typed in tick 1 on
//!   both executors. On the ROM that runs the cap's free path
//!   (textvar.asm ▸ VtType ▸ `.letter`, VB_FREE set and VB_CAP refilled
//!   to 255), which no other `--on both` test reaches: every other
//!   agreement test either yields first (max_letters.rs ▸ `capped`) or
//!   types at most five letters in the flushed tick
//!   (test_variable_fonts.rs), and `ldh measure` runs the ROM alone.
//! - Two says waiting at once are answered by one A, which blanks the
//!   box's shared ▼ tile twice in one tick, each write in the say's own
//!   share, both trails ending in that tick.
//! - A say in a variable font typed beside a raster band, a combination
//!   no earlier test builds (raster_hud.rs's boxes are the game font's).

use crate::rv209_probes::{agrees, game, ragged, screens};

/// 100 one-pixel `a`s and 12 six-pixel `H`s (113 glyphs, two lines) at
/// `max`, typed from the scene's first tick: the interpreter is free
/// (`Share::free`, say.rs ▸ blank_more's tick 1 sibling) and the ROM
/// refills its step's letter counter, so both type the page and ▼ in the
/// display-off tick, and the A after it blanks ▼ and ends the say.
#[test]
fn the_display_off_tick_types_past_the_cap_on_both() {
    let text = format!("{} {}", "a".repeat(100), "H".repeat(12));
    let body = format!(
        "scene S {{
  messages rows 2 at row 16 font talk
  await say \"{text}\" speed max
  done = 1
  loop {{ yield }}
}}"
    );
    let test =
        "  tick 1\n  screen \"rv223-f0.png\"\n  press a\n  screen \"rv223-f1.png\"\n  expect done == 1\n"
            .to_string();
    agrees("rv223-free", &ragged(), &game(&body, &test));
}

/// The actor's say and the scene's, both waiting on the box's ▼: one A
/// answers both, each say blanking the same owned tile (its own 16 + E
/// in the share, twice in the tick), and both trails complete in it.
#[test]
fn one_a_answers_two_waiting_says_and_blanks_their_mores() {
    let body = "\
var a_done: u8 = 0
actor Talker 8x8 {
  await say \"HI\" speed max
  a_done = 1
  loop { yield }
}
scene S {
  messages rows 2 at row 16 font talk
  spawn Talker(pos: (0, 0))
  await say \"II II\" speed max
  done = 2
  loop { yield }
}"
    .to_string();
    let test = format!(
        "{}  press a\n{}  expect a_done == 1\n  expect done == 2\n",
        screens("rv223-w", 4),
        screens("rv223-x", 2)
    );
    agrees("rv223-two", &ragged(), &game(&body, &test));
}

/// A say in a variable font typed beside a raster band: the band's
/// entries and the window's splits share one STAT schedule (05 ▸
/// Revision 997) while the typer's writes share the tick's queue, and
/// the two agree tick by tick. No earlier test puts a variable-font box
/// beside bands (raster_hud.rs's boxes are the game font's).
#[test]
fn a_variable_say_beside_a_band_agrees() {
    let text = format!("{} {}", "a".repeat(40), "H".repeat(8));
    let src = format!(
        "game F {{ target: dmg, edition: 1 }}
font talk variable from \"assets/fonts/talk.yaff\"
var done: u8 = 0
var t: u8 = 0
raster sky scroll.x {{
  lines 0..8: t
}}
scene S {{
  raster sky
  messages rows 2 at row 16 font talk
  await say \"{text}\" speed max
  done = 1
  loop {{
    t +%= 1
    yield
  }}
}}
start S
test T \"rv223\" {{
  tick 1
  screen \"rv223-b0.png\"
  press a
  screen \"rv223-b1.png\"
  expect done == 1
}}
"
    );
    agrees("rv223-band", &ragged(), &src);
}
