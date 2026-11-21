//! Leaf APjnE0: a variable-font say at `max` types at most 12 letters a
//! step (ldh-ir lir ▸ VAR_STEP_LETTERS; 04 §7 ▸ Speed, Revision 1300), as
//! well as at most what the tick's share holds, so a font of 1 px letters,
//! whose letters mostly reach no new tile and cost no share, no longer
//! types ~56 a tick. The display-off tick, which nothing bounds, is exempt.

use std::collections::BTreeMap;

use ldh_interp::{Art, Framebuffer, Interp, Placement};
use ldh_ir::Button;
use ldh_ir::lir::{FontArt, FontArtGlyph};

use crate::support::{check, parse_clean};
use crate::variable_fonts::{ROW0, ink};

/// The cap, written out so a change to it is seen here.
const CAP: usize = 12;

/// `a` 1 px of ink, `H` 5 of ink and 1 of paper, the space 3 of paper,
/// ▼; no `X`.
fn ones() -> FontArt {
    let glyph = |key: &str, width: u8, row: u8| FontArtGlyph {
        key: key.to_owned(),
        width,
        rows: [row; 8],
    };
    FontArt {
        name: "talk".to_owned(),
        glyphs: vec![
            glyph("a", 1, 0x80),
            glyph("H", 6, 0xF8),
            glyph(" ", 3, 0x00),
            glyph("\u{25BC}", 8, 0x7E),
        ],
    }
}

/// The frame after each of `ticks` ticks of a box saying `text` at `speed`,
/// `yield` first unless `at_once` (the scene's first tick is flushed with
/// the display off), A held in the ticks `presses` names (1-based).
fn frames(
    text: &str,
    speed: &str,
    at_once: bool,
    ticks: usize,
    presses: &[usize],
) -> Vec<Framebuffer> {
    let first = if at_once { "" } else { "  yield\n" };
    let src = format!(
        "game G {{ target: dmg, edition: 1 }}
font talk variable from \"assets/fonts/talk.yaff\"
scene S {{
  messages rows 2 at row 16 font talk
{first}  await say \"{text}\"{speed}
  loop {{ yield }}
}}
start S
"
    );
    let files = parse_clean("t.ldh", &src);
    let checked = check(&files);
    let mut interp = Interp::new(&checked).unwrap_or_else(|e| panic!("{e:?}"));
    interp.set_placement(Placement {
        fonts: BTreeMap::from([("talk".to_owned(), ones())]),
        ..Placement::default()
    });
    (1..=ticks)
        .map(|t| {
            let held: &[Button] = if presses.contains(&t) {
                &[Button::A]
            } else {
                &[]
            };
            interp.tick(held).unwrap_or_else(|e| panic!("{e:?}"));
            interp.frame(&Art::default())
        })
        .collect()
}

/// The ink pixels of a box row, columns 1 to 18.
fn inked(f: &Framebuffer, row: u16) -> usize {
    ink(f, 8, ROW0 + 8 * row, 144).matches('#').count()
}

/// 100 `a`s, one line of 13 tiles: before the cap the share's 7 tiles a
/// tick held about 56 of them; now 12 letters a tick.
#[test]
fn a_step_at_max_types_at_most_the_cap() {
    let f = frames(&"a".repeat(100), " speed max", false, 10, &[]);
    assert_eq!(inked(&f[0], 0), 0, "the yield's tick");
    for (k, f) in f.iter().enumerate().skip(1) {
        assert_eq!(inked(f, 0), (CAP * k).min(100), "tick {}", k + 1);
    }
}

/// A letter the font lacks draws nothing and costs no share, but is a
/// letter of the step: 20 `X`s, then `a`s.
#[test]
fn a_letter_the_font_lacks_counts_toward_the_cap() {
    let text = format!("{}{}", "X".repeat(20), "a".repeat(30));
    let f = frames(&text, " speed max", false, 5, &[]);
    assert_eq!(inked(&f[1], 0), 0);
    assert_eq!(inked(&f[2], 0), 2 * CAP - 20);
    assert_eq!(inked(&f[3], 0), 3 * CAP - 20);
}

/// The cap runs on across a line's end within a step: 72 `a`s (6 caps
/// exactly) and 12 `H`s, which do not fit beside them, then 71 and the
/// `H`s, whose first H is the sixth step's 12th letter.
#[test]
fn the_cap_runs_across_a_line_end() {
    let hs = "H".repeat(12);
    let f = frames(
        &format!("{} {hs}", "a".repeat(72)),
        " speed max",
        false,
        8,
        &[],
    );
    assert_eq!(inked(&f[5], 0), 60);
    assert_eq!(inked(&f[6], 0), 72);
    assert_eq!(
        inked(&f[6], 1),
        0,
        "the cap ended the step at the line's end"
    );
    assert!(inked(&f[7], 1) > 0);
    let f = frames(
        &format!("{} {hs}", "a".repeat(71)),
        " speed max",
        false,
        8,
        &[],
    );
    assert_eq!(inked(&f[6], 0), 71);
    assert_eq!(inked(&f[6], 1), 5, "one H, 5 px of ink");
}

/// The scene's first tick lands with the display off, which bounds
/// nothing: the whole page, past the cap.
#[test]
fn the_display_off_tick_types_past_the_cap() {
    let f = frames(&"a".repeat(100), " speed max", true, 1, &[]);
    assert_eq!(inked(&f[0], 0), 100);
}

/// A press rushes a paced say to `max`, which the cap bounds from that
/// tick; before it, a letter a tick.
#[test]
fn a_rushed_say_is_capped() {
    let f = frames(&"a".repeat(100), " speed 1", false, 5, &[3]);
    assert_eq!(inked(&f[1], 0), 1);
    assert_eq!(inked(&f[2], 0), 1 + CAP);
    assert_eq!(inked(&f[3], 0), 1 + 2 * CAP);
}
