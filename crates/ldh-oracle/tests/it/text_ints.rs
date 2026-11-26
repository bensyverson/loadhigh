//! Leaf RcpyGL: integer text holes on the ROM beyond a `u8`/`u16` and a
//! width: `u32`, the signed types, and `{v:0N}` and `{v:+}` on every
//! integer (03 ▸ Templates ▸ Formats). The interpreter's source is
//! ldh-interp text_format.rs ▸ number; the ROM's glyphs are compared with
//! its screen cell by cell. Names carry the `int68-` prefix:
//! must_agree's work folder is shared by name.

use crate::rv114_probes::{must_agree, ticks};
use crate::text_cells::cell_differences;
use crate::text_waits::{box_series, input};

const VARS: &str = "var a: u8 = 255\nvar a0: u8 = 0\nvar b: i8 = -128\nvar b1: i8 = -1\n\
var b2: i8 = 127\nvar c: u16 = 65535\nvar d: i16 = -32768\nvar d1: i16 = -5\n\
var e: u32 = 4294967295\nvar e0: u32 = 0\nvar e1: u32 = 100000\n\
var f: i32 = -2147483648\nvar f1: i32 = 2147483647\nvar f2: i32 = -1\n";

fn agree(name: &str, src: &str, n: u32) {
    must_agree(name, src, &ticks(n + 3));
    if let Some(d) = cell_differences(&format!("{name}-cells"), src, n) {
        assert!(d.is_empty(), "{name}: {}", d.join("\n"));
    }
}

fn scene(lines: &[&str]) -> String {
    let mut s = format!("game Int68 {{ target: dmg, edition: 1 }}\n{VARS}scene S {{\n");
    for (r, l) in lines.iter().enumerate() {
        s.push_str(&format!("  text \"{l}\" at (0, {r})\n"));
    }
    s.push_str("  loop { yield }\n}\nstart S\n");
    s
}

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_every_integer_type_with_every_format_agrees() {
    let src = scene(&[
        "{a:6}|{a:06}|{a:+}",
        "{a0:3}|{a0:03}|{a0:+}",
        "{b:+}|{b:06}|{b:6}",
        "{b1:+}|{b1:03}|{b2:+}",
        "{c:+}|{c:07}|{c:2}",
        "{d:+}|{d:08}|{d:3}",
        "{d1:4}|{d1:04}|{d1:+}",
        "{e}|{e:12}|{e0}",
        "{e:+}|{e:012}",
        "{e0:+}|{e0:05}|{e0:4}",
        "{e1}|{e1:08}|{e1:+}",
        "{f}|{f:+}",
        "{f:013}|{f:12}",
        "{f1}|{f1:+}|{f1:011}",
        "{f2}|{f2:+}|{f2:05}",
        "{a:02}|{c:03}|{e:03}",
        "{f2:1}|{b1:01}|{b1:02}",
    ]);
    agree("int68-all", &src, 4);
}

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_values_change_between_draws() {
    let src = "game Int68Moves { target: dmg, edition: 1 }\nvar u: u32 = 0\nvar s: i32 = 0\nvar t: i16 = 0\n\
         scene S {\n  loop {\n    text \"{u}|{u:06}|{u:+}\" at (0, 0)\n    \
         text \"{s}|{s:05}|{s:+}\" at (0, 1)\n    text \"{t:+} {t:04} {t:6}\" at (0, 2)\n    \
         u = (u % 500000000) * 7 + 12345\n    s = s % 1000000000 - (u % 100000) as i32 * 3\n    t = t % 20000 - 1999\n    yield\n  }\n}\nstart S\n";
    must_agree("int68-moves", src, &ticks(40));
    for n in [3, 11, 25] {
        if let Some(d) = cell_differences("int68-movecells", src, n) {
            assert!(d.is_empty(), "after {n}:\n{}", d.join("\n"));
        }
    }
}

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_stored_texts_hold_integers_read_now_and_copied() {
    let src = format!(
        "game Int68Stored {{ target: dmg, edition: 1 }}\n{VARS}var msg: text = \"S{{e}} {{f:+}} {{b:05}}\"\nvar kept: text\n\
         proc note(v: u32, w: i16, x: i8) {{\n  kept = \"V{{v:07}} W{{w:+}} X{{x:4}} {{v}}\"\n}}\n\
         scene S {{\n  text msg at (0, 1)\n  note(70000, -300, -7)\n  text kept at (0, 3)\n  wait 2\n  \
         e = 12\n  f = -99\n  b = 7\n  note(4000000000, 32000, 127)\n  text msg at (0, 5)\n  text kept at (0, 7)\n  \
         loop {{ yield }}\n}}\nstart S\n"
    );
    must_agree("int68-stored", &src, &ticks(6));
    for n in [1, 5] {
        if let Some(d) = cell_differences("int68-storedcells", &src, n) {
            assert!(d.is_empty(), "after {n}:\n{}", d.join("\n"));
        }
    }
}

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_say_and_a_messages_box_show_integers() {
    let src = format!(
        "game Int68Say {{ target: dmg, edition: 1 }}\n{VARS}scene S {{\n  messages rows 3 at row 12\n  wait 1\n  \
         await say \"{{e}} AND {{f}} {{f1:+}} {{b:06}} {{c:08}} {{d:+}}\" speed max\n  \
         await say \"{{e0:+}} {{f2:+}} {{e1:010}}\" speed max\n  loop {{ yield }}\n}}\nstart S\n"
    );
    let presses: Vec<(u32, &[&str])> = (1..=3).map(|k| (k * 8, &["a"][..])).collect();
    must_agree("int68-say", &src, &input(40, &presses));
    if let Some(d) = box_series(
        "int68-saycells",
        &src,
        &presses,
        &[6, 10, 14, 18, 22, 26, 30, 34],
        12,
    ) {
        assert!(d.is_empty(), "{}", d.join("\n"));
    }
}

/// 128 glyphs exactly, with a u32 and an i32 hole in the middle.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_text_of_128_glyphs_with_wide_holes_agrees() {
    let fill = "ABCDEFGHIJKLMNOPQRSTUVWXYZ";
    let lit = |n: usize| -> String { fill.chars().cycle().take(n).collect() };
    // 4294967295 is 10 glyphs and -2147483648 is 11: 128 - 21 = 107.
    let show = format!("{}{{e}}{}{{f}}{}", lit(50), lit(30), lit(27));
    let src = format!(
        "game Int68Wide {{ target: dmg, edition: 1 }}\n{VARS}scene S {{\n  wait 1\n  text \"{show}\" at (0, 0)\n  loop {{ yield }}\n}}\nstart S\n"
    );
    agree("int68-wide", &src, 5);
}

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_hud_shows_integers() {
    let src = format!(
        "game Int68Hud {{ target: dmg, edition: 1 }}\n{VARS}proc draw_hud() {{\n  text \"{{e1:07}} {{f:+}}\" at (0, 0) on fixed\n  text \"{{d:6}}|{{b2:+}}\" at (0, 1) on fixed\n}}\n\
         scene S {{\n  hud top 2\n  draw_hud()\n  wait 1\n  e1 += 5\n  draw_hud()\n  loop {{ yield }}\n}}\nstart S\n"
    );
    must_agree("int68-hud", &src, &ticks(9));
    if let Some(d) = box_series("int68-hudcells", &src, &[], &[3, 8], 0) {
        assert!(d.is_empty(), "{}", d.join("\n"));
    }
}

/// A typed index (a `u8` here) takes every integer format, and a stored
/// text with integer holes before and after another stored text parks its
/// tail (textstore.asm ▸ TextPark).
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_typed_indexes_and_stored_texts_around_integers_agree() {
    let src = format!(
        "game Int68Idx {{ target: dmg, edition: 1 }}\n{VARS}var foes: u8[3] = [1, 2, 3]\nvar k: foes.Index = 2\n\
         var inner: text = \"<{{f}}|{{e:+}}>\"\nvar outer: text = \"{{b:+}}{{inner}}{{d:07}}\"\n\
         scene S {{\n  wait 1\n  text \"{{k}} {{k:+}} {{k:03}} {{k:4}}\" at (0, 0)\n  text outer at (0, 2)\n  \
         text \"{{inner}}{{outer}}{{e}}\" at (0, 4)\n  loop {{ yield }}\n}}\nstart S\n"
    );
    agree("int68-idx", &src, 5);
}

/// A stored text of exactly 128 glyphs, an `i32` and a `u32` in it, read
/// now and copied: the dry run's room (textstore.asm ▸ TsDry) is the
/// widest cell count, so the text fills the buffer with no room to spare.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_stored_text_of_128_glyphs_with_wide_integers_agrees() {
    let fill = "ABCDEFGHIJKLMNOPQRSTUVWXYZ";
    let lit = |n: usize| -> String { fill.chars().cycle().take(n).collect() };
    // 11 + 10 glyphs of holes in each text: 107 of literals.
    let src = format!(
        "game Int68Full {{ target: dmg, edition: 1 }}\n{VARS}var live: text = \"{}{{f}}{}{{e}}{}\"\nvar kept: text\n\
         proc keep(v: i32, w: u32) {{\n  kept = \"{}{{v}}{}{{w}}{}\"\n}}\n\
         scene S {{\n  keep(-2147483648, 4294967295)\n  wait 1\n  text live at (0, 0)\n  wait 2\n  text kept at (0, 8)\n  loop {{ yield }}\n}}\nstart S\n",
        lit(40),
        lit(30),
        lit(37),
        lit(50),
        lit(30),
        lit(27)
    );
    agree("int68-full", &src, 8);
}

/// A program whose only text is one integer hole has no literal piece and
/// no `u8` hole, yet needs textfixed.asm's glyph table.
#[test]
fn a_text_of_nothing_but_an_integer_hole_agrees() {
    let src = format!(
        "game Int68Bare {{ target: dmg, edition: 1 }}\n{VARS}scene S {{\n  wait 1\n  text \"{{e}}{{f1}}\" at (0, 0)\n  text \"{{f}}{{e}}\" at (0, 1)\n  loop {{ yield }}\n}}\nstart S\n"
    );
    agree("int68-bare", &src, 4);
}
