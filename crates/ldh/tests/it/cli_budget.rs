//! `ldh budget` (07 ▸ Verbs, the Read row; 06 ▸ Budgets; leaf NL5BTy):
//! the game built as `ldh build` builds it, into a folder of its own, and
//! its ROM by bank and by class against its cartridge layout, its WRAM and
//! HRAM, and each bank switch's counted cost, read from the build's `.map`
//! and assembly. Every figure must be the `.map`'s: each case builds the
//! same game with `ldh build` and reads rgblink's own summary. The cases
//! need gbcli; without one they say so and pass.

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use ldh::measure::thousands;
use serde_json::Value;

fn gbcli() -> Option<PathBuf> {
    if let Some(p) = std::env::var_os("LDH_GBCLI") {
        return Some(PathBuf::from(p));
    }
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .map(|a| a.join("gbcli/target/debug/gbcli"))
        .find(|p| p.is_file())
}

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn scratch(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("budget")
        .join(name);
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn ldh_in(dir: &Path, bin: Option<&Path>, args: &[&str]) -> Output {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_ldh"));
    cmd.args(args).current_dir(dir);
    if let Some(g) = bin {
        cmd.env("LDH_GBCLI", g);
    }
    cmd.output().expect("the ldh binary runs")
}

fn out(o: &Output) -> String {
    String::from_utf8_lossy(&o.stdout).into_owned()
}

fn json(o: &Output) -> Value {
    serde_json::from_str(out(o).trim()).unwrap_or_else(|e| panic!("{e}: {}", out(o)))
}

/// rgblink's SUMMARY lines: each region's bytes used (`byte%s`: one is
/// `1 byte used`).
fn summary(map: &str) -> HashMap<String, u64> {
    map.lines()
        .map(str::trim)
        .take_while(|l| !l.ends_with(" bank #0:"))
        .filter_map(|l| {
            let (region, rest) = l.split_once(": ")?;
            (rest.contains(" bytes used / ") || rest.contains(" byte used / ")).then_some(())?;
            Some((
                region.to_owned(),
                rest.split_whitespace().next()?.parse().ok()?,
            ))
        })
        .collect()
}

/// Each bank's bytes, as the map's TOTAL EMPTY leaves them of its size.
fn total_empty(map: &str) -> Vec<(String, u64)> {
    let mut out = Vec::new();
    let mut bank = String::new();
    for l in map.lines().map(str::trim) {
        if l.ends_with(':') && l.contains(" bank #") {
            bank = l.trim_end_matches(':').to_owned();
        }
        if let Some(hex) = l
            .strip_prefix("TOTAL EMPTY: $")
            .and_then(|r| r.strip_suffix(" bytes").or_else(|| r.strip_suffix(" byte")))
        {
            out.push((bank.clone(), u64::from_str_radix(hex, 16).unwrap()));
        }
    }
    out
}

/// `ldh budget PATH --json` and `ldh build PATH` of the same game in
/// `dir`: the budget's result, and the built ROM's `.map`.
pub(crate) fn budget_and_map(
    bin: &Path,
    dir: &Path,
    path: &str,
    extra: &[&str],
) -> (Value, String) {
    let mut args = vec!["budget", path, "--json"];
    args.extend_from_slice(extra);
    let o = ldh_in(dir, Some(bin), &args);
    assert_eq!(
        o.status.code(),
        Some(0),
        "{}{}",
        out(&o),
        String::from_utf8_lossy(&o.stderr)
    );
    let v = json(&o);
    assert_eq!(v["ok"], true, "{v}");
    // Named by the game's folder too: tests running at once that each
    // build a `g.ldh` of their own shared one folder, and one read
    // another's map.
    let folder: Vec<_> = dir.iter().rev().take(2).collect();
    let folder = folder
        .iter()
        .rev()
        .map(|c| c.to_string_lossy())
        .collect::<Vec<_>>()
        .join("-");
    let rom = scratch(&format!("built-{folder}-{}", path.replace('/', "-")));
    let rom = rom.join("g.gb");
    let mut args = vec!["build", path, "--out", rom.to_str().unwrap()];
    args.extend_from_slice(extra);
    let b = ldh_in(dir, Some(bin), &args);
    assert_eq!(b.status.code(), Some(0), "{}", out(&b));
    let map = fs::read_to_string(rom.with_extension("map")).expect("the build's .map");
    (v["result"].clone(), map)
}

/// The budget's ROM, WRAM and HRAM figures are the map's: rgblink's
/// summary for each region, and each bank's size less its TOTAL EMPTY.
pub(crate) fn assert_matches_map(r: &Value, map: &str, name: &str) {
    let s = summary(map);
    let banks = r["rom"]["banks"].as_array().expect("rom.banks");
    assert_eq!(banks[0]["bank"], 0, "{name}");
    assert_eq!(
        banks[0]["used"].as_u64(),
        s.get("ROM0").copied(),
        "{name} ROM0"
    );
    let romx: u64 = banks[1..].iter().map(|b| b["used"].as_u64().unwrap()).sum();
    assert_eq!(romx, s.get("ROMX").copied().unwrap_or(0), "{name} ROMX");
    let empties = total_empty(map);
    for b in banks {
        let n = b["bank"].as_u64().unwrap();
        let region = if n == 0 {
            "ROM0 bank #0".to_owned()
        } else {
            format!("ROMX bank #{n}")
        };
        let empty = empties
            .iter()
            .find(|(r, _)| *r == region)
            .map(|(_, e)| *e)
            .unwrap_or_else(|| panic!("{name}: {region} in the map"));
        assert_eq!(
            b["used"].as_u64().unwrap() + empty,
            b["capacity"].as_u64().unwrap(),
            "{name} {region}"
        );
        let classes: u64 = ["code", "tables", "tiles", "text", "maps"]
            .iter()
            .map(|c| b[c].as_u64().unwrap())
            .sum();
        assert_eq!(
            classes,
            b["used"].as_u64().unwrap(),
            "{name} {region} by class"
        );
    }
    let total: u64 = banks.iter().map(|b| b["used"].as_u64().unwrap()).sum();
    assert_eq!(r["rom"]["used"].as_u64(), Some(total), "{name}");
    let wram = s.get("WRAM0").copied().unwrap_or(0) + s.get("WRAMX").copied().unwrap_or(0);
    assert_eq!(r["wram"]["used"].as_u64(), Some(wram), "{name} WRAM");
    assert_wram_symbols_sum(&r["wram"], wram, name);
    assert_eq!(r["wram"]["capacity"], 8192, "{name}");
    assert_eq!(r["wram"]["stack"], 256, "{name}");
    assert_eq!(
        r["hram"]["used"].as_u64(),
        s.get("HRAM").copied(),
        "{name} HRAM"
    );
    assert_eq!(r["hram"]["capacity"], 127, "{name}");
    assert_eq!(r["over"], false, "{name}");
}

/// Question 768 (b): the WRAM's contributors are the LIR's memory
/// symbols, largest first, a pool's slots as one; every symbol outside the
/// scene union, the union's linked bytes and the state's alignment sum to
/// the map's WRAM figure.
fn assert_wram_symbols_sum(w: &Value, wram: u64, name: &str) {
    let symbols = w["symbols"].as_array().expect("wram.symbols");
    assert!(!symbols.is_empty(), "{name}: {w}");
    assert!(w.get("sections").is_none(), "{name}: symbols, not sections");
    let bytes = |s: &Value| s["bytes"].as_u64().unwrap();
    assert!(
        symbols.windows(2).all(|p| bytes(&p[0]) >= bytes(&p[1])),
        "{name}: largest first: {w}"
    );
    let outside: u64 = symbols
        .iter()
        .filter(|s| s["union"] == false)
        .map(bytes)
        .sum();
    let union = w["union"].as_u64().expect("wram.union");
    let alignment = w["alignment"].as_u64().expect("wram.alignment");
    assert_eq!(outside + union + alignment, wram, "{name}: {w}");
}

/// Criterion r8m: each reference program's ROM and RAM use, matching its
/// `.map`. Each links in ROM0 and bank 1, so none switches a bank.
#[test]
fn budget_reports_each_reference_programs_rom_and_ram_as_its_map_does() {
    let Some(bin) = gbcli() else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    for path in [
        "examples/platformer/platformer.ldh",
        "examples/sokoban/sokoban.ldh",
        "examples/scroller/scroller.ldh",
        "examples/adventure/adventure.ldh",
        "fixtures/programs/pong.ldh",
    ] {
        let (r, map) = budget_and_map(&bin, &repo(), path, &[]);
        assert_matches_map(&r, &map, path);
        assert_eq!(r["layout"], "mbc5", "{path}");
        assert_eq!(r["rom"]["banks"].as_array().unwrap().len(), 2, "{path}");
        assert_eq!(r["switches"], serde_json::json!([]), "{path}");
        assert_eq!(r["files"][0]["file"], path);
    }
}

/// Pong's art and text land in their classes, and the text form gives
/// each bank's row, the top WRAM sections and the revs.
#[test]
fn pongs_budget_in_text_names_its_classes_and_largest_wram_sections() {
    let Some(bin) = gbcli() else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    let path = "fixtures/programs/pong.ldh";
    let (r, _) = budget_and_map(&bin, &repo(), path, &[]);
    let b0 = &r["rom"]["banks"][0];
    assert_eq!(b0["tiles"], 0x60, "pong's sprite tiles");
    assert_eq!(b0["text"], 0x38, "pong's text");
    assert_eq!(b0["maps"], 0, "pong has no map");
    let o = ldh_in(&repo(), Some(&bin), &["budget", path]);
    assert_eq!(o.status.code(), Some(0));
    let text = out(&o);
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(
        lines[0],
        format!(
            "rom mbc5: {} of 4,194,304 bytes, in 2 of 256 banks",
            thousands(r["rom"]["used"].as_u64().unwrap())
        ),
        "{text}"
    );
    // The figures come from the build's JSON, which assert_matches_map
    // checks against the map: a byte count every lowering change moves is
    // not pinned here.
    let b1 = &r["rom"]["banks"][1];
    let num = |v: &Value| thousands(v.as_u64().unwrap());
    assert!(
        lines[1].starts_with(&format!("  bank 0  {} of 16,384 (", num(&b0["used"]))),
        "{text}"
    );
    assert!(lines[1].contains("): code "), "{text}");
    assert!(lines[1].ends_with(", tiles 96, text 56, maps 0"), "{text}");
    assert!(
        lines[2].starts_with(&format!("  bank 1  {} of 16,384 (", num(&b1["used"]))),
        "{text}"
    );
    assert!(
        lines[2].contains(&format!("): code {},", num(&b1["code"]))),
        "{text}"
    );
    assert_eq!(b1["code"], b1["used"], "bank 1 holds code alone: {r}");
    assert!(
        text.contains("switches: none; the game links in ROM0 and bank 1, which stay mapped\n"),
        "{text}"
    );
    // WRAM by memory symbol (question 768 (b)), the write queue first.
    let w = &r["wram"];
    assert!(
        text.contains(&format!("wram {} of 8,192 bytes (", num(&w["used"]))),
        "{text}"
    );
    assert!(
        text.contains("), and the stack's 256 at the top\n  1,024  wQueue\n"),
        "{text}"
    );
    assert!(
        text.contains("  30  pool paddles, in the scene union\n"),
        "{text}"
    );
    assert!(
        text.contains(&format!(
            "  of them: {} in the scene union, its scenes overlaid, scene Play's arm the longest, and {} of alignment\n",
            num(&w["union"]),
            num(&w["alignment"])
        )),
        "{text}"
    );
    assert!(
        text.contains(&format!("hram {} of 127 bytes (", num(&r["hram"]["used"]))),
        "{text}"
    );
    assert!(
        lines
            .last()
            .unwrap()
            .starts_with("rev fixtures/programs/pong.ldh h-"),
        "{text}"
    );
}

/// Question 802 (c): the union's line names the scene whose arm is the
/// longest, the one whose fields and slots set the union's size: here
/// the second scene, not the start scene, holding eight slots the first
/// does not.
#[test]
fn the_unions_line_names_the_scene_of_its_longest_arm() {
    let Some(bin) = gbcli() else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    let dir = scratch("longest-arm");
    fs::write(
        dir.join("g.ldh"),
        "game G { target: dmg, edition: 1 }\npool crowd: K[8]\n\
actor K 8x8 {\n  v: u16 = 0\n  every frame { v += 1 }\n}\n\
scene Quiet {\n  wait 2\n  goto Busy\n}\n\
scene Busy {\n  spawn K(pos: (8, 8)) in crowd\n  loop { yield }\n}\n\
start Quiet\n",
    )
    .unwrap();
    let v = json(&ldh_in(
        &dir,
        Some(&bin),
        &["budget", "g.ldh", "--wram", "--json"],
    ));
    let w = &v["result"]["wram"];
    assert_eq!(w["union_longest"], "Busy", "{v}");
    let text = out(&ldh_in(&dir, Some(&bin), &["budget", "g.ldh", "--wram"]));
    assert!(
        text.contains(&format!(
            "  of them: {} in the scene union, its scenes overlaid, scene Busy's arm the longest, and ",
            thousands(w["union"].as_u64().unwrap())
        )),
        "{text}"
    );
}

/// `--rom` gives the ROM and its switches alone, `--wram` the RAM alone.
#[test]
fn rom_and_wram_choose_the_report() {
    let Some(bin) = gbcli() else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    let path = "fixtures/programs/pong.ldh";
    let rom = json(&ldh_in(
        &repo(),
        Some(&bin),
        &["budget", path, "--rom", "--json"],
    ));
    assert!(rom["result"]["rom"].is_object(), "{rom}");
    assert!(rom["result"].get("wram").is_none(), "{rom}");
    let ram = json(&ldh_in(
        &repo(),
        Some(&bin),
        &["budget", path, "--wram", "--json"],
    ));
    assert!(ram["result"]["wram"].is_object(), "{ram}");
    assert!(ram["result"]["hram"].is_object(), "{ram}");
    assert!(ram["result"].get("rom").is_none(), "{ram}");
    assert!(ram["result"].get("switches").is_none(), "{ram}");
    let text = out(&ldh_in(&repo(), Some(&bin), &["budget", path, "--wram"]));
    assert!(text.starts_with("wram "), "{text}");
}

/// 07's flags this ldh has not built are `not_built`, exit 2; a game that
/// does not check is `check_failed`, exit 4.
#[test]
fn unbuilt_flags_and_a_game_with_errors_are_refused() {
    let dir = scratch("refused");
    fs::write(
        dir.join("bad.ldh"),
        "game G { target: dmg, edition: 1 }\nvar x: u8 = nope\n",
    )
    .unwrap();
    for flag in ["--oam", "--vram", "--writes", "--cycles"] {
        let o = ldh_in(&dir, None, &["budget", "bad.ldh", flag, "--json"]);
        assert_eq!(o.status.code(), Some(2), "{flag}");
        assert_eq!(json(&o)["error"]["code"], "not_built", "{flag}");
    }
    let o = ldh_in(&dir, None, &["budget", "bad.ldh", "--json"]);
    assert_eq!(o.status.code(), Some(4), "{}", out(&o));
    assert_eq!(json(&o)["error"]["code"], "check_failed");
}

/// `rom: 32k`: the layout's 32 KB in its two banks, against no mapper.
#[test]
fn a_32k_game_is_reported_against_its_32_kb() {
    let Some(bin) = gbcli() else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    let dir = scratch("plain32k");
    fs::write(
        dir.join("g.ldh"),
        "game G { target: dmg, edition: 1, rom: 32k }\nvar x: u8 = 0\nscene S {\n  loop {\n    x += 1\n    yield\n  }\n}\nstart S\n",
    )
    .unwrap();
    let (r, map) = budget_and_map(&bin, &dir, "g.ldh", &[]);
    assert_matches_map(&r, &map, "32k");
    assert_eq!(r["layout"], "32k");
    assert_eq!(r["rom"]["capacity"], 32768);
    let text = out(&ldh_in(&dir, Some(&bin), &["budget", "g.ldh"]));
    assert!(text.starts_with("rom 32k: "), "{text}");
    assert!(
        text.contains(" of 32,768 bytes, in 2 of 2 banks\n"),
        "{text}"
    );
}

/// `steps` adds and waits, the body of a long script.
fn steps(n: usize) -> String {
    (0..n)
        .map(|i| format!("  x += {}\n  wait 1\n", i % 7 + 1))
        .collect()
}

/// A banked game: two scenes whose scripts pass one bank together, each
/// reading a constant table. Each scene start switches its bank in, and
/// each table read goes through FarRead; the figures still match the map.
#[test]
fn a_banked_games_budget_lists_its_banks_and_switches() {
    let Some(bin) = gbcli() else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    let dir = scratch("banked");
    let src = format!(
        "game G {{ target: dmg, edition: 1 }}\nlet T: u16[4] = [100, 200, 300, 400]\nvar x: u8 = 0\nvar y: u16 = 0\nscene S0 {{\n  y = T[x % 4]\n{}  goto S1\n}}\nscene S1 {{\n  y = T[(x + 1) % 4]\n{}  goto S0\n}}\nstart S0\n",
        steps(400),
        steps(400)
    );
    fs::write(dir.join("g.ldh"), src).unwrap();
    let (r, map) = budget_and_map(&bin, &dir, "g.ldh", &[]);
    assert_matches_map(&r, &map, "banked");
    let banks = r["rom"]["banks"].as_array().unwrap();
    assert!(banks.len() >= 3, "ROM0 and two banks: {r}");
    let switches = r["switches"].as_array().unwrap();
    let starts: Vec<&str> = switches
        .iter()
        .filter(|s| s["kind"] == "scene-start")
        .map(|s| s["target"].as_str().unwrap())
        .collect();
    assert_eq!(starts, ["S0", "S1"], "{r}");
    for s in switches.iter().filter(|s| s["kind"] == "scene-start") {
        assert_eq!(s["cost_m"], 9, "{s}");
    }
    let reads: Vec<&Value> = switches
        .iter()
        .filter(|s| s["kind"] == "far-read")
        .collect();
    assert!(!reads.is_empty(), "{r}");
    for s in &reads {
        assert_eq!(s["bytes"], 2, "{s}");
        assert_eq!(s["cost_m"], 41 + 2 * 12, "{s}");
        assert_eq!(s["over_m"], 41 + 2 * 12 - 2 * 2, "{s}");
        assert!(s["at"].as_str().unwrap().starts_with("g.ldh:"), "{s}");
    }
    let text = out(&ldh_in(&dir, Some(&bin), &["budget", "g.ldh"]));
    assert!(
        text.contains("switches, counted from the instructions, not measured:\n"),
        "{text}"
    );
    assert!(
        text.contains("  scene start S0: 1 site, 9 M each\n"),
        "{text}"
    );
    assert!(
        text.contains("far read of 2 bytes: ")
            && text.contains(", 65 M each (61 M over an unbanked read)"),
        "{text}"
    );
}
