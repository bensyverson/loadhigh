//! Leaf NT1btM: `text` and `center` lowered to K9's `Text` (patterns.md
//! Errata 13) on the write queue's visible lane, the game font's glyphs
//! numbered by 09 ▸ Subsetting and numbering, and the forms still refused
//! by name.

use ldh_ir::LayoutItem;
use ldh_ir::lir::{self, Op, Operand, TextPiece};
use ldh_lower::LowerError;

use crate::support::{lower, lower_text};

const HEAD: &str = "game P { target: dmg, edition: 1 }\nvar n: u8 = 7\n";

fn refused(body: &str, why: &str) {
    let text = format!("{HEAD}{body}");
    match lower_text("p", &text) {
        Err(LowerError::Unsupported { what, .. }) => assert!(what.contains(why), "{what}"),
        other => panic!("not refused for {why}: {other:?}"),
    }
}

/// Every `Text` op of the program, in script and block order.
fn texts(p: &lir::Program) -> Vec<(u16, Vec<TextPiece>, bool)> {
    let mut out = Vec::new();
    for s in &p.scripts {
        for b in &s.blocks {
            for op in &b.ops {
                if let Op::Text {
                    address,
                    pieces,
                    allow_tear,
                } = op
                {
                    out.push((*address, pieces.clone(), *allow_tear));
                }
            }
        }
    }
    out
}

/// A piece list's text, literals through the font, holes as `{}`.
fn shown(p: &lir::Program, pieces: &[TextPiece]) -> String {
    pieces
        .iter()
        .map(|piece| match piece {
            TextPiece::Lit(i) => p.texts[*i]
                .iter()
                .map(|&g| p.font[usize::from(g) - 1])
                .collect(),
            TextPiece::U8(_)
            | TextPiece::U16 { .. }
            | TextPiece::Name { .. }
            | TextPiece::Stored { .. }
            | TextPiece::Fixed { .. } => "{}".to_owned(),
        })
        .collect()
}

#[test]
fn pong_lowers_with_its_text_and_center() {
    let p = lower("pong");
    let mut got: Vec<(u16, String)> = texts(&p)
        .iter()
        .map(|(a, pieces, _)| (*a, shown(&p, pieces)))
        .collect();
    got.sort();
    got.dedup();
    // `text … at (1, 0)`; `center` on a 20-tile screen: "PONG" from
    // column 8 of row 6, "PRESS START" from 4 of 12, both results of the
    // `if` from 6 of 8.
    let want: Vec<(u16, String)> = vec![
        (0x9801, "P1 {}   CPU {}".into()),
        (0x98C8, "PONG".into()),
        (0x9906, "CPU WINS".into()),
        (0x9906, "YOU WIN".into()),
        (0x9984, "PRESS START".into()),
    ];
    assert_eq!(got, want);
    assert!(p.queue.is_some(), "a program that writes has a queue");
}

/// 09: most-used first by occurrences in the program's literals, each
/// counted once (the proc inlined twice still counts once), ties by code
/// point; the digits a `u8` hole shows occur in no literal, so they come
/// last, by code point.
#[test]
fn pongs_glyphs_are_numbered_most_used_first() {
    let p = lower("pong");
    let font: String = p.font.iter().collect();
    assert_eq!(font, " PSNUCIORTW1AEGY023456789");
}

/// rv121 F1's ruling (06 ▸ Memory layout ▸ VRAM): tile 0 stays blank for
/// the background map's never-written cells, so the font's first glyph is
/// number 1 and no literal holds 0.
#[test]
fn glyphs_number_from_1_leaving_tile_0_blank() {
    let p = lower("pong");
    assert_eq!(p.font[0], ' ');
    let space = p.texts.iter().flatten().copied().min();
    assert_eq!(space, Some(1), "the most-used glyph, the space, is 1");
    let last = p.texts.iter().flatten().copied().max().unwrap();
    assert!(usize::from(last) <= p.font.len());
}

#[test]
fn a_hole_is_a_u8_piece_of_its_operand() {
    let p = lower_text(
        "p",
        &format!(
            "{HEAD}scene S {{\n  text \"N{{n}}\" at (0, 2)\n  loop {{ yield }}\n}}\nstart S\n"
        ),
    )
    .unwrap();
    let t = texts(&p);
    assert_eq!(t.len(), 1);
    assert_eq!(t[0].0, 0x9840);
    assert!(matches!(t[0].1[1], TextPiece::U8(Operand::Abs { .. })));
}

#[test]
fn a_scene_declared_allow_tear_opts_its_texts_in() {
    let p = lower_text(
        "p",
        &format!(
            "{HEAD}scene S allow tear {{\n  text \"A\" at (0, 0)\n  loop {{ yield }}\n}}\nstart S\n"
        ),
    )
    .unwrap();
    assert!(texts(&p).iter().all(|t| t.2));
}

#[test]
fn a_program_with_no_text_has_no_queue_and_no_display() {
    let p = lower("das");
    assert!(p.queue.is_none());
    assert!(p.texts.is_empty() && p.font.is_empty());
    let layout = ldh_lower::layout_map(&p);
    assert!(
        !layout
            .items
            .iter()
            .any(|i| matches!(i, LayoutItem::Display(_)))
    );
}

/// 06 ▸ Trace format: a program with a write queue lists `$display`,
/// so the record carries the visible lane's backlog, `tear` and
/// `blocked` (06 Revision 785).
#[test]
fn a_program_that_writes_lists_its_display() {
    let p = lower("pong");
    let layout = ldh_lower::layout_map(&p);
    let display = layout
        .items
        .iter()
        .find_map(|i| match i {
            LayoutItem::Display(m) => Some(m),
            _ => None,
        })
        .expect("$display");
    let names: Vec<&str> = display.iter().map(|(k, _)| k).collect();
    assert_eq!(names, ["backlog.visible", "tear", "blocked"]);
    let q = p.memory.symbol("wQueue").expect("the queue's bytes");
    assert!(q.address >= p.memory.union_start + p.memory.union_len);
    assert_eq!(q.address % 256, 0, "the queue starts on a page");
    assert!(p.memory.symbol("wTextBuf").is_some());
}

#[test]
fn a_text_at_a_computed_position_is_refused_by_name() {
    refused(
        "scene S {\n  text \"A\" at (n, 0)\n  loop { yield }\n}\nstart S\n",
        "a `text` at a position not known at compile time",
    );
}

#[test]
fn a_hole_of_another_type_is_refused_by_name() {
    refused(
        "var s: i8 = -1\nscene S {\n  text \"{s}\" at (0, 0)\n  loop { yield }\n}\nstart S\n",
        "a text hole of type i8",
    );
}

#[test]
fn a_hole_with_a_format_is_refused_by_name() {
    refused(
        "scene S {\n  text \"{n:03}\" at (0, 0)\n  loop { yield }\n}\nstart S\n",
        "a text hole with a format",
    );
}

#[test]
fn a_center_of_a_template_with_holes_is_refused_by_name() {
    refused(
        "scene S {\n  center(\"N{n}\", 3)\n  loop { yield }\n}\nstart S\n",
        "a `center` of a text with holes",
    );
}

/// A text on the fixed layer, by `on fixed` or by a `hud` scene's default,
/// is K9's `Text` at the window map's cells (patterns.md Errata 21; leaf
/// nKrsTG: before the window split was built it was refused by name).
#[test]
fn a_text_on_the_fixed_layer_lands_on_the_window_map() {
    for body in [
        "scene S {\n  hud top 1\n  text \"A\" at (1, 0)\n  loop { yield }\n}\nstart S\n",
        "scene S {\n  hud top 1\n  text \"A\" at (1, 0) on fixed\n  loop { yield }\n}\nstart S\n",
    ] {
        let p = lower_text("p", &format!("{HEAD}{body}")).unwrap();
        let t = texts(&p);
        assert_eq!(t.len(), 1, "{body}");
        assert_eq!(t[0].0, 0x9C01, "{body}");
        assert_eq!(p.scenes[0].hud_rows, 1);
    }
}

#[test]
fn a_text_longer_than_the_copier_is_refused_by_name() {
    let long = "A".repeat(129);
    refused(
        &format!("scene S {{\n  text \"{long}\" at (0, 0)\n  loop {{ yield }}\n}}\nstart S\n"),
        "a text of more than 128 glyphs",
    );
}
