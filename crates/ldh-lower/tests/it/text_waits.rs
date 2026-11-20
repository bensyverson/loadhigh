//! Leaf Pv5aGz: the built-in waits (`await fade`, `say`, `dialog`,
//! `menu`) and the `messages` box, where they lower (patterns.md Errata
//! 111 and 112) and where they are refused by name.

use ldh_ir::lir::{Op, TextWaitRun};
use ldh_lower::LowerError;

use crate::support::{lower_text, scene};

fn refused(text: &str, why: &str) {
    match lower_text("tw", text) {
        Err(LowerError::Unsupported { what, .. }) => assert!(what.contains(why), "{what}"),
        other => panic!("not refused for {why}: {other:?}"),
    }
}

fn game(body: &str) -> String {
    format!("game Tw {{ target: dmg, edition: 1 }}\n{body}")
}

#[test]
fn a_say_lowers_to_a_site_its_box_down_to_the_last_row() {
    let p = lower_text(
        "tw",
        &game(
            "scene S {\n  messages rows 4 at row 14\n  await say \"HELLO THERE, THIS IS TWO LINES.\"\n  loop { yield }\n}\nstart S\n",
        ),
    )
    .expect("lowers");
    assert_eq!(scene(&p, "S").window_rows, 0b1111 << 14);
    assert_eq!(p.text_waits.len(), 1);
    let TextWaitRun::Say(s) = &p.text_waits[0].run else {
        panic!("a say");
    };
    assert_eq!((s.every, s.pages.len(), s.pages[0].len()), (2, 1, 2));
    // The box's rows are the window map's first rows ($9C00 on).
    assert_eq!(s.rows, vec![0x9C00, 0x9C20, 0x9C40, 0x9C60]);
    assert_eq!(s.pages[0][0].0, 0x9C01);
    assert_eq!(s.more.0, 0x9C60 + 19);
    let ops: Vec<&Op> = p.scripts[0].blocks.iter().flat_map(|b| &b.ops).collect();
    assert!(ops.iter().any(|o| matches!(o, Op::TextWaitStart(0))));
    assert!(
        ops.iter()
            .any(|o| matches!(o, Op::TextWaitStep { site: 0, .. }))
    );
}

#[test]
fn a_text_on_a_box_row_goes_to_its_window_row() {
    let p = lower_text(
        "tw",
        &game("scene S {\n  messages rows 2 at row 16\n  text \"HI\" at (3, 17)\n  loop { yield }\n}\nstart S\n"),
    )
    .expect("lowers");
    let at: Vec<u16> = p.scripts[0]
        .blocks
        .iter()
        .flat_map(|b| &b.ops)
        .filter_map(|o| match o {
            Op::Text { address, .. } => Some(*address),
            _ => None,
        })
        .collect();
    assert_eq!(at, vec![0x9C00 + 32 + 3]);
}

#[test]
fn an_await_fade_of_a_constant_is_shades_between_waits() {
    let p = lower_text(
        "tw",
        &game("scene S {\n  await fade out 4\n  await fade in 0\n  loop { yield }\n}\nstart S\n"),
    )
    .expect("lowers");
    let shades: Vec<u8> = p.scripts[0]
        .blocks
        .iter()
        .flat_map(|b| &b.ops)
        .filter_map(|o| match o {
            Op::Shade(s) => Some(*s),
            _ => None,
        })
        .collect();
    // Out of 4: shifts 0, 1, 2, 3 after ticks 1 to 4; in of 0: 0 at once.
    assert_eq!(shades, vec![0, 1, 2, 3, 0]);
}

#[test]
fn a_say_of_a_template_with_holes_is_refused() {
    refused(
        &game(
            "var n: u8 = 3\nscene S {\n  messages rows 4 at row 14\n  await say \"N {n}\"\n}\nstart S\n",
        ),
        "text with holes",
    );
}

#[test]
fn a_say_with_a_computed_speed_is_refused() {
    refused(
        &game(
            "var n: u8 = 3\nscene S {\n  messages rows 4 at row 14\n  await say \"N\" speed n\n}\nstart S\n",
        ),
        "`say … speed` not known at compile time",
    );
}

#[test]
fn a_box_in_a_declared_font_is_refused() {
    refused(
        &game(
            "font talk fixed from \"assets/fonts/talk.yaff\"\nscene S {\n  messages rows 4 at row 14 font talk\n  await say \"N\"\n}\nstart S\n",
        ),
        "`messages … font`",
    );
}

/// A box short of the last row, and a box beside a top HUD, are window
/// segments of their own (patterns.md Errata 229; before leaf VP90fG both
/// were refused by name): each box row is the window map's row of the
/// shown rows above it.
#[test]
fn a_box_short_of_the_last_row_is_a_window_segment() {
    let p = lower_text(
        "tw",
        &game("scene S {\n  messages rows 2 at row 10\n  await say \"N\"\n}\nstart S\n"),
    )
    .expect("lowers");
    assert_eq!(scene(&p, "S").window_rows, 0b11 << 10);
    let TextWaitRun::Say(s) = &p.text_waits[0].run else {
        panic!("a say");
    };
    assert_eq!(s.rows, vec![0x9C00, 0x9C20]);
}

#[test]
fn a_box_beside_a_top_hud_follows_the_huds_rows_in_the_window_map() {
    let p = lower_text(
        "tw",
        &game(
            "scene S {\n  hud top 1\n  messages rows 2 at row 16\n  await say \"N\"\n}\nstart S\n",
        ),
    )
    .expect("lowers");
    assert_eq!(scene(&p, "S").window_rows, 1 | 0b11 << 16);
    assert_eq!(scene(&p, "S").hud_rows, 1);
    let TextWaitRun::Say(s) = &p.text_waits[0].run else {
        panic!("a say");
    };
    assert_eq!(s.rows, vec![0x9C20, 0x9C40]);
}

/// Leaf uodumq lifts the refusal of a kept `Choice` (patterns.md Errata
/// 127): the wait, then its result copied out of the site's state.
#[test]
fn a_kept_choice_lowers_to_the_waits_result() {
    let p = lower_text(
        "tw",
        &game(
            "var k: u8 = 0\nscene S {\n  let c = await menu [\"A\", \"B\"]\n  if c is .Back { k = 1 }\n}\nstart S\n",
        ),
    )
    .expect("lowers");
    let ops: Vec<&Op> = p.scripts[0].blocks.iter().flat_map(|b| &b.ops).collect();
    assert!(
        ops.iter()
            .any(|o| matches!(o, Op::TextWaitResult { site: 0, .. }))
    );
}

#[test]
fn a_say_in_a_pooled_kind_is_refused() {
    refused(
        &game(
            "actor T 8x8 {\n  await say \"N\"\n}\npool ts: T[2]\nscene S {\n  messages rows 4 at row 14\n  spawn T(pos: (0, 0)) in ts\n  loop { yield }\n}\nstart S\n",
        ),
        "pooled kind",
    );
}

#[test]
fn a_menu_at_a_computed_cell_is_refused() {
    refused(
        &game("var x: u8 = 2\nscene S {\n  await menu [\"A\"] at (x, 3)\n}\nstart S\n"),
        "menu's `at` not known at compile time",
    );
}
