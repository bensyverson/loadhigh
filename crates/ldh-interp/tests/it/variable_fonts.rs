//! A message box in a variable font (04 §7 ▸ Fonts in text; 05 ▸ Variable
//! fonts; leaf Wd6vYo): `say` types letter by letter into the box's owned
//! tiles by gbcli's layout rules, at its speed or at `max` as far as the
//! tick's share of the write budget goes, a tile two letters of a tick
//! touch queued once; ▼ is drawn at column 19 of the last row and A turns
//! the page, whose rows are blanked. Without the font's converted glyphs
//! the run stops by name.

use std::collections::BTreeMap;

use ldh_interp::{Art, Framebuffer, Interp, Placement};
use ldh_ir::Button;
use ldh_ir::lir::{FontArt, FontArtGlyph};

use crate::support::{check, parse_clean};

/// `talk`: H 5 px of ink and 1 of paper, I 1 px of ink and 1 of paper, the
/// space 3 of paper, ▼ 6 px of ink in 8; no `X`.
pub(crate) fn talk() -> FontArt {
    let glyph = |key: &str, width: u8, row: u8| FontArtGlyph {
        key: key.to_owned(),
        width,
        rows: [row; 8],
    };
    FontArt {
        name: "talk".to_owned(),
        glyphs: vec![
            glyph("H", 6, 0xF8),
            glyph("I", 2, 0x80),
            glyph(" ", 3, 0x00),
            glyph("\u{25BC}", 8, 0x7E),
        ],
    }
}

const HEAD: &str = "game G { target: dmg, edition: 1 }
font talk variable from \"assets/fonts/talk.yaff\"
";

fn interp_of(src: &str, placed: bool, f: impl FnOnce(&mut Interp<'_>)) {
    let files = parse_clean("t.ldh", &format!("{HEAD}{src}"));
    let checked = check(&files);
    let mut interp = Interp::new(&checked).unwrap_or_else(|e| panic!("{e:?}"));
    if placed {
        interp.set_placement(Placement {
            fonts: BTreeMap::from([("talk".to_owned(), talk())]),
            ..Placement::default()
        });
    }
    f(&mut interp);
}

/// The frame after each tick of `held`, one a tick.
pub(crate) fn frames(src: &str, held: &[&[Button]]) -> Vec<Framebuffer> {
    let mut out = Vec::new();
    interp_of(src, true, |interp| {
        for h in held {
            interp.tick(h).unwrap_or_else(|e| panic!("{e:?}"));
            out.push(interp.frame(&Art::default()));
        }
    });
    out
}

/// Pixel row `y`'s ink as a string, `#` ink and `.` paper, from `x`, `w`
/// wide.
pub(crate) fn ink(f: &Framebuffer, x: u16, y: u16, w: u16) -> String {
    (x..x + w)
        .map(|x| if f.shade(x, y) == 3 { '#' } else { '.' })
        .collect()
}

/// The box's first row is screen row 16, pixel row 128.
pub(crate) const ROW0: u16 = 128;

pub(crate) fn box_say(text: &str, speed: &str) -> String {
    format!(
        "scene S {{
  messages rows 2 at row 16 font talk
  await say \"{text}\"{speed}
  loop {{ yield }}
}}
start S
"
    )
}

/// "HI HI" from column 1: H at 8, I at 14, the space at 16, H at 19 and I
/// at 25, the pen ending at 27.
const HI_HI: &str = "#####.#....#####.#.";

#[test]
fn a_say_in_a_variable_font_types_a_letter_every_n_ticks() {
    let f = frames(&box_say("HI HI", " speed 2"), &[&[] as &[Button]; 9]);
    // A letter in the say's first tick and every second tick after: the
    // first H in tick 1, I in 3, the space in 5, H in 7, I in 9.
    let shown = |t: usize| ink(&f[t - 1], 8, ROW0, 19);
    assert_eq!(shown(1), "#####..............");
    assert_eq!(shown(2), "#####..............");
    assert_eq!(shown(3), "#####.#............");
    assert_eq!(shown(7), "#####.#....#####...");
    assert_eq!(shown(9), HI_HI);
    // ▼ in column 19 of the last row once the page is typed, not before.
    assert_eq!(ink(&f[7], 152, ROW0 + 8, 8), "........");
    assert_eq!(ink(&f[8], 152, ROW0 + 8, 8), ".######.");
}

#[test]
fn a_say_at_max_types_its_page_in_one_tick_when_the_share_holds_it() {
    let f = frames(&box_say("HI HI", " speed max"), &[&[]]);
    assert_eq!(ink(&f[0], 8, ROW0, 19), HI_HI);
    assert_eq!(ink(&f[0], 152, ROW0 + 8, 8), ".######.");
}

/// 24 H's are 144 px, tiles 1 to 18 of the first row, typed from the
/// scene's second tick (its first is flushed with the display off, which
/// bounds nothing). In the say's first tick the rows' blanking takes
/// 2 × (20 + 5) of the share's B − H = 162, and each new tile 16 + 5 and a
/// cell of the tick's map write (its first 1 + 5): H 1 to 5, to pixel 37,
/// in tiles 1 to 4, which 27 + 3 × 22 = 93 of the 112 left hold; H 6
/// would touch tile 5 too.
#[test]
fn a_say_at_max_queues_as_many_tiles_as_the_share_holds() {
    let text = "H".repeat(24);
    let src = box_say(&text, " speed max").replace("  await say", "  yield\n  await say");
    let f = frames(&src, &[&[] as &[Button]; 5]);
    let h = |n: usize| format!("{}{}", "#####.".repeat(n), ".".repeat(6 * (24 - n)));
    assert_eq!(ink(&f[0], 8, ROW0, 144), ".".repeat(144));
    assert_eq!(ink(&f[1], 8, ROW0, 144), h(5));
    // Then H 6 to 13, to pixel 85: tiles 4 and 5 (tile 4 again, as H 6
    // changed it) and the cell of 5, 21 × 2 + 6, then tiles 6 to 10 and
    // their cells, 22 each, 158 of 162; H 14 would touch tile 11.
    assert_eq!(ink(&f[2], 8, ROW0, 144), h(13));
    assert_eq!(ink(&f[4], 8, ROW0, 144), h(24));
}

/// A press rushes the page to `max`; on ▼ it turns the page, whose rows
/// are blanked before its letters.
#[test]
fn a_press_rushes_the_page_and_turns_it() {
    // 14 "HI" are 137 px, and one more would pass the box's 144: two pages,
    // the second "H".
    let line = vec!["HI"; 13].join(" ");
    let src = box_say(&format!("{line} {line} H"), " speed 9");
    interp_of(&src, true, |interp| {
        let mut tick = |held: &[Button]| {
            interp.tick(held).unwrap_or_else(|e| panic!("{e:?}"));
            interp.frame(&Art::default())
        };
        assert_eq!(ink(&tick(&[]), 8, ROW0, 10), "#####.....");
        // Rushed by the press: 36 tiles at most 7 a tick, where 9 ticks a
        // letter would take 500.
        let mut f = tick(&[Button::A]);
        let mut n = 1;
        while ink(&f, 152, ROW0 + 8, 8) != ".######." {
            assert!(n < 8, "▼ not shown {n} ticks after the press");
            f = tick(&[]);
            n += 1;
        }
        let drawn = "#####.#....".repeat(13);
        assert_eq!(ink(&f, 8, ROW0, 143), drawn[..143]);
        assert_eq!(ink(&f, 8, ROW0 + 8, 143), drawn[..143]);
        // A press on ▼ turns the page: its rows blanked, then "H" at max.
        let f = tick(&[Button::A]);
        assert_eq!(ink(&f, 8, ROW0, 140), format!("#####{}", ".".repeat(135)));
        assert_eq!(ink(&f, 8, ROW0 + 8, 144), ".".repeat(144));
    });
}

/// A glyph the font lacks takes no room and draws nothing (gbcli's
/// layout), but is a letter of the schedule.
#[test]
fn a_glyph_the_font_lacks_takes_no_room() {
    let f = frames(&box_say("HXH", " speed 1"), &[&[] as &[Button]; 3]);
    assert_eq!(ink(&f[1], 8, ROW0, 12), "#####.......");
    assert_eq!(ink(&f[2], 8, ROW0, 12), "#####.#####.");
}

#[test]
fn a_box_in_a_variable_font_without_its_glyphs_stops_by_name() {
    interp_of(&box_say("HI", ""), false, |interp| {
        let e = interp.tick(&[]).expect_err("no glyphs were converted");
        let text = format!("{e:?}");
        assert!(text.contains("no host converted"), "{text}");
    });
}

#[test]
fn a_dialogs_choice_in_a_variable_box_is_the_checkers_to_refuse() {
    let src = "scene S {
  messages rows 2 at row 16 font talk
  let c = await dialog \"HI\" choice [\"H\", \"I\"]
  loop { yield }
}
start S
";
    let files = parse_clean("t.ldh", &format!("{HEAD}{src}"));
    let e = Interp::new(&check(&files))
        .err()
        .expect("a refused program");
    let text = format!("{e:?}");
    assert!(text.contains("a program ldh check refuses"), "{text}");
}

/// A glyph a variable font lacks is reported in the frame as a fixed font's
/// is (`ldh run --shot` warns); the space, which every font may lack, is
/// not.
#[test]
fn a_glyph_a_variable_font_lacks_is_a_missing_glyph() {
    let f = frames(&box_say("HX XH", " speed max"), &[&[]]);
    assert_eq!(f[0].missing_glyphs, vec!['X']);
    let f = frames(&box_say("HI HI", " speed max"), &[&[]]);
    assert!(f[0].missing_glyphs.is_empty(), "{:?}", f[0].missing_glyphs);
}
