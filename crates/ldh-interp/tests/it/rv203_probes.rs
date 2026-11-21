//! Review rv203's probes of d0a33ff8 (a message box in a variable font on
//! the interpreter: vartype.rs, share.rs, say.rs).

use std::collections::BTreeMap;

use ldh_interp::{Art, Framebuffer, Interp, Placement, TraceShape};
use ldh_ir::Button;
use ldh_ir::lir::{FontArt, FontArtGlyph};

use crate::support::{check, parse_clean};

const HEAD: &str = "game G { target: dmg, edition: 1 }
font talk variable from \"assets/fonts/talk.yaff\"
";

/// The box's first row is screen row 16, pixel row 128.
const ROW0: u16 = 128;

/// `a` to `h`, 1 to 8 px wide, each row a pattern whose bits right of the
/// width are set (gbcli masks them; a renderer that does not draws them).
/// No ▼ and no space.
fn ragged() -> FontArt {
    let glyphs = (0..8u8)
        .map(|i| {
            let mut rows = [0u8; 8];
            for (r, row) in rows.iter_mut().enumerate() {
                *row = (0x9D ^ (r as u8).wrapping_mul(37) ^ i.wrapping_mul(11)) | 0x01;
            }
            FontArtGlyph {
                key: char::from(b'a' + i).to_string(),
                width: i + 1,
                rows,
            }
        })
        .collect();
    FontArt {
        name: "talk".to_owned(),
        glyphs,
    }
}

/// gbcli's `layout::draw` (crates/font/src/layout.rs), verbatim but for
/// the glyph's type.
fn gbcli_draw(data: &mut [u8], x: u32, width: u8, rows: &[u8; 8]) {
    const HEIGHT: usize = 8;
    let tile = (x / 8) as usize * HEIGHT;
    let o = x % 8;
    let width = u32::from(width);
    let mask = (0xFF00u16 >> width) as u8;
    for (r, &row) in rows.iter().enumerate() {
        let bits = row & mask;
        let first = &mut data[tile + r];
        *first = (*first & !(mask >> o)) | (bits >> o);
        if o + width > 8 {
            let next = &mut data[tile + HEIGHT + r];
            let back = 8 - o;
            *next = (*next & !(mask << back)) | (bits << back);
        }
    }
}

/// gbcli's `layout::set` of `text` in `font`: the line's tiles, 1bpp.
fn gbcli_set(font: &FontArt, text: &str) -> (u32, Vec<u8>) {
    let glyphs: Vec<&FontArtGlyph> = text
        .chars()
        .filter_map(|c| font.glyphs.iter().find(|g| g.key == c.to_string()))
        .collect();
    let width: u32 = glyphs.iter().map(|g| u32::from(g.width)).sum();
    let mut data = vec![0u8; width.div_ceil(8) as usize * 8];
    let mut x = 0;
    for g in glyphs {
        gbcli_draw(&mut data, x, g.width, &g.rows);
        x += u32::from(g.width);
    }
    (width, data)
}

/// Pixel (`x`, `y`) of a gbcli line, ink or not.
fn gbcli_ink(data: &[u8], x: u32, y: usize) -> bool {
    let t = (x / 8) as usize;
    data[t * 8 + y] & (0x80 >> (x % 8)) != 0
}

fn interp_of(src: &str, font: FontArt, f: impl FnOnce(&mut Interp<'_>)) {
    let files = parse_clean("t.ldh", &format!("{HEAD}{src}"));
    let checked = check(&files);
    let mut interp = Interp::new(&checked).unwrap_or_else(|e| panic!("{e:?}"));
    interp.set_placement(Placement {
        fonts: BTreeMap::from([("talk".to_owned(), font)]),
        ..Placement::default()
    });
    interp.set_shape(TraceShape {
        display: true,
        ..TraceShape::default()
    });
    f(&mut interp);
}

fn ink(f: &Framebuffer, x: u16, y: u16, w: u16) -> String {
    (x..x + w)
        .map(|x| if f.shade(x, y) == 3 { '#' } else { '.' })
        .collect()
}

fn box_say(text: &str, speed: &str) -> String {
    format!(
        "var done: u8 = 0
scene S {{
  messages rows 2 at row 16 font talk
  await say \"{text}\"{speed}
  done = 1
  loop {{ yield }}
}}
start S
"
    )
}

/// 144 px, every width at every pen offset mod 8 that the sums reach.
const EXACT_LINE: &str = "abcdefghhgfedcbaabcdefghhgfedcba";

/// A line of glyphs 1 to 8 px wide, their bits right of the width set,
/// straddling tiles at many offsets, drawn exactly as gbcli's `set` draws
/// it, from pixel 8; exactly 144 px stays one line and leaves column 19
/// alone; and with no ▼ in the font the say still waits for A and ends.
#[test]
fn rv203_a_line_matches_gbclis_layout_pixel_for_pixel() {
    let font = ragged();
    let (width, data) = gbcli_set(&font, EXACT_LINE);
    assert_eq!(width, 144);
    interp_of(&box_say(EXACT_LINE, " speed max"), font, |interp| {
        interp.tick(&[]).unwrap_or_else(|e| panic!("{e:?}"));
        let f = interp.frame(&Art::default());
        for y in 0..8u16 {
            let want: String = (0..144)
                .map(|x| {
                    if gbcli_ink(&data, x, usize::from(y)) {
                        '#'
                    } else {
                        '.'
                    }
                })
                .collect();
            assert_eq!(ink(&f, 8, ROW0 + y, 144), want, "row {y}");
            assert_eq!(ink(&f, 0, ROW0 + y, 8), "........", "column 0, row {y}");
            assert_eq!(ink(&f, 152, ROW0 + y, 8), "........", "column 19, row {y}");
            assert_eq!(ink(&f, 0, ROW0 + 8 + y, 160), ".".repeat(160), "row 1, {y}");
        }
        interp.tick(&[]).unwrap();
        assert_eq!(interp.record().vars["done"], 0);
        interp.tick(&[Button::A]).unwrap();
        interp.tick(&[]).unwrap();
        assert_eq!(
            interp.record().vars["done"],
            1,
            "a font without ▼ ends on A"
        );
    });
}

/// One pixel more than the line holds: a word wider than the box breaks
/// after the last glyph that fits, the rest on the next row from pixel 8.
#[test]
fn rv203_a_word_wider_than_the_line_breaks_at_144_px() {
    let font = ragged();
    let text = format!("{EXACT_LINE}a");
    let (_, data) = gbcli_set(&font, EXACT_LINE);
    let (_, a) = gbcli_set(&font, "a");
    interp_of(&box_say(&text, " speed max"), font, |interp| {
        interp.tick(&[]).unwrap_or_else(|e| panic!("{e:?}"));
        let f = interp.frame(&Art::default());
        for y in 0..8u16 {
            let want: String = (0..144)
                .map(|x| {
                    if gbcli_ink(&data, x, usize::from(y)) {
                        '#'
                    } else {
                        '.'
                    }
                })
                .collect();
            assert_eq!(ink(&f, 8, ROW0 + y, 144), want, "row {y}");
            assert_eq!(ink(&f, 152, ROW0 + y, 8), "........", "column 19, row {y}");
            let a_ink = if gbcli_ink(&a, 0, usize::from(y)) {
                "#"
            } else {
                "."
            };
            assert_eq!(
                ink(&f, 8, ROW0 + 8 + y, 2),
                format!("{a_ink}."),
                "row 1, {y}"
            );
        }
    });
}

/// An empty say at any speed, and says of glyphs the font lacks at `max`
/// (their first tick queues the rows' blanking): none panics or hangs;
/// each waits for A and ends.
#[test]
fn rv203_empty_and_undrawable_says_end_on_a() {
    let cases = [
        ("", ""),
        ("", " speed 3"),
        ("", " speed max"),
        ("XYZ", " speed max"),
        ("   ", " speed max"),
        ("X Y Z", " speed max"),
    ];
    for (text, speed) in cases {
        interp_of(&box_say(text, speed), ragged(), |interp| {
            for _ in 0..12 {
                interp
                    .tick(&[])
                    .unwrap_or_else(|e| panic!("{text:?}{speed}: {e:?}"));
            }
            assert_eq!(interp.record().vars["done"], 0, "{text:?}{speed}");
            interp.tick(&[Button::A]).unwrap();
            interp.tick(&[]).unwrap();
            assert_eq!(interp.record().vars["done"], 1, "{text:?}{speed}");
        });
    }
}

/// In a font without ▼, a page whose last tick queues nothing (its last
/// letters are glyphs the font lacks, at a speed) leaves ▼'s group
/// number (say.rs ▸ var_step: `self.more = open_group()`) naming a group
/// that never closes, since an empty group is not closed (queue.rs ▸
/// close), so `landed(more)` stays false and no press of A ever ends the
/// say. The fixed font always queues ▼'s cell, so it never meets this.
#[test]
fn rv203_a_say_whose_last_tick_queues_nothing_ends_on_a() {
    let mut stuck = Vec::new();
    for text in ["XYZ", "ab X", "a   "] {
        for speed in ["", " speed 1", " speed 3"] {
            interp_of(&box_say(text, speed), ragged(), |interp| {
                for _ in 0..12 {
                    interp
                        .tick(&[])
                        .unwrap_or_else(|e| panic!("{text:?}{speed}: {e:?}"));
                }
                for _ in 0..20 {
                    interp.tick(&[Button::A]).unwrap();
                    interp.tick(&[]).unwrap();
                }
                if interp.record().vars["done"] != 1 {
                    stuck.push(format!("{text:?}{speed}"));
                }
            });
        }
    }
    assert!(stuck.is_empty(), "never ended: {stuck:?}");
}

/// The share's charges are the queue's: a say in a scene that does not
/// allow tearing, at `max` and at `speed 1`, in a ragged font whose
/// glyphs straddle tiles, over several pages and says, never tears (a
/// charge below the queue's would) and never leaves a backlog.
#[test]
fn rv203_the_share_never_undercharges_the_queue() {
    let long = "abc defgh hgf edcba abcdefgh hgfedcba aceg bdfh ".repeat(2);
    for speed in [" speed max", " speed 1", ""] {
        let src = format!(
            "scene S {{
  messages rows 3 at row 15 font talk
  loop {{
    await say \"{long}\"{speed}
    await say \"hhhhhhhh hhhhhhhh hhhhhhhh\"{speed}
  }}
}}
start S
"
        );
        interp_of(&src, ragged(), |interp| {
            for t in 0..600u32 {
                let held: &[Button] = if t % 25 == 24 { &[Button::A] } else { &[] };
                interp
                    .tick(held)
                    .unwrap_or_else(|e| panic!("{speed} tick {t}: {e:?}"));
                let d = interp.record().display.expect("display");
                assert_eq!(d.tear, 0, "{speed} tick {t}");
                assert_eq!(d.backlog.visible, 0, "{speed} tick {t}");
            }
        });
    }
}

/// `max` takes what the tick leaves (rulings ▸ Hundred-twenty-second
/// round 10), worked from 05 Revision 1090's charges by hand: 72 `b`
/// (2 px, ink then paper) are 144 px, four to a tile. The say's first
/// tick (the scene's second) has 162 less the rows' 2 × 25: tile 1 is
/// 21 + its cell's map write 6, each later tile 21 + 1, so tiles 1 to 4,
/// 16 letters (27 + 3 × 22 = 93; a fifth would make 115 > 112). Each
/// later tick has 162: 27 + 6 × 22 = 159, seven tiles, 28 letters.
///
/// (Leaf APjnE0, 04 §7 Revision 1300: a step now types at most 12 letters,
/// so the `b`s go 12 a tick, the cap binding before the share; this read
/// [0, 16, 44, 72]. The share's arithmetic is kept by 18 `h`s, 8 px, a
/// tile each: 4 tiles in the first tick, 7 in each later one.)
#[test]
fn rv203_max_types_as_far_as_the_share_allows_by_hand() {
    let typed = |c: char, n: usize, count: &dyn Fn(&str) -> usize| {
        let src = box_say(&c.to_string().repeat(n), " speed max")
            .replace("  await say", "  yield\n  await say");
        let mut letters = Vec::new();
        interp_of(&src, ragged(), |interp| {
            for _ in 0..4 {
                interp.tick(&[]).unwrap();
                let f = interp.frame(&Art::default());
                letters.push(count(&ink(&f, 8, ROW0, 144)));
            }
        });
        letters
    };
    // Each `b` inks one pixel of the row.
    let pixels = |row: &str| row.matches('#').count();
    assert_eq!(typed('b', 72, &pixels), [0, 12, 24, 36]);
    // Each `h` inks somewhere in its tile.
    let tiles = |row: &str| {
        let chars: Vec<char> = row.chars().collect();
        chars.chunks(8).filter(|t| t.contains(&'#')).count()
    };
    assert_eq!(typed('h', 18, &tiles), [0, 4, 11, 18]);
}

/// A say's group behind a backlog, in a scene that allows tearing, is cut
/// by the drain wherever B runs out. Each tick's newly reached cells are
/// queued ahead of their tiles' data (vartype.rs ▸ flush), so a drain that
/// stops between them points a cell at an owned tile still holding the
/// earlier say's pixels: "HHHH" left tile 1 as `#####.##`, and the new
/// say's "IIII" is `#.#.#.#.`. 05 Revision 1090 says "a cell never shows
/// an owned tile before the tick that draws it"; with the tiles' data
/// first, the cell would show the blank tile instead.
///
/// The first say types in the display-off tick; A in tick 2 ends it and
/// queues 128 + `m` glyphs on the background in one opted-in group, whose
/// first drain leaves the second text (m + 5) as a backlog; the next
/// tick's say is 8 + 2 × 25 + 6 (the map write) + 21 (tile 1) + …, so
/// for a backlog of 86 to 106 the drain stops between the map write and
/// the tile.
#[test]
fn rv203_a_torn_say_group_never_shows_an_earlier_says_pixels() {
    let talk = crate::variable_fonts::talk();
    let a = "A".repeat(128);
    let mut stale = Vec::new();
    for m in (60..=110).step_by(5) {
        let b = "B".repeat(m);
        let src = format!(
            "scene S {{
  messages rows 2 at row 16 font talk
  allow tear {{
    await say \"HHHH\" speed max
    text \"{a}\" at (0, 0) on bg
    text \"{b}\" at (0, 8) on bg
    wait 1
    await say \"IIII\" speed max
  }}
  loop {{ yield }}
}}
start S
"
        );
        interp_of(&src, talk.clone(), |interp| {
            let mut blanked = false;
            for t in 0..10u32 {
                let held: &[Button] = if t == 2 { &[Button::A] } else { &[] };
                interp
                    .tick(held)
                    .unwrap_or_else(|e| panic!("m {m} tick {t}: {e:?}"));
                let f = interp.frame(&Art::default());
                // The second say's clearing has landed once the first row's
                // first tile is blank (the first say's last A blanks ▼
                // too, so ▼'s column no longer marks it).
                if t >= 2 && ink(&f, 8, ROW0, 8) == "........" {
                    blanked = true;
                }
                if blanked && ink(&f, 8, ROW0, 8) == "#####.##" {
                    stale.push((m, t));
                }
            }
        });
    }
    assert!(
        stale.is_empty(),
        "the earlier say's pixels shown at (m, tick): {stale:?}"
    );
}
