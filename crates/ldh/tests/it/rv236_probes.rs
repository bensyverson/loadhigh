//! Review rv236's probes of the shade listing and the pin-merge warning
//! (commits e50453a9 and bf318257; leaf qPlfpc).
//!
//! The listing promises that a row is a color a `shade` pin can move in
//! the ROM, and that pasting the line back leaves the ROM as it was (the
//! shade table ▸ 4). The merge warning promises the other way: two
//! entries whose built shades agree, where the checker can know both,
//! warn; and a warned pair's built shades agree (08 Revision 1376).

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use ldh_diag::Code;
use ldh_ir::ast::PaletteColor;

use crate::rv102_probes::gbcli;

fn scratch(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("rv236")
        .join(name);
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

/// The ldh binary, handed the gbcli this test found (rv227's reading).
fn ldh(args: &[&str]) -> Output {
    let gbcli = gbcli().map(|p| p.display().to_string()).unwrap_or_default();
    Command::new(env!("CARGO_BIN_EXE_ldh"))
        .args(args)
        .env("LDH_GBCLI", gbcli)
        .output()
        .expect("runs ldh")
}

/// A background of four bright colors, none of the four DMG grays: the
/// stretched rule, so no hex entry's shade is a gray's by accident.
fn bright() -> String {
    let mut rows = String::new();
    for y in 0..144 {
        for x in 0..160 {
            rows.push(
                "..112233"[((x / 8) + (y / 8)) % 8..][..1]
                    .chars()
                    .next()
                    .unwrap(),
            );
        }
        rows.push('\n');
    }
    format!(
        "format gbcli-pixels 1\nsize 160 144\ncolor . #eeeeee\ncolor 1 #dddddd\ncolor 2 #cccccc\ncolor 3 #bbbbbb\nrows 0 0\n{rows}"
    )
}

/// Write `src` as the game in `dir`, with `pixels` as its `pic.pixels`,
/// and return its path.
fn game(dir: &Path, name: &str, src: &str, pixels: &str) -> PathBuf {
    fs::create_dir_all(dir).unwrap();
    fs::write(dir.join("pic.pixels"), pixels).unwrap();
    let path = dir.join(name);
    fs::write(&path, src).unwrap();
    path
}

fn build(path: &Path, rom: &Path) -> String {
    let out = ldh(&[
        "build",
        &path.display().to_string(),
        "--out",
        &rom.display().to_string(),
    ]);
    let stdout = String::from_utf8_lossy(&out.stdout).into_owned();
    assert!(
        out.status.success(),
        "{stdout}\n{}",
        String::from_utf8_lossy(&out.stderr)
    );
    stdout
}

/// The `shade …` lines of a build's text, as lines to paste back.
fn listed(text: &str) -> Vec<String> {
    text.lines()
        .filter(|l| l.trim_start().starts_with("shade "))
        .map(|l| l.trim().to_owned())
        .collect()
}

/// The `color` of each `shades` row of a `--json` build.
fn json_colors(path: &Path, rom: &Path) -> Vec<String> {
    let out = ldh(&[
        "build",
        &path.display().to_string(),
        "--out",
        &rom.display().to_string(),
        "--json",
    ]);
    let stdout = String::from_utf8_lossy(&out.stdout).into_owned();
    assert!(
        out.status.success(),
        "{stdout}\n{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let v: serde_json::Value = serde_json::from_str(stdout.trim()).expect("json");
    v["result"]["shades"]
        .as_array()
        .expect("shades")
        .iter()
        .map(|r| r["color"].as_str().expect("color").to_owned())
        .collect()
}

/// A game declaring `palette hexed` of one hex entry and the grays, and a
/// used palette it sets, with `bg.pal = hexed` in its scene when `set` is
/// true: the unused case is a program that declares a palette it never
/// applies, beside one it does.
fn hexed(set: bool, pins: &str) -> String {
    let pal = if set { "  bg.pal = hexed\n" } else { "" };
    format!(
        "game G {{ target: dmg, edition: 1 }}
{pins}palette hexed (white, #ff8800, darkgray, black)
palette used (white, lightgray, darkgray, black)
picture pic 160x144 from \"pic.pixels\"
scene S {{
  bg.pal = used
{pal}  wait 1
}}
start S
"
    )
}

/// The color `ldh build` prints for the palette's hex entry.
fn hexed_color() -> String {
    ldh_assets::color_hex(gbcli_protocol::Rgb555::from_rgb888(0xff, 0x88, 0x00))
}

/// Pasting every line `ldh build` lists for a palette **set with
/// `bg.pal`** leaves the ROM byte-identical: the listing is advice an
/// author acts on, so its shade must be the byte's.
#[test]
fn rv236_a_used_palettes_hex_listing_round_trips() {
    if gbcli().is_none() {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    }
    let dir = scratch("round-trip-used");
    let plain = game(&dir, "plain.ldh", &hexed(true, ""), &bright());
    let text = build(&plain, &dir.join("plain.gb"));
    let lines = listed(&text);
    assert!(
        lines.iter().any(|l| l.contains(&hexed_color())),
        "the used palette's hex entry is listed: {text}"
    );
    let pin_lines: String = lines.iter().map(|l| format!("{l}\n")).collect();
    let pinned_src = format!("{pin_lines}{}", hexed(true, ""));
    let pinned = game(&dir, "pinned.ldh", &pinned_src, &bright());
    let after = build(&pinned, &dir.join("pinned.gb"));
    assert!(
        !after.contains("shades chosen automatically"),
        "the pasted lines leave nothing guessed: {after}"
    );
    assert_eq!(
        fs::read(dir.join("plain.gb")).unwrap(),
        fs::read(dir.join("pinned.gb")).unwrap(),
        "a listed line pasted back moves no ROM byte"
    );
}

/// The control for the probe below: a pin whose shade is not the rule's
/// answer moves the ROM when the palette is set with `bg.pal`.
#[test]
fn rv236_a_used_palettes_hex_entry_pin_moves_the_rom() {
    if gbcli().is_none() {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    }
    let dir = scratch("used-moves");
    let plain = game(&dir, "plain.ldh", &hexed(true, ""), &bright());
    build(&plain, &dir.join("plain.gb"));
    let pin = format!("shade {} lightgray\n", hexed_color());
    let pinned = game(&dir, "pinned.ldh", &hexed(true, &pin), &bright());
    build(&pinned, &dir.join("pinned.gb"));
    assert_ne!(
        fs::read(dir.join("plain.gb")).unwrap(),
        fs::read(dir.join("pinned.gb")).unwrap(),
        "a pin of a used palette's hex entry moves the ROM"
    );
}

/// A palette the program declares but never sets with `bg.pal` writes no
/// byte into the ROM (`ldh-lower`'s `bg_pal.rs ▸ palettes` is empty
/// without a write, and a write embeds its own byte), so a pin on its hex
/// entry moves nothing — the listing must not carry it, or it advises the
/// no-op edit the `art` filter was built to avoid (review rv227 F1, F2).
#[test]
fn rv236_an_unused_palettes_hex_entry_is_listed_though_a_pin_moves_nothing() {
    if gbcli().is_none() {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    }
    let dir = scratch("unused");
    let plain = game(&dir, "plain.ldh", &hexed(false, ""), &bright());
    let text = build(&plain, &dir.join("plain.gb"));
    let colors = json_colors(&plain, &dir.join("plain-json.gb"));
    let pin = format!("shade {} lightgray\n", hexed_color());
    let pinned = game(&dir, "pinned.ldh", &hexed(false, &pin), &bright());
    build(&pinned, &dir.join("pinned.gb"));
    assert_eq!(
        fs::read(dir.join("plain.gb")).unwrap(),
        fs::read(dir.join("pinned.gb")).unwrap(),
        "the unused palette's pin moves no ROM byte"
    );
    assert!(
        !colors.iter().any(|c| *c == hexed_color())
            && !listed(&text).iter().any(|l| l.contains(&hexed_color())),
        "the listing and the json carry only a color a pin can move in the ROM \
         (the pin leaves the ROM byte-identical): json {colors:?}, text {text}"
    );
}

/// A background in `#ffffff` and `#c0c0c0` alone: two colors no known
/// palette holds, so gbcli's stretched rule runs (rv227's fixture).
fn two_color() -> String {
    let rows: String = (0..8).map(|_| "11222222\n").collect();
    format!("format gbcli-pixels 1\nsize 8 8\ncolor 1 #ffffff\ncolor 2 #c0c0c0\nrows 0 0\n{rows}")
}

/// rv227 F1's guarantee, through the new hex path: with every art color
/// pinned the text listing is quiet, and a palette the program declares
/// but never applies must not break it — its hex entry's guess moves no
/// byte of the ROM.
#[test]
fn rv236_an_unused_palettes_hex_entry_keeps_the_listing_loud_when_every_art_color_is_pinned() {
    if gbcli().is_none() {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    }
    let dir = scratch("pinned-quiet");
    let src = |spare: bool| {
        let spare = if spare {
            "palette spare (white, #ff8800, darkgray, black)\n"
        } else {
            ""
        };
        format!(
            "game G {{ target: dmg, edition: 1 }}
shade #ffffff white
shade #c0c0c0 darkgray
palette normal (white, lightgray, darkgray, black)
{spare}picture pic 8x8 from \"pic.pixels\"
scene S {{
  bg.pal = normal
  wait 1
}}
start S
"
        )
    };
    let control = game(&dir, "control.ldh", &src(false), &two_color());
    let quiet = build(&control, &dir.join("control.gb"));
    assert!(
        !quiet.contains("shades chosen automatically"),
        "the control pins every art color and lists nothing: {quiet}"
    );
    let spare = game(&dir, "spare.ldh", &src(true), &two_color());
    let loud = build(&spare, &dir.join("spare.gb"));
    assert!(
        !loud.contains("shades chosen automatically"),
        "an unapplied palette's hex entry keeps the listing quiet: {loud}"
    );
}

// ---- the listing against the built byte, a gray spelling included ----------

/// The color `ldh build` prints for the gray spelling `#aaaaaa`.
fn aaaa_color() -> String {
    ldh_assets::color_hex(gbcli_protocol::Rgb555::from_rgb888(0xaa, 0xaa, 0xaa))
}

/// A palette holding both `lightgray` and its hex spelling: the gray
/// builds shade 1 whatever the rule, the spelling its color's answer (3
/// under the bright stretch). The listing's row for the spelling must be
/// that answer, and pasting it must keep the byte.
#[test]
fn rv236_a_gray_spellings_row_is_its_hex_entrys_byte() {
    if gbcli().is_none() {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    }
    let (entries, _) = built(
        "gray-spelling-byte",
        ["lightgray", "#aaaaaa", "#ff8800", "black"],
        &[],
    );
    assert_eq!(
        entries,
        [1, 3, 3, 3],
        "the spelling's byte is its color's answer, not the gray's"
    );
    let dir = scratch("gray-spelling");
    let src = |pins: &str| {
        format!(
            "game G {{ target: dmg, edition: 1 }}
{pins}palette p (lightgray, #aaaaaa, #ff8800, black)
picture pic 160x144 from \"pic.pixels\"
scene S {{
  bg.pal = p
  wait 1
}}
start S
"
        )
    };
    let plain = game(&dir, "plain.ldh", &src(""), &bright());
    let text = build(&plain, &dir.join("plain.gb"));
    let row = format!("shade {} black", aaaa_color());
    assert!(
        listed(&text).iter().any(|l| l.starts_with(&row)),
        "the spelling's row is its hex entry's byte ({row}): {text}"
    );
    let pin_lines: String = listed(&text).iter().map(|l| format!("{l}\n")).collect();
    let pinned = game(
        &dir,
        "pinned.ldh",
        &format!("{pin_lines}{}", src("")),
        &bright(),
    );
    build(&pinned, &dir.join("pinned.gb"));
    assert_eq!(
        fs::read(dir.join("plain.gb")).unwrap(),
        fs::read(dir.join("pinned.gb")).unwrap(),
        "a listed line pasted back moves no ROM byte"
    );
}

// ---- the merge warning against the built byte -----------------------------
/// The palette's four entries as the built byte spells them.
fn built(name: &str, entries: [&str; 4], pins: &[(&str, &str)]) -> ([u8; 4], Vec<String>) {
    let dir = scratch(name);
    let pin_lines: String = pins
        .iter()
        .map(|(color, shade)| format!("shade {color} {shade}\n"))
        .collect();
    let src = format!(
        "game G {{ target: dmg, edition: 1 }}
{pin_lines}palette p ({}, {}, {}, {})
picture pic 160x144 from \"pic.pixels\"
scene S {{
  bg.pal = p
  wait 1
}}
start S
",
        entries[0], entries[1], entries[2], entries[3]
    );
    let parses = vec![ldh_syntax::check("g.ldh", &src)];
    let checked = ldh_check::check(&parses);
    let warns: Vec<String> = checked
        .diagnostics
        .iter()
        .filter(|d| d.code == Code::PaletteColorsMerge)
        .map(|d| d.message.clone())
        .collect();
    let typed = checked.runnable().unwrap_or_else(|| {
        panic!(
            "{src}\n{:?}",
            checked
                .diagnostics
                .iter()
                .map(|d| (d.code.name(), d.message.clone()))
                .collect::<Vec<_>>()
        )
    });
    game(&dir, "g.ldh", &src, &bright());
    let plan = ldh_assets::plan(typed, &dir);
    let art = ldh_assets::convert(&gbcli().expect("gbcli"), &plan, &dir.join("work"))
        .expect("gbcli converts");
    let byte = *art.palettes.get("p").expect("the palette's byte");
    let built = std::array::from_fn(|i| (byte >> (2 * i)) & 3);
    (built, warns)
}

/// The two spellings a merge message names.
fn named(message: &str) -> (String, String) {
    let rest = message
        .split_once(": ")
        .unwrap_or_else(|| panic!("no palette name: {message}"))
        .1;
    let (a, rest) = rest
        .split_once(" and ")
        .unwrap_or_else(|| panic!("no two spellings: {message}"));
    let b = rest
        .split_whitespace()
        .next()
        .unwrap_or_else(|| panic!("no second spelling: {message}"));
    (a.to_owned(), b.to_owned())
}

/// Each color pinned by `pins`, by RGB555, with its shade.
fn pin_shades(pins: &[(&str, &str)]) -> std::collections::HashMap<[u8; 3], u8> {
    const GRAYS: [&str; 4] = ldh_ir::ast::GRAY_NAMES;
    pins.iter()
        .map(|(color, shade)| {
            let c = PaletteColor::parse(color).expect("a pin's color");
            let n = GRAYS
                .iter()
                .position(|g| g == shade)
                .unwrap_or_else(|| panic!("{shade} is no gray"));
            (c.rgb555(), n as u8)
        })
        .collect()
}

/// The shade the checker can know for `text` (palette_shape.rs ▸
/// `known_hex`): a gray's, a pin's, or white's or black's fixed end.
fn known(text: &str, pins: &std::collections::HashMap<[u8; 3], u8>) -> Option<u8> {
    match PaletteColor::parse(text).expect("a palette color") {
        PaletteColor::Gray(s) => Some(s),
        c @ PaletteColor::Rgb(_) => {
            let id = c.rgb555();
            pins.get(&id).copied().or_else(|| {
                [0u8, 3]
                    .into_iter()
                    .find(|&g| PaletteColor::Gray(g).rgb555() == id)
            })
        }
    }
}

/// Two entries that must build one shade where the checker can know it:
/// one RGB555, or two known shades that agree.
fn certain(a: &str, b: &str, pins: &std::collections::HashMap<[u8; 3], u8>) -> bool {
    let (ca, cb) = (
        PaletteColor::parse(a).expect("a palette color"),
        PaletteColor::parse(b).expect("a palette color"),
    );
    // Two hex entries of one RGB555 are one color, and a pin moves both or
    // neither; a gray and a hex of its RGB555 are not, since a pin moves
    // the spelling alone.
    if matches!((ca, cb), (PaletteColor::Rgb(_), PaletteColor::Rgb(_)))
        && ca.rgb555() == cb.rgb555()
    {
        return true;
    }
    match (known(a, pins), known(b, pins)) {
        (Some(x), Some(y)) => x == y,
        _ => false,
    }
}

/// Every pair the checker can know must build as it says, every later
/// entry colliding with an earlier one must be warned at, and every
/// warned pair must build as one shade.
#[test]
fn rv236_the_merge_warning_agrees_with_the_built_byte() {
    if gbcli().is_none() {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    }
    type Case = ([&'static str; 4], &'static [(&'static str, &'static str)]);
    let cases: &[Case] = &[
        (["white", "lightgray", "darkgray", "black"], &[]),
        (["white", "#aaaaaa", "darkgray", "black"], &[]),
        (
            ["white", "#aaaaaa", "darkgray", "black"],
            &[("#aaaaaa", "lightgray")],
        ),
        (
            ["#f00", "#0f0", "lightgray", "black"],
            &[("#f00", "white"), ("#0f0", "white")],
        ),
        (
            ["white", "#ffffff", "lightgray", "black"],
            &[("#ffffff", "black")],
        ),
        (
            ["white", "#ffffff", "lightgray", "black"],
            &[("#ffffff", "lightgray")],
        ),
        (
            ["#f00", "#ffffff", "lightgray", "black"],
            &[("#f00", "white")],
        ),
        (["#070707", "black", "lightgray", "white"], &[]),
        (
            ["lightgray", "#aaaaaa", "#ff8800", "black"],
            &[("#aaaaaa", "lightgray")],
        ),
        (
            ["#ff8800", "#00ff00", "lightgray", "black"],
            &[("#ff8800", "white"), ("#00ff00", "darkgray")],
        ),
        (
            ["#ff8800", "#00ff00", "lightgray", "black"],
            &[("#ff8800", "lightgray"), ("#00ff00", "lightgray")],
        ),
        (
            ["#ff8800", "lightgray", "#00ff00", "black"],
            &[("#00ff00", "lightgray")],
        ),
        (
            ["white", "lightgray", "darkgray", "black"],
            &[("#ff8800", "white")],
        ),
        (["#ffffff", "#f8f8f8", "lightgray", "black"], &[]),
        (
            ["#f00", "#000000", "lightgray", "black"],
            &[("#f00", "black")],
        ),
        (
            ["white", "#070707", "lightgray", "black"],
            &[("#070707", "white")],
        ),
        (
            ["lightgray", "#aaaaaa", "white", "black"],
            &[("#ababab", "lightgray")],
        ),
        (
            ["#ff8800", "lightgray", "white", "black"],
            &[("#f80", "lightgray")],
        ),
        (
            ["white", "#ffffff", "lightgray", "black"],
            &[("#ffffff", "darkgray")],
        ),
        (
            ["white", "#ffffff", "darkgray", "black"],
            &[("#ffffff", "darkgray")],
        ),
    ];
    let mut warned_total = 0;
    let mut quiet = 0;
    for (n, (entries, pins)) in cases.iter().enumerate() {
        let (built, warns) = built(&format!("case-{n}"), *entries, pins);
        let pinned = pin_shades(pins);
        warned_total += warns.len();
        quiet += usize::from(warns.is_empty());
        let index = |text: &str| {
            entries
                .iter()
                .position(|e| *e == text)
                .unwrap_or_else(|| panic!("{text} is no entry of {entries:?}"))
        };
        for message in &warns {
            let (a, b) = named(message);
            assert_eq!(
                built[index(&a)],
                built[index(&b)],
                "case {n} {entries:?}: a warning over two distinct bytes: {message}"
            );
        }
        for j in 1..4 {
            let collides = (0..j).any(|i| certain(entries[i], entries[j], &pinned));
            let warned = warns.iter().map(|m| named(m)).any(|(_, b)| b == entries[j]);
            assert_eq!(
                collides,
                warned,
                "case {n} {entries:?}: entry {j} {}: {warns:?}",
                if collides {
                    "must build one shade with an earlier entry, and warn"
                } else {
                    "collides with nothing, and must not warn"
                }
            );
        }
        for i in 0..4 {
            for j in i + 1..4 {
                if let (Some(x), Some(y)) = (known(entries[i], &pinned), known(entries[j], &pinned))
                {
                    assert_eq!(
                        x == y,
                        built[i] == built[j],
                        "case {n} {entries:?}: the checker knows {x} and {y}, the bytes are {} and {}",
                        built[i],
                        built[j]
                    );
                }
            }
        }
    }
    assert!(
        warned_total >= 10 && quiet >= 3,
        "the cases exercise both verdicts: {warned_total} warnings, {quiet} quiet palettes"
    );
}
