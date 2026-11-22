//! Review rv227's probes of the shade table's ldh half (commit b0911701,
//! leaf QYkB7U; project/2026-11-21-dmg-shade-table.md ▸ 3 and 4): the
//! byte each palette is built as, and the listing `ldh build` prints.
//! Review rv232's F2 probes (leaf shade77) follow them: a palette's hex
//! entry keeps its answer in the byte, so the listing and the json carry
//! it.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use gbcli_protocol::{Rgb555, ShadeSource};

use crate::assets_plan::plan_of;
use crate::rv102_probes::gbcli;

fn scratch(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("rv227")
        .join(name);
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn ldh(args: &[&str]) -> Output {
    // The child resolves gbcli by LDH_GBCLI alone, so hand it the same
    // binary this test found (a sibling checkout included), not an empty
    // string that would shadow the one on PATH.
    let gbcli = gbcli().map(|p| p.display().to_string()).unwrap_or_default();
    Command::new(env!("CARGO_BIN_EXE_ldh"))
        .args(args)
        .env("LDH_GBCLI", gbcli)
        .output()
        .expect("runs ldh")
}

/// The pixel text of a background in `#ffffff` and `#c0c0c0` alone: two
/// colors no known palette holds, so gbcli's stretched rule runs white to
/// `#c0c0c0` and every gray but white lies past the dark end
/// (project/2026-11-21-dmg-shade-table.md ▸ the correction).
fn stretched_pixels() -> String {
    let rows: String = (0..8).map(|_| "11222222\n").collect();
    format!("format gbcli-pixels 1\nsize 8 8\ncolor 1 #ffffff\ncolor 2 #c0c0c0\nrows 0 0\n{rows}")
}

/// The pixel text of one 8×8 background in one color.
fn one_color_pixels(hex: &str) -> String {
    let rows: String = (0..8).map(|_| "11111111\n").collect();
    format!("format gbcli-pixels 1\nsize 8 8\ncolor 1 {hex}\nrows 0 0\n{rows}")
}

/// A game under `dir` with its pixel text beside it.
fn game_in(dir: &Path, src: &str) -> PathBuf {
    fs::create_dir_all(dir).unwrap();
    fs::write(dir.join("pic.pixels"), stretched_pixels()).unwrap();
    let path = dir.join("g.ldh");
    fs::write(&path, src).unwrap();
    path
}

fn build_text(dir: &Path, src: &str) -> String {
    let g = game_in(dir, src);
    let rom = dir.join("g.gb").display().to_string();
    let out = ldh(&["build", &g.display().to_string(), "--out", &rom]);
    let stdout = String::from_utf8_lossy(&out.stdout).into_owned();
    assert!(
        out.status.success(),
        "{stdout}\n{}",
        String::from_utf8_lossy(&out.stderr)
    );
    stdout
}

/// `src` converted with `pixels` as the game's `pic.pixels`.
fn convert_pixels(dir: &Path, src: &str, pixels: &str) -> ldh_interp::Art {
    let Some(gbcli) = gbcli() else {
        panic!("no gbcli (set LDH_GBCLI)")
    };
    fs::create_dir_all(dir).unwrap();
    fs::write(dir.join("pic.pixels"), pixels).unwrap();
    let p = plan_of(src, dir.to_str().unwrap());
    ldh_assets::convert(&gbcli, &p, &dir.join("work")).expect("converts")
}

/// `src` converted with the stretched art.
fn converted(dir: &Path, src: &str) -> ldh_interp::Art {
    convert_pixels(dir, src, &stretched_pixels())
}

/// `src`, which declares no image, converted.
fn converted_alone(dir: &Path, src: &str) -> ldh_interp::Art {
    let Some(gbcli) = gbcli() else {
        panic!("no gbcli (set LDH_GBCLI)")
    };
    fs::create_dir_all(dir).unwrap();
    let p = plan_of(src, dir.to_str().unwrap());
    ldh_assets::convert(&gbcli, &p, &dir.join("work")).expect("converts")
}

/// `src` with `shade` lines added after its `game` line.
fn with_pins(src: &str, pins: &[&str]) -> String {
    let mut lines = src.lines();
    let mut out = String::from(lines.next().expect("a game line"));
    out.push('\n');
    for pin in pins {
        out.push_str(pin);
        out.push('\n');
    }
    for line in lines {
        out.push_str(line);
        out.push('\n');
    }
    out
}

/// The `shades` rows of a `--json` build of `src`, with `pixels` as its
/// `pic.pixels`, as (color, shade, rule).
fn json_rows(dir: &Path, src: &str, pixels: &str) -> Vec<(String, String, String)> {
    let g = game_in(dir, src);
    fs::write(dir.join("pic.pixels"), pixels).unwrap();
    let rom = dir.join("j.gb").display().to_string();
    let out = ldh(&["build", &g.display().to_string(), "--out", &rom, "--json"]);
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
        .map(|r| {
            (
                r["color"].as_str().expect("color").to_owned(),
                r["shade"].as_str().expect("shade").to_owned(),
                r["rule"].as_str().expect("rule").to_owned(),
            )
        })
        .collect()
}

const STRETCHED: &str = "game G { target: dmg, edition: 1 }
palette normal (white, lightgray, darkgray, black)
picture pic 8x8 from \"pic.pixels\"
scene S {
  wait 1
}
start S
";

/// F1: the listing must not carry a palette gray. ldh sent the color the
/// gray stands for, so gbcli answered the rule's shade for it — but the
/// byte a palette builds discards that answer (a gray entry is its shade),
/// so a row for it would advise a pin that changes nothing and name a
/// shade the ROM does not draw with that color.
#[test]
fn rv227_f1_a_palette_grays_answer_is_not_listed() {
    let Some(_) = gbcli() else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    let dir = scratch("f1");
    let art = converted(&dir, STRETCHED);
    let byte = *art.palettes.get("normal").expect("normal's byte");
    assert_eq!(byte, 0xE4, "the ruling's identity palette");
    assert_eq!((byte >> 2) & 3, 1, "normal's lightgray entry");
    // gbcli did answer the color ldh sent for that gray; it is no art
    // color, so the listing (and the json) leave its answer out.
    let lightgray = Rgb555::from_rgb888(0xaa, 0xaa, 0xaa);
    assert!(
        art.shades.iter().any(|s| s.color == lightgray),
        "gbcli answers the color ldh sent for lightgray"
    );
    let stdout = build_text(&dir, STRETCHED);
    assert!(
        !stdout.contains("#adadad"),
        "a palette gray's discarded answer is not listed:\n{stdout}"
    );
}

/// F1, the second half: with every art color pinned the text listing is
/// quiet; only a palette gray's discarded answer used to keep it printing.
#[test]
fn rv227_f1_the_listing_is_quiet_where_every_color_is_pinned() {
    let Some(_) = gbcli() else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    let dir = scratch("f1-pinned");
    let pinned = "game G { target: dmg, edition: 1 }
shade #ffffff white
shade #c0c0c0 darkgray
palette normal (white, lightgray, darkgray, black)
picture pic 8x8 from \"pic.pixels\"
scene S {
  wait 1
}
start S
";
    let stdout = build_text(&dir, pinned);
    assert!(
        !stdout.contains("shades chosen automatically"),
        "every art color is pinned, so nothing was guessed:\n{stdout}"
    );
}

/// F2: a game whose palette is grays alone lists nothing guessed: every
/// color ldh sent is a gray entry of a palette, whose byte is its own shade
/// (`byte_of`), so a pin for the color it was sent as changes nothing. A
/// palette **hex** entry is different: its byte keeps the color's answer, so
/// `rv232_a_palette_only_game_lists_its_hex_entries` has it listed.
#[test]
fn rv227_f2_a_palette_only_game_of_grays_lists_nothing() {
    let Some(_) = gbcli() else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    let dir = scratch("f2");
    let src = "game G { target: dmg, edition: 1 }
palette normal (white, lightgray, darkgray, black)
scene S {
  wait 1
}
start S
";
    let path = dir.join("g.ldh");
    fs::write(&path, src).unwrap();
    let rom = dir.join("g.gb").display().to_string();
    let out = ldh(&["build", &path.display().to_string(), "--out", &rom]);
    let stdout = String::from_utf8_lossy(&out.stdout).into_owned();
    assert!(out.status.success(), "{stdout}");
    assert!(
        !stdout.contains("shades chosen automatically"),
        "a game whose palettes are grays alone has no guessed shade to pin:\n{stdout}"
    );
}

/// Review rv232 F2: a palette's hex entry keeps its color's answer in the
/// byte the palette builds (`shade_table.rs ▸ byte_of`), so a `shade` pin
/// moves that byte, though `art` is false for the color. The listing and
/// the json must carry it, or `bg.pal` of a palette of hex colors is
/// guessed silently.
#[test]
fn rv232_a_palette_hex_colors_guess_is_listed() {
    let Some(_) = gbcli() else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    let dir = scratch("f2-hex");
    let src = "game G { target: dmg, edition: 1 }
palette hexed (white, #ff8800, darkgray, black)
picture pic 8x8 from \"pic.pixels\"
scene S {
  bg.pal = hexed
  wait 1
}
start S
";
    let color = ldh_assets::color_hex(Rgb555::from_rgb888(0xff, 0x88, 0x00));
    let answer = Rgb555::from_rgb888(0xff, 0x88, 0x00);
    let entry = |art: &ldh_interp::Art| (art.palettes["hexed"] >> 2) & 3;
    let plain = converted(&dir, src);
    assert_eq!(entry(&plain), 3, "the stretch's answer for the hex entry");
    assert!(
        !plain
            .shades
            .iter()
            .find(|s| s.color == answer)
            .expect("the palette's hex color")
            .art,
        "the hex entry is no art color: the art is #ffffff and #c0c0c0 alone"
    );
    let pinned = converted(
        &scratch("f2-hex-pinned"),
        &with_pins(src, &[&format!("shade {color} lightgray")]),
    );
    assert_eq!(entry(&pinned), 1, "a pin of the hex entry moves its byte");

    let text = build_text(&scratch("f2-hex-text"), src);
    assert!(
        text.contains(&format!("shade {color} black")),
        "the listing names the hex entry's guess {color}:\n{text}"
    );
    let rows = json_rows(&scratch("f2-hex-json"), src, &stretched_pixels());
    assert!(
        rows.iter()
            .any(|(c, shade, rule)| c == &color && shade == "black" && rule == "stretched"),
        "the json carries the hex entry's guess: {rows:?}"
    );
}

/// Review rv232 F2, the other half: a written palette's hex entry is
/// carried under a rule that guessed nothing, and the text block stays
/// quiet — the json carries it whatever the rule, as the art's colors. A
/// palette no `bg.pal` write names has no byte in the ROM, so its entry is
/// not carried (review rv236 F1).
#[test]
fn rv232_a_palette_hex_entry_is_carried_under_a_known_rule() {
    let Some(_) = gbcli() else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    let dir = scratch("f2-known-hex");
    let src = "game G { target: dmg, edition: 1 }
palette hexed (white, #ff8800, darkgray, black)
picture pic 8x8 from \"pic.pixels\"
scene S {
  bg.pal = hexed
  wait 1
}
start S
";
    let color = ldh_assets::color_hex(Rgb555::from_rgb888(0xff, 0x88, 0x00));
    // `#aaaaaa` alone is the known rule: the DMG grays' palette holds it, so
    // the palette's hex entry is decided without a guess.
    let pixels = one_color_pixels("#aaaaaa");
    let path = dir.join("g.ldh");
    fs::write(&path, src).unwrap();
    fs::write(dir.join("pic.pixels"), &pixels).unwrap();
    let rom = dir.join("g.gb").display().to_string();
    let out = ldh(&["build", &path.display().to_string(), "--out", &rom]);
    let text = String::from_utf8_lossy(&out.stdout).into_owned();
    assert!(out.status.success(), "{text}");
    assert!(
        !text.contains("shades chosen automatically"),
        "the known rule guessed nothing, so the listing stays quiet:\n{text}"
    );
    let rows = json_rows(&scratch("f2-known-hex-json"), src, &pixels);
    assert!(
        rows.iter()
            .any(|(c, _, rule)| c == &color && rule == "known"),
        "the json carries the hex entry whatever the rule: {rows:?}"
    );
}

/// Review rv232 F2, with no art at all: the nearest rule decides a
/// palette's hex entry, its byte keeps that answer, and a pin of the
/// listing's own spelling moves the byte — so the build reports it.
#[test]
fn rv232_a_palette_only_game_lists_its_hex_entries() {
    let Some(_) = gbcli() else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    let dir = scratch("f2-only-hex");
    let src = "game G { target: dmg, edition: 1 }
palette hexed (#f00, #ff8800, #0f0, #00f)
scene S {
  bg.pal = hexed
  wait 1
}
start S
";
    let color = ldh_assets::color_hex(Rgb555::from_rgb888(0xff, 0x88, 0x00));
    let entry = |art: &ldh_interp::Art| (art.palettes["hexed"] >> 2) & 3;
    let plain = converted_alone(&dir, src);
    assert_eq!(
        entry(&plain),
        1,
        "the nearest rule's answer for the hex entry"
    );
    let pinned = converted_alone(
        &scratch("f2-only-hex-pinned"),
        &with_pins(src, &[&format!("shade {color} darkgray")]),
    );
    assert_eq!(entry(&pinned), 2, "a pin of the hex entry moves its byte");

    let path = dir.join("g.ldh");
    fs::write(&path, src).unwrap();
    let rom = dir.join("g.gb").display().to_string();
    let out = ldh(&["build", &path.display().to_string(), "--out", &rom]);
    let text = String::from_utf8_lossy(&out.stdout).into_owned();
    assert!(out.status.success(), "{text}");
    assert!(
        text.contains(&format!("shade {color} lightgray")),
        "a palette-only game lists its hex entry's guess {color}:\n{text}"
    );
    let rows = json_rows(&scratch("f2-only-hex-json"), src, &stretched_pixels());
    assert!(
        rows.iter()
            .any(|(c, shade, rule)| c == &color && shade == "lightgray" && rule == "nearest"),
        "the json carries the hex entry's guess: {rows:?}"
    );
}

/// The goal's round trip: every line `ldh build` prints, pasted back as a
/// `shade` pin, leaves every color's shade and every palette's byte as
/// they were, and the next build's listing is quiet.
#[test]
fn rv227_the_listing_round_trips() {
    let Some(_) = gbcli() else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    let dir = scratch("round-trip");
    let before = converted(&dir.join("before"), STRETCHED);
    let text = build_text(&dir.join("first"), STRETCHED);
    let listed: String = text
        .lines()
        .filter(|l| l.trim_start().starts_with("shade "))
        .map(|l| format!("{l}\n"))
        .collect();
    assert!(!listed.is_empty(), "the stretched build lists its guesses");
    let pinned = format!("{listed}{STRETCHED}");
    let after = converted(&dir.join("after"), &pinned);
    for (name, byte) in &before.palettes {
        assert_eq!(after.palettes.get(name), Some(byte), "palette {name}");
    }
    let shades_of = |art: &ldh_interp::Art| {
        let mut v: Vec<(u16, u8)> = art
            .shades
            .iter()
            .map(|s| (s.color.word(), s.shade))
            .collect();
        v.sort();
        v
    };
    assert_eq!(shades_of(&after), shades_of(&before), "a pin moved a shade");
    assert_eq!(
        after
            .shades
            .iter()
            .filter(|s| s.rule == ShadeSource::Pinned)
            .count(),
        listed.lines().count(),
        "every listed line is a pin that reaches gbcli"
    );
    let again = build_text(&dir.join("second"), &pinned);
    assert!(
        !again.contains("shades chosen automatically"),
        "the listing is quiet once every guessed color is pinned:\n{again}"
    );
}

/// A palette's gray entry is its shade whatever the rule, and a pin of
/// the color ldh sends for it moves nothing: the pin is a color, the
/// entry a shade (the shade table ▸ 3).
#[test]
fn rv227_a_gray_entry_ignores_a_pin_of_its_color() {
    let Some(_) = gbcli() else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    let dir = scratch("gray-pin");
    let pinned = "game G { target: dmg, edition: 1 }
shade #aaaaaa black
palette normal (white, lightgray, darkgray, black)
picture pic 8x8 from \"pic.pixels\"
scene S {
  wait 1
}
start S
";
    let art = converted(&dir, pinned);
    assert_eq!(art.palettes.get("normal"), Some(&0xE4));
    // And the art color `#aaaaaa` itself is pinned, the two being
    // different things.
    let aaaa = art
        .shades
        .iter()
        .find(|s| s.color == Rgb555::from_rgb888(0xaa, 0xaa, 0xaa))
        .expect("the palette's lightgray color");
    assert_eq!((aaaa.shade, aaaa.rule), (3, ShadeSource::Pinned));
}

/// A pin's color is the color gbcli counts: `#f80` pins `#ff8800`, so a
/// palette's `#ff8800` entry takes the pin (a pin that silently missed its
/// color would be a silent wrong shade).
#[test]
fn rv227_a_short_pin_pins_its_long_color() {
    let Some(_) = gbcli() else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    let plain = |dir: &str, src: &str| converted(&scratch(dir), src);
    let without = plain(
        "short-none",
        "game G { target: dmg, edition: 1 }
palette p (white, #ff8800, #c0c0c0, black)
picture pic 8x8 from \"pic.pixels\"
scene S {
  wait 1
}
start S
",
    );
    let with = plain(
        "short-pin",
        "game G { target: dmg, edition: 1 }
shade #f80 lightgray
palette p (white, #ff8800, #c0c0c0, black)
picture pic 8x8 from \"pic.pixels\"
scene S {
  wait 1
}
start S
",
    );
    let entry = |art: &ldh_interp::Art| (art.palettes["p"] >> 2) & 3;
    assert_eq!(entry(&without), 3, "the stretch's answer for #ff8800");
    assert_eq!(entry(&with), 1, "`shade #f80` must pin `#ff8800`");
    assert!(
        with.shades
            .iter()
            .any(|s| s.color == Rgb555::from_rgb888(0xff, 0x88, 0x00)
                && s.rule == ShadeSource::Pinned),
        "the answered color is the pin's"
    );
}

/// A pin is its color's shade under every rule gbcli may choose, not only
/// the stretched one: whichever answer its color had, the pinned shade is
/// the byte's.
#[test]
fn rv227_a_pin_wins_under_every_rule() {
    let Some(_) = gbcli() else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    // (art, the rule it makes gbcli choose)
    let art = [
        ("#ffffff, #c0c0c0 outside every known palette", "stretched"),
        ("#c0c0c0 alone, one lightness", "nearest"),
        ("#aaaaaa alone, the DMG grays' known palette", "known"),
    ];
    let mut pixels = std::collections::BTreeMap::new();
    pixels.insert("stretched", stretched_pixels());
    pixels.insert("nearest", one_color_pixels("#c0c0c0"));
    pixels.insert("known", one_color_pixels("#aaaaaa"));
    let game = |pin: Option<&str>| {
        format!(
            "game G {{ target: dmg, edition: 1 }}
{etc}palette p (#f00, #ff8800, #0f0, #00f)
picture pic 8x8 from \"pic.pixels\"
scene S {{
  wait 1
}}
start S
",
            etc = pin.map(|p| format!("{p}\n")).unwrap_or_default()
        )
    };
    for (_, rule) in art {
        let plain = convert_pixels(
            &scratch(&format!("rule-{rule}")),
            &game(None),
            &pixels[rule],
        );
        assert_eq!(
            plain
                .shades
                .iter()
                .find(|s| s.color == Rgb555::from_rgb888(0xff, 0x88, 0x00))
                .map(|s| rule_name(s.rule)),
            Some(rule),
            "{rule}: the fixture draws what it means"
        );
        let answer = (plain.palettes["p"] >> 2) & 3;
        let want = (answer + 2) % 4;
        let pin = format!("shade #ff8800 {}", GRAYS[usize::from(want)]);
        let pinned = convert_pixels(
            &scratch(&format!("rule-{rule}-pin")),
            &game(Some(&pin)),
            &pixels[rule],
        );
        assert_eq!(
            (pinned.palettes["p"] >> 2) & 3,
            want,
            "{rule}: `{pin}` must be the byte's shade, over the rule's {answer}"
        );
    }
}

/// The change is real, and only where the ruling says: gbcli's own palette
/// byte (`dmg_palettes`, what ldh read before this commit) stretches the
/// grays, while the byte ldh builds now is `$E4`; for a palette of hex
/// colors the two agree, so no unpinned color's byte moved.
#[test]
fn rv227_the_gray_byte_changed_and_a_hex_palette_did_not() {
    let Some(gbcli) = gbcli() else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    let src = "game G { target: dmg, edition: 1 }
palette normal (white, lightgray, darkgray, black)
palette hexed (white, #c0c0c0, #e0e0e0, black)
picture pic 8x8 from \"pic.pixels\"
scene S {
  wait 1
}
start S
";
    let dir = scratch("old-byte");
    let art = converted(&dir, src);
    let p = plan_of(src, dir.to_str().unwrap());
    let keep = dir.join("keep");
    fs::create_dir_all(&keep).unwrap();
    let mut serve = ldh_gbcli::Serve::start(&gbcli, &dir.join("work2"), None).expect("serve");
    let body = serve
        .call(gbcli_protocol::Op::Assets(gbcli_protocol::AssetsArgs {
            dir: None,
            manifest: Some(p.manifest.clone()),
            target: gbcli_protocol::BuildTarget::default(),
            keep: Some(keep.display().to_string()),
            glyphs: Default::default(),
        }))
        .expect("assets");
    let made = body.assets.expect("assets answered");
    let old = |name: &str| {
        made.images
            .dmg_palettes
            .iter()
            .find(|d| d.name == name)
            .map(|d| d.byte)
            .expect("gbcli answered the palette")
    };
    assert_ne!(old("normal"), 0xE4, "the old byte stretched the grays");
    assert_eq!(art.palettes["normal"], 0xE4, "ldh's byte is the ruling's");
    assert_eq!(
        old("hexed"),
        art.palettes["hexed"],
        "a palette of hex colors keeps its byte"
    );
}

const GRAYS: [&str; 4] = ["white", "lightgray", "darkgray", "black"];
fn rule_name(r: ShadeSource) -> &'static str {
    match r {
        ShadeSource::Pinned => "pinned",
        ShadeSource::Declared => "declared",
        ShadeSource::Known => "known",
        ShadeSource::Stretched => "stretched",
        ShadeSource::Nearest => "nearest",
    }
}

/// `ldh build --json` carries `shades` every time, an empty list included.
#[test]
fn rv227_json_carries_shades_every_time() {
    let Some(_) = gbcli() else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    let dir = scratch("json-empty");
    let src = "game G { target: dmg, edition: 1 }
scene S {
  wait 1
}
start S
";
    let path = dir.join("g.ldh");
    fs::write(&path, src).unwrap();
    let rom = dir.join("g.gb").display().to_string();
    let out = ldh(&[
        "build",
        &path.display().to_string(),
        "--out",
        &rom,
        "--json",
    ]);
    let stdout = String::from_utf8_lossy(&out.stdout).into_owned();
    assert!(out.status.success(), "{stdout}");
    let v: serde_json::Value = serde_json::from_str(stdout.trim()).unwrap();
    assert_eq!(
        v["result"]["shades"],
        serde_json::json!([]),
        "the key is there and empty"
    );
}
