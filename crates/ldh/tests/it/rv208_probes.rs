//! Review rv208's probes of c2c380d2 (a say in a variable font on the ROM:
//! ldh-gb textvar.asm, ldh-lower var_says.rs, the owned-tile compare).
//! Each runs `ldh test --on both` on a game folder holding a font.

use std::path::{Path, PathBuf};
use std::process::Command;

use crate::rv102_probes::gbcli;

/// `a` to `h`, 1 to 8 px wide, each row a pattern with ink in its first
/// and last column (rv203's ragged font, as gbcli's yaff can hold it),
/// with `H`, `I` and a 3 px space; ▼ when `more`.
fn ragged(more: bool) -> String {
    let mut s = String::from("name: talk\n");
    for i in 0..8u8 {
        let w = usize::from(i) + 1;
        s.push_str(&format!("\n'{}':\n", char::from(b'a' + i)));
        for r in 0..8u8 {
            let bits = (0x9D ^ r.wrapping_mul(37) ^ i.wrapping_mul(11)) | 0x80;
            let row: String = (0..w)
                .map(|x| {
                    if x + 1 == w || bits & (0x80 >> x) != 0 {
                        '@'
                    } else {
                        '.'
                    }
                })
                .collect();
            s.push_str(&format!("    {row}\n"));
        }
    }
    let mut block = |key: &str, row: &str| {
        s.push_str(&format!("\n{key}:\n"));
        for _ in 0..8 {
            s.push_str(&format!("    {row}\n"));
        }
    };
    block("u+0020", "...");
    block("'H'", "@...@.");
    block("'I'", "@.");
    if more {
        block("'\u{25BC}'", ".@@@@@@.");
    }
    s
}

fn folder(name: &str, font: &str, source: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("rv208")
        .join(name);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("assets/fonts")).unwrap();
    std::fs::create_dir_all(dir.join(".gbcli")).unwrap();
    std::fs::write(dir.join("assets/fonts/talk.yaff"), font).unwrap();
    std::fs::write(dir.join("f.ldh"), source).unwrap();
    dir
}

/// `ldh test --on both` on `source`: the exit code and the output.
fn both(name: &str, font: &str, source: &str) -> Option<(Option<i32>, String)> {
    let bin = gbcli()?;
    let dir = folder(name, font, source);
    let o = Command::new(env!("CARGO_BIN_EXE_ldh"))
        .args(["test", "f.ldh", "--on", "both", "--json"])
        .current_dir(&dir)
        .env("LDH_GBCLI", &bin)
        .output()
        .unwrap();
    let out = format!(
        "{}{}",
        String::from_utf8_lossy(&o.stdout),
        String::from_utf8_lossy(&o.stderr)
    );
    Some((o.status.code(), out))
}

/// Every test passes on both sides.
fn agrees(name: &str, font: &str, source: &str) {
    let Some((code, out)) = both(name, font, source) else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    assert_eq!(code, Some(0), "{out}");
    let v: serde_json::Value =
        serde_json::from_str(out.trim()).unwrap_or_else(|e| panic!("{e}: {out}"));
    let tests = v["result"]["tests"].as_array().unwrap();
    assert!(!tests.is_empty(), "{v}");
    for t in tests {
        assert_eq!(t["status"], "pass", "{v}");
        assert_eq!(t["rom"]["status"], "pass", "{v}");
    }
}

/// A screen after each of `n` ticks, then `tail`.
fn screens(n: u32, tail: &str) -> String {
    let mut s = String::new();
    for i in 0..n {
        s.push_str(&format!("  tick 1\n  screen \"s{i}.png\"\n"));
    }
    s.push_str(tail);
    s
}

fn game(body: &str, test: &str) -> String {
    format!(
        "game F {{ target: dmg, edition: 1 }}
font talk variable from \"assets/fonts/talk.yaff\"
var done: u8 = 0
{body}
start S
test T \"rv208\" {{
{test}}}
"
    )
}

fn box_say(text: &str, speed: &str, rows: u8, at: u8) -> String {
    format!(
        "scene S {{
  messages rows {rows} at row {at} font talk
  await say \"{text}\"{speed}
  done = 1
  loop {{ yield }}
}}"
    )
}

/// 144 px, every width at every pen offset mod 8 that the sums reach.
const EXACT_LINE: &str = "abcdefghhgfedcbaabcdefghhgfedcba";

/// A line of exactly 144 px of glyphs straddling tiles at many offsets,
/// typed a letter a tick, screen by screen; then ▼ and A.
#[test]
fn rv208_an_exact_line_at_speed_1_agrees_screen_by_screen() {
    let test = screens(36, "  press a\n  tick 1\n  tick 1\n  expect done == 1\n");
    agrees(
        "exact1",
        &ragged(true),
        &game(&box_say(EXACT_LINE, " speed 1", 2, 16), &test),
    );
}

/// The same at `max`, in a box of 3 rows, a word one glyph wider than the
/// line breaking at 144 px, the rest on the next row.
#[test]
fn rv208_a_word_wider_than_the_line_at_max_agrees() {
    let text = format!("{EXACT_LINE}a {EXACT_LINE}");
    let test = screens(6, "  press a\n  tick 1\n  tick 1\n  expect done == 1\n");
    agrees(
        "wide",
        &ragged(true),
        &game(&box_say(&text, " speed max", 3, 15), &test),
    );
}

/// Says in a font without ▼, empty or ending in spaces, at every speed:
/// each waits, and A ends it, on both (Revision 1155). A glyph the font
/// lacks other than the space is D-FONT-MISSING-GLYPH now, so rv203's
/// `XYZ` cases no longer check.
#[test]
fn rv208_says_that_queue_nothing_end_on_a_on_both() {
    let cases = [
        ("", ""),
        ("", " speed 3"),
        ("", " speed max"),
        ("   ", " speed max"),
        ("ab  ", " speed 1"),
        ("a   ", " speed 3"),
        ("a b c", ""),
    ];
    for (i, (text, speed)) in cases.iter().enumerate() {
        let test = screens(
            12,
            "  expect done == 0\n  press a\n  tick 1\n  tick 1\n  expect done == 1\n",
        );
        agrees(
            &format!("nothing{i}"),
            &ragged(false),
            &game(&box_say(text, speed, 2, 16), &test),
        );
    }
}

/// `max` takes what each tick leaves, several pages of a 3-row box in
/// ragged glyphs, A pressed now and then: the trace agrees tick by tick.
#[test]
fn rv208_pages_at_max_and_at_speed_agree_over_many_ticks() {
    let long = "abc defgh hgf edcba abcdefgh hgfedcba aceg bdfh ".repeat(2);
    for (i, speed) in [" speed max", " speed 1", ""].iter().enumerate() {
        let body = format!(
            "scene S {{
  messages rows 3 at row 15 font talk
  loop {{
    await say \"{long}\"{speed}
    await say \"hhhhhhhh hhhhhhhh hhhhhhhh\"{speed}
  }}
}}"
        );
        let mut test = String::new();
        for k in 0..12 {
            test.push_str(&format!(
                "  tick 12\n  screen \"p{k}.png\"\n  press a\n  tick 1\n  screen \"q{k}.png\"\n"
            ));
        }
        agrees(&format!("pages{i}"), &ragged(true), &game(&body, &test));
    }
}

/// rv203's torn group: a say behind an `allow tear` backlog, screen by
/// screen, for backlogs that stop the drain between a tile and its map
/// write (Revision 1156).
#[test]
fn rv208_a_torn_say_group_agrees_on_both() {
    let a = "A".repeat(128);
    for m in (60..=110).step_by(10) {
        let b = "B".repeat(m);
        let body = format!(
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
}}"
        );
        let test =
            "  tick 1\n  screen \"t0.png\"\n  tick 1\n  screen \"t1.png\"\n  press a\n  tick 1\n"
                .to_string()
                + &screens(8, "");
        agrees(&format!("torn{m}"), &ragged(true), &game(&body, &test));
    }
}

/// Two says typing into the box at once, the scene's and an actor's, at a
/// speed and at `max`: the line buffer passes between them.
#[test]
fn rv208_two_variable_says_at_once_agree() {
    for (i, speed) in [" speed 1", " speed 3", " speed max"].iter().enumerate() {
        let body = format!(
            "var b: u8 = 0
actor Talker 8x8 {{
  await say \"hgfedcba abcdefgh HIH\"{speed}
  b = 1
  loop {{ yield }}
}}
scene S {{
  messages rows 2 at row 16 font talk
  spawn Talker(pos: (0, 0))
  await say \"abcdefgh hgfedcba IHI bdf\"{speed}
  done = 1
  loop {{ yield }}
}}"
        );
        let test = screens(40, "  press a\n  tick 1\n") + &screens(10, "");
        agrees(&format!("two{i}"), &ragged(true), &game(&body, &test));
    }
}

/// A say whose text is picked by a variable index (the Japanese/English
/// game's `LINES[lang]`), in a variable font. Red: the lowering refuses it
/// ("a say, dialog or menu text that is not a literal (a stored text)"),
/// since picked_waits.rs ▸ picker picks a dialog's and a menu's texts but
/// not a say's, and a say in a variable font has no stored path; the same
/// text as `await dialog` passes (below).
#[test]
fn rv208_a_picked_say_in_a_variable_font_agrees() {
    let body = "let LINES = [\"abc defgh\", \"hgf edcba HI\"]
var lang: u8 = 1
scene S {
  messages rows 2 at row 16 font talk
  await say LINES[lang] speed 1
  done = 1
  loop { yield }
}";
    let test = screens(20, "  press a\n  tick 1\n  tick 1\n  expect done == 1\n");
    agrees("picked", &ragged(true), &game(body, &test));
}

/// A dialog with no choice whose text is picked, as the say's.
#[test]
fn rv208_a_picked_dialog_without_choice_in_a_variable_font_agrees() {
    let body = "let LINES = [\"abc defgh\", \"hgf edcba HI\"]
var lang: u8 = 1
scene S {
  messages rows 2 at row 16 font talk
  await dialog LINES[lang]
  done = 1
  loop { yield }
}";
    let test = screens(30, "  press a\n  tick 1\n  tick 1\n  expect done == 1\n");
    agrees("pickeddlg", &ragged(true), &game(body, &test));
}

/// A say beginning later than the display-off tick, then a second page
/// typed into tiles the first used, at speed 2 with A rushing at once.
#[test]
fn rv208_an_a_rush_on_the_first_letter_agrees() {
    let text = "abcdefgh ".repeat(12);
    let body = format!(
        "scene S {{
  messages rows 2 at row 16 font talk
  wait 3
  await say \"{text}\" speed 2
  done = 1
  loop {{ yield }}
}}"
    );
    let mut test = String::from("  tick 3\n  screen \"w.png\"\n  tick 1\n  press a\n");
    for k in 0..4 {
        test.push_str(&screens(
            6,
            &format!("  press a\n  tick 1\n  screen \"r{k}.png\"\n"),
        ));
    }
    agrees("rush", &ragged(true), &game(&body, &test));
}

/// One scene's box in the game font, another's in the variable font; the
/// fixed box's say then the variable one's after a `goto`.
#[test]
fn rv208_a_fixed_and_a_variable_box_agree() {
    let body = "scene A {
  messages rows 2 at row 16
  await say \"FIXED BOX\" speed max
  goto S
}
scene S {
  messages rows 2 at row 16 font talk
  await say \"abc defgh HI\" speed max
  done = 1
  loop { yield }
}";
    let src = game(body, "").replace("start S", "start A");
    let test = screens(4, "  press a\n  tick 1\n")
        + &screens(6, "  press a\n  tick 1\n  tick 1\n  expect done == 1\n");
    let src = src.replace(
        "test T \"rv208\" {\n}",
        &format!("test T \"rv208\" {{\n{test}}}"),
    );
    agrees("mixed", &ragged(true), &src);
}

/// A box of 4 rows after many game-font glyphs: the owned tiles end near
/// tile 255.
#[test]
fn rv208_owned_tiles_near_255_agree() {
    // The game font's printable ASCII: 95 glyphs, so with 4 rows the owned
    // tiles are about 96 + 80.
    let ascii: String = (0x21u8..0x7F)
        .map(char::from)
        .filter(|c| !matches!(c, '"' | '\\' | '{' | '}'))
        .collect();
    let body = format!(
        "scene S {{
  messages rows 4 at row 14 font talk
  text \"{ascii}\" at (0, 0) on bg
  await say \"abcdefgh hgfedcba abcdefgh hgfedcba abcdefgh hgfedcba abcdefgh hgfedcba abcd\" speed max
  done = 1
  loop {{ yield }}
}}"
    );
    let test = screens(4, "  press a\n  tick 1\n  tick 1\n  expect done == 1\n");
    agrees("near255", &ragged(true), &game(&body, &test));
}

/// A picked say whose index takes several values of its array in turn, and
/// the same array in two says of one scene.
#[test]
fn rv208_picked_says_agree_at_each_value_and_twice() {
    let body = "let LINES = [\"abc defgh\", \"hgf edcba HI\", \"aaa bbb ccc ddd\"]
var lang: u8 = 0
scene S {
  messages rows 2 at row 16 font talk
  await say LINES[lang] speed 1
  lang = 2
  await say LINES[lang] speed 1
  done = 1
  loop { yield }
}";
    let test = screens(
        30,
        "  press a\n  tick 1\n  tick 1\n  tick 20\n  press a\n  tick 1\n  tick 1\n  expect done == 1\n",
    );
    agrees("pickedtwice", &ragged(true), &game(body, &test));
}

/// A picked say of a field of a `let` array of records, as a dialog's.
#[test]
fn rv208_a_picked_say_of_a_record_field_agrees() {
    let body = "record Line { en: text, fr: text }
let LINES: Line[2] = [Line(en: \"abc\", fr: \"hgf\"), Line(en: \"edcba\", fr: \"H I\")]
var n: u8 = 1
scene S {
  messages rows 2 at row 16 font talk
  await say LINES[n].fr speed 1
  done = 1
  loop { yield }
}";
    let test = screens(12, "  press a\n  tick 1\n  tick 1\n  expect done == 1\n");
    agrees("pickedfield", &ragged(true), &game(body, &test));
}

/// More than 16 values stay refused by name, in a variable box as before.
#[test]
fn rv208_a_say_picked_from_17_values_is_refused_by_name() {
    let items: Vec<String> = (0..17)
        .map(|i| format!("\"a{}\"", "a".repeat(i % 3)))
        .collect();
    let body = format!(
        "let LINES = [{}]
var lang: u8 = 1
scene S {{
  messages rows 2 at row 16 font talk
  await say LINES[lang]
  done = 1
  loop {{ yield }}
}}",
        items.join(", ")
    );
    let Some((code, out)) = both("picked17", &ragged(true), &game(&body, "  tick 1\n")) else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    assert_ne!(code, Some(0), "{out}");
    assert!(out.contains("not a literal"), "{out}");
}

/// A glyph wider than 8 px that a say types is refused by name before the lowering
/// (gbcli's conversion), so the ROM's clamp to 8 px is never reached.
#[test]
fn rv208_a_glyph_wider_than_8_px_in_a_say_is_refused_by_name() {
    let mut font = String::from("name: talk\n");
    for (c, w) in [('a', 9usize), ('b', 3)] {
        font.push_str(&format!("\n'{c}':\n"));
        for _ in 0..8 {
            font.push_str(&format!("    {}\n", "@".repeat(w)));
        }
    }
    let body = box_say("ab", "", 2, 16);
    let Some((code, out)) = both("wide9", &font, &game(&body, "  tick 1\n")) else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    assert_ne!(code, Some(0), "{out}");
    assert!(out.contains("9 pixels wide"), "{out}");
}
