//! Review rv209's probes of f796f401 (textvar.asm's per-offset drawers and
//! direct tile records) and 991814e2 (a picked say in a variable-font
//! box). Each runs `ldh` on a game folder holding a font.

use std::path::{Path, PathBuf};
use std::process::Command;

use crate::rv102_probes::gbcli;

/// `a` to `h`, 1 to 8 px wide, each row a pattern with ink in its first
/// and last column (rv208's ragged font), with `H`, `I`, a 3 px space and ▼.
pub(crate) fn ragged() -> String {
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
    block("'\u{25BC}'", ".@@@@@@.");
    s
}

fn folder(name: &str, font: &str, source: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("rv209")
        .join(name);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("assets/fonts")).unwrap();
    std::fs::create_dir_all(dir.join(".gbcli")).unwrap();
    std::fs::write(dir.join("assets/fonts/talk.yaff"), font).unwrap();
    std::fs::write(dir.join("f.ldh"), source).unwrap();
    dir
}

/// `ldh <args>` in a folder holding `font` and `source`: exit code, output.
fn ldh(name: &str, font: &str, source: &str, args: &[&str]) -> Option<(Option<i32>, String)> {
    let bin = gbcli()?;
    let dir = folder(name, font, source);
    let o = Command::new(env!("CARGO_BIN_EXE_ldh"))
        .args(args)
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
pub(crate) fn agrees(name: &str, font: &str, source: &str) {
    let Some((code, out)) = ldh(
        name,
        font,
        source,
        &["test", "f.ldh", "--on", "both", "--json"],
    ) else {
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

pub(crate) fn game(body: &str, test: &str) -> String {
    format!(
        "game F {{ target: dmg, edition: 1 }}
font talk variable from \"assets/fonts/talk.yaff\"
var done: u8 = 0
{body}
start S
test T \"rv209\" {{
{test}}}
"
    )
}

/// A screen after each of `n` ticks.
pub(crate) fn screens(tag: &str, n: u32) -> String {
    (0..n)
        .map(|i| format!("  tick 1\n  screen \"{tag}{i}.png\"\n"))
        .collect()
}

/// For each width 1 to 8, a text whose glyph of that width is drawn at
/// each pen offset 0 to 7 in its tile, `a` (1 px) moving the pen between.
fn every_offset() -> Vec<String> {
    (1..=8u32)
        .map(|w| {
            let glyph = char::from(b'a' + (w - 1) as u8);
            let (mut s, mut used) = (String::new(), 0u32);
            for k in 0..8 {
                while used % 8 != k {
                    s.push('a');
                    used += 1;
                }
                s.push(glyph);
                used += w;
            }
            assert!(used <= 144, "{s} fits one line");
            s
        })
        .collect()
}

/// The 64 widths and pen offsets, one say a width, at `speed`, each screen
/// compared on both sides tick by tick.
fn every_width_at_every_offset(name: &str, speed: &str, ticks: u32) {
    let texts = every_offset();
    let says: String = texts
        .iter()
        .map(|t| format!("  await say \"{t}\"{speed}\n"))
        .collect();
    let body = format!(
        "scene S {{
  messages rows 2 at row 16 font talk
{says}  done = 1
  loop {{ yield }}
}}"
    );
    let mut test = String::new();
    for i in 0..texts.len() {
        test.push_str(&screens(&format!("w{i}t"), ticks));
        test.push_str("  press a\n  tick 1\n  tick 1\n");
    }
    test.push_str("  expect done == 1\n");
    agrees(name, &ragged(), &game(&body, &test));
}

#[test]
fn rv209_every_width_at_every_pen_offset_agrees_at_max() {
    every_width_at_every_offset("offsets_max", " speed max", 6);
}

#[test]
#[ignore = "pre-release: about 2.2 s; rv209_every_width_at_every_pen_offset_agrees_at_max stays warm, and rv208_pages_at_max_and_at_speed_agree_over_many_ticks covers the slow path's paging"]
fn prerelease_rv209_every_width_at_every_pen_offset_agrees_at_speed_1() {
    every_width_at_every_offset("offsets_1", " speed 1", 60);
}

/// A 4-row box typed at the display-off first tick behind a torn backlog
/// of bg text: the 1,024-byte ring fills mid-line, so QReserve flushes
/// (FlushPending) inside VtTile, which keeps writing its record after.
#[test]
fn rv209_a_full_ring_inside_vttile_agrees() {
    let line = "abcdefgh hgfedcba abcdefgh hgfedcba ";
    let text = line.repeat(3).trim_end().to_string();
    for (i, tear) in [false, true].iter().enumerate() {
        let say = format!("    await say \"{text}\" speed max\n");
        let inner = format!(
            "    text \"{}\" at (0, 0) on bg\n    text \"{}\" at (0, 4) on bg\n{say}",
            "A".repeat(96),
            "B".repeat(96)
        );
        let block = if *tear {
            format!("  allow tear {{\n{inner}  }}\n")
        } else {
            inner
        };
        let body = format!(
            "scene S {{
  messages rows 4 at row 14 font talk
{block}  done = 1
  loop {{ yield }}
}}"
        );
        let test = screens("f", 6) + "  press a\n  tick 1\n  tick 1\n  expect done == 1\n";
        agrees(&format!("full{i}"), &ragged(), &game(&body, &test));
    }
}

/// A picked say whose values wrap to one line, three pages and nothing, the
/// index cycled out of order by a loop, at a speed: each value agrees.
#[test]
fn rv209_a_picked_say_of_different_page_counts_agrees_at_each_value() {
    let long = "abcdefgh hgfedcba ".repeat(6);
    let body = format!(
        "let LINES = [\"abc\", \"{long}\", \"\", \"HI HI\"]
let ORDER = [1, 0, 3, 2, 1]
var lang: u8 = 0
var n: u8 = 0
scene S {{
  messages rows 2 at row 16 font talk
  loop {{
    lang = ORDER[n]
    await say LINES[lang] speed 2
    n = n + 1
    if n == 5 {{ done = 1 }}
    if n == 5 {{ n = 0 }}
  }}
}}"
    );
    let mut test = String::new();
    for k in 0..12 {
        test.push_str(&screens(&format!("p{k}t"), 8));
        test.push_str("  press a\n  tick 1\n  tick 1\n");
    }
    agrees("pickpages", &ragged(), &game(&body, &test));
}

/// The same picked say in a box of the built-in fixed font keeps its
/// stored-text path and agrees.
#[test]
fn rv209_a_picked_say_in_a_fixed_font_box_agrees() {
    let body = "let LINES = [\"ABC\", \"HELLO THERE FRIEND OF MINE HOW ARE YOU TODAY\", \"\"]
var lang: u8 = 0
scene S {
  messages rows 2 at row 16
  loop {
    await say LINES[lang] speed 1
    lang = lang + 1
    if lang == 3 { lang = 0 }
    done = done + 1
  }
}";
    let mut test = String::new();
    for k in 0..6 {
        test.push_str(&screens(&format!("x{k}t"), 30));
        test.push_str("  press a\n  tick 1\n  tick 1\n");
    }
    agrees("pickfixed", &ragged(), &game(body, &test));
}

/// A picked say in an actor's script, by the actor's own field, typing
/// while the scene's literal say does: the line buffer passes between a
/// picked site and a plain one.
#[test]
fn rv209_a_picked_say_in_an_actor_beside_a_scene_say_agrees() {
    for (i, speed) in [" speed 1", " speed max"].iter().enumerate() {
        let body = format!(
            "let LINES = [\"hgfedcba abc\", \"abcdefgh hgfedcba HIH dcb\"]
actor Talker 8x8 {{
  var which: u8 = 0
  which = 1
  await say LINES[which]{speed}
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
        let test = screens("a", 40) + "  press a\n  tick 1\n" + &screens("b", 30);
        agrees(&format!("pickactor{i}"), &ragged(), &game(&body, &test));
    }
}

/// A picked say whose index is past its array: what each side does.
#[test]
fn rv209_a_picked_say_out_of_range_reports_the_same_on_both() {
    let body = "let LINES = [\"abc\", \"hgf\"]
var lang: u8 = 5
scene S {
  messages rows 2 at row 16 font talk
  await say LINES[lang] speed 1
  done = 1
  loop { yield }
}";
    let test = screens("o", 6) + "  press a\n  tick 1\n  tick 1\n  expect done == 1\n";
    let Some((code, out)) = ldh(
        "pickrange",
        &ragged(),
        &game(body, &test),
        &["test", "f.ldh", "--on", "both", "--json"],
    ) else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    eprintln!("exit {code:?}: {out}");
    let v: serde_json::Value =
        serde_json::from_str(out.trim()).unwrap_or_else(|e| panic!("{e}: {out}"));
    let t = &v["result"]["tests"][0];
    // The interpreter stops at the index check; the ROM must not pass a
    // test the interpreter fails.
    assert_ne!(t["status"], "pass", "{v}");
    assert_ne!(t["rom"]["status"], "pass", "{v}");
}

/// A 1 and 2 px font at `max`: about 8 tiles' share a tick is up to 60
/// letters. Red at f796f401 (~860 M a letter): worst tick 20,742 M
/// (118.1%), 36 of 99 ticks over; leaf K7Vfhz's VtRun (06 Revision 1230)
/// brought it to 13,181 (75.1%).
#[test]
fn rv209_a_one_pixel_font_at_max_fits_the_frame() {
    fits_the_frame("narrow", &vec!["abababab"; 14].join(" "), 10);
}

/// Leaf K7Vfhz: the narrowest font, every letter 1 px (`a`), about 64
/// letters a tick at `max`. Red at f796f401: worst tick 31,689 M (180.5%),
/// 27 of 99 over.
#[test]
fn a_font_of_one_pixel_letters_at_max_fits_the_frame() {
    fits_the_frame("ones", &vec!["a".repeat(20); 6].join(" "), 10);
}

/// A box typing `text` at `max` in a loop, paged by A every `every` ticks,
/// for 100 ticks under `ldh measure`: no tick overruns the frame. The worst
/// tick, per mille of the frame (None without gbcli).
pub(crate) fn fits_the_frame(name: &str, text: &str, every: u32) -> Option<u64> {
    let body = format!(
        "scene S {{
  messages rows 2 at row 16 font talk
  loop {{
    await say \"{text}\" speed max
  }}
}}"
    );
    let src = format!(
        "game F {{ target: dmg, edition: 1 }}
font talk variable from \"assets/fonts/talk.yaff\"
{body}
start S
"
    );
    let keys: Vec<String> = (1..10)
        .flat_map(|i| [format!("A@{}", every * i), format!("-A@{}", every * i + 1)])
        .collect();
    let keys = keys.join(" ");
    let Some((code, out)) = ldh(
        name,
        &ragged(),
        &src,
        &[
            "measure",
            "f.ldh",
            "--logic-ticks",
            "100",
            "--json",
            "--keys",
            &keys,
        ],
    ) else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return None;
    };
    assert_eq!(code, Some(0), "{out}");
    let v: serde_json::Value = serde_json::from_str(out.trim()).unwrap_or_else(|e| {
        let first = out.lines().next().unwrap_or("");
        serde_json::from_str(first).unwrap_or_else(|_| panic!("{e}: {out}"))
    });
    let scene = &v["result"]["scenes"][0];
    eprintln!(
        "{name}: worst {} overran {}",
        scene["worst"], scene["overran"]
    );
    assert_eq!(scene["overran"], 0, "{name}: {v}");
    scene["worst"]["per_mille"].as_u64()
}
