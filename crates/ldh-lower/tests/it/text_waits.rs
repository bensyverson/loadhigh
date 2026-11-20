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

fn says(p: &ldh_ir::lir::Program) -> Vec<&ldh_ir::lir::SayWait> {
    p.text_waits
        .iter()
        .filter_map(|w| match &w.run {
            TextWaitRun::Say(s) => Some(s),
            TextWaitRun::Menu(_) => None,
        })
        .collect()
}

/// Leaf bYBZJg (question 863 (a)): a template with holes is formatted at
/// the `await` and wrapped there, so the site has no pages of its own.
#[test]
fn a_say_of_a_template_with_holes_wraps_at_the_await() {
    let p = lower_text(
        "tw",
        &game(
            "var n: u8 = 3\nscene S {\n  messages rows 4 at row 14\n  await say \"N {n}\"\n  loop { yield }\n}\nstart S\n",
        ),
    )
    .expect("lowers");
    let s = says(&p)[0];
    let d = s.dynamic.as_ref().expect("wrapped at run time");
    assert!(s.pages.is_empty() && s.stored.is_none());
    // A literal "N " and up to three digits.
    assert_eq!(d.cap, 5);
    // The text's cells: column 1 of the box's four rows.
    assert_eq!(d.lines, vec![0x9C01, 0x9C21, 0x9C41, 0x9C61]);
    let ops: Vec<&Op> = p.scripts[0].blocks.iter().flat_map(|b| &b.ops).collect();
    let at = |f: &dyn Fn(&Op) -> bool| ops.iter().position(|o| f(o)).expect("the op");
    let format = at(&|o| matches!(o, Op::TextWaitFormat { site: 0, .. }));
    let start = at(&|o| matches!(o, Op::TextWaitStart(0)));
    assert!(format < start, "formatted before the wait starts");
}

#[test]
fn a_literal_say_beside_one_with_holes_stays_wrapped_at_compile_time() {
    let p = lower_text(
        "tw",
        &game(
            "var n: u8 = 3\nscene S {\n  messages rows 4 at row 14\n  await say \"A LITERAL\"\n  await say \"N {n}\"\n  loop { yield }\n}\nstart S\n",
        ),
    )
    .expect("lowers");
    let all = says(&p);
    assert!(all[0].dynamic.is_none() && !all[0].pages.is_empty());
    assert!(all[1].dynamic.is_some());
}

#[test]
fn a_stored_say_wraps_at_the_await_only_where_a_stored_text_has_holes() {
    let literal = lower_text(
        "tw",
        &game(
            "var t: text = \"ALL LITERAL\"\nscene S {\n  messages rows 2 at row 16\n  await say t\n  loop { yield }\n}\nstart S\n",
        ),
    )
    .expect("lowers");
    let s = says(&literal)[0];
    assert!(s.stored.is_some() && s.dynamic.is_none());
    let holey = lower_text(
        "tw",
        &game(
            "var n: u8 = 1\nvar t: text = \"A {n}\"\nvar u: text = \"LITERAL\"\nscene S {\n  messages rows 2 at row 16\n  await say u\n  loop { yield }\n}\nstart S\n",
        ),
    )
    .expect("lowers");
    let s = says(&holey)[0];
    assert!(s.stored.is_none() && s.dynamic.as_ref().is_some_and(|d| d.cap == 128));
}

/// A dialog of a stored text had no pages to lay out for its descriptors;
/// wrapped at the `await` it needs none.
#[test]
fn a_dialog_of_a_stored_text_wraps_at_the_await() {
    let p = lower_text(
        "tw",
        &game(
            "var t: text = \"SURE?\"\nscene S {\n  messages rows 2 at row 16\n  await dialog t choice [\"YES\", \"NO\"]\n  loop { yield }\n}\nstart S\n",
        ),
    )
    .expect("lowers");
    let s = says(&p)[0];
    assert!(s.dynamic.is_some() && s.choice.is_some());
}

/// A trail awaits one wait at a time, so its says share a block and a
/// buffer; another trail's say has its own, past it.
#[test]
fn the_says_of_a_trail_share_a_buffer_and_another_trails_do_not() {
    let p = lower_text(
        "tw",
        &game(
            "var n: u8 = 3\nactor Talker 8x8 {\n  await say \"ACTOR {n}\"\n  loop { yield }\n}\nscene S {\n  messages rows 2 at row 16\n  spawn Talker(pos: (0, 0))\n  await say \"ONE {n}\"\n  await say \"TWO {n} {n} {n} {n}\"\n  loop { yield }\n}\nstart S\n",
        ),
    )
    .expect("lowers");
    let mut at: Vec<(u16, u16)> = says(&p)
        .iter()
        .map(|s| {
            let d = s.dynamic.as_ref().expect("wrapped");
            (d.block, d.buf)
        })
        .collect();
    at.sort_unstable();
    at.dedup();
    // The scene's two says share one, the actor's is another.
    assert_eq!(at.len(), 2, "{at:?}");
    // The buffer sits past the block's head and its two bytes a line, and
    // the later block starts after the earlier one's buffer, the widest
    // text's glyphs (19, "TWO " and three of "{n} ") past it.
    let sym = p.memory.symbol("wTextWaits").expect("the symbol");
    assert_eq!(at[0].1 - at[0].0, 4 + 2 * 2);
    assert!(at[1].0 >= at[0].1 + 9, "{at:?}");
    assert!(at[0].0 >= sym.address && at[1].1 + 19 <= sym.address + sym.bytes);
}

#[test]
fn a_template_whose_widest_form_passes_128_glyphs_is_refused() {
    let x = "X".repeat(125);
    refused(
        &game(&format!(
            "var n: u16 = 1\nscene S {{\n  messages rows 2 at row 16\n  await say \"{x}{{n}}\"\n}}\nstart S\n"
        )),
        "more than 128 glyphs",
    );
}

/// A choice's items and a menu's are laid out at compile time, cells and
/// all: their holes stay refused, by a name that says so.
#[test]
fn a_dialog_choice_or_menu_item_with_holes_is_refused() {
    refused(
        &game(
            "var n: u8 = 3\nscene S {\n  messages rows 2 at row 16\n  await dialog \"OK?\" choice [\"YES {n}\", \"NO\"]\n}\nstart S\n",
        ),
        "dialog choice or menu item with holes",
    );
    refused(
        &game(
            "var n: u8 = 3\nscene S {\n  messages rows 2 at row 16\n  await menu [\"BUY {n}\", \"LEAVE\"]\n}\nstart S\n",
        ),
        "dialog choice or menu item with holes",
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
