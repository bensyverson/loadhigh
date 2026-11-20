//! Review rv150 of commit d49ec012 (rv146's fixes): `ldh build`'s
//! `rom: 32k` refusals and headers. The builds need gbcli.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::rv102_probes::gbcli;

fn scratch(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("rv150")
        .join(name);
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn build(bin: &Path, name: &str, source: &str) -> (Option<i32>, serde_json::Value, PathBuf) {
    let dir = scratch(name);
    fs::write(dir.join("g.ldh"), source).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_ldh"))
        .args(["build", "g.ldh", "--out", "g.gb", "--json"])
        .current_dir(&dir)
        .env("LDH_GBCLI", bin)
        .output()
        .unwrap();
    let v = serde_json::from_str(String::from_utf8_lossy(&out.stdout).trim()).unwrap();
    (out.status.code(), v, dir)
}

/// A game of `arrays` constant arrays of 250 bytes, each read by index,
/// and `scenes` extra scenes of code (each `lines` statements).
fn game(manifest: &str, arrays: usize, scenes: usize, lines: usize) -> String {
    let mut s = format!("{manifest}\nvar x: u8 = 0\nvar i: u8 = 0\n");
    for k in 0..arrays {
        let elems: Vec<String> = (0..250).map(|j| ((j * 7 + k) % 256).to_string()).collect();
        s.push_str(&format!("let T{k}: u8[250] = [{}]\n", elems.join(", ")));
    }
    s.push_str("scene S {\n  loop {\n    wait 1\n    i +%= 1\n");
    for k in 0..arrays {
        s.push_str(&format!("    if i < 250 {{ x = T{k}[i] }}\n"));
    }
    if scenes > 0 {
        s.push_str("    if i == 3 { goto C0 }\n");
    }
    s.push_str("  }\n}\n");
    for c in 0..scenes {
        s.push_str(&format!("scene C{c} {{\n  loop {{\n    wait 1\n"));
        for l in 0..lines {
            s.push_str(&format!(
                "    if x == {} {{ x = i +% {} }}\n",
                l % 200,
                c + l
            ));
        }
        let next = if c + 1 < scenes {
            format!("C{}", c + 1)
        } else {
            "S".to_owned()
        };
        s.push_str(&format!("    if i == 7 {{ goto {next} }}\n  }}\n}}\n"));
    }
    s.push_str("start S\n");
    s
}

const PLAIN: &str = "game G { target: dmg, edition: 1, rom: 32k }";

/// Prints every outcome, for the report: the 32k wordings by size.
#[test]
#[ignore = "rv150 exploration: prints each 32k wording; ten gbcli builds"]
fn explore_32k_wordings() {
    let Some(bin) = gbcli() else {
        eprintln!("skipped: no gbcli");
        return;
    };
    for (name, arrays, scenes, lines) in [
        ("a100", 100, 0, 0),
        ("a124", 124, 0, 0),
        ("a131", 131, 0, 0),
        ("a140", 140, 0, 0),
        ("a70-code", 70, 8, 120),
        ("a40-code", 40, 12, 120),
        ("a0-code", 0, 24, 120),
    ] {
        let (code, v, dir) = build(&bin, name, &game(PLAIN, arrays, scenes, lines));
        let built = dir.join("g.gb").exists();
        let msg = v["error"]["message"].as_str().unwrap_or_default();
        let fix = v["error"]["remedy"].as_str().unwrap_or_default();
        eprintln!("--- {name}: exit {code:?} built {built}\n  {msg}\n  {fix}");
        if built {
            let len = fs::metadata(dir.join("g.gb")).unwrap().len();
            eprintln!("  rom {len} bytes");
        }
    }
}

/// The same sizes under MBC5: the backend's refusal (exit 5), not the
/// cartridge's.
#[test]
#[ignore = "rv150 exploration: prints the MBC5 refusals"]
fn explore_mbc5_wordings() {
    let Some(bin) = gbcli() else {
        eprintln!("skipped: no gbcli");
        return;
    };
    for (name, arrays) in [("m72", 72), ("m124", 124)] {
        let src = game("game G { target: dmg, edition: 1 }", arrays, 0, 0);
        let (code, v, _) = build(&bin, name, &src);
        let msg = v["error"]["message"].as_str().unwrap_or_default();
        eprintln!("--- {name}: exit {code:?}\n  {msg}");
    }
}

/// `game` with pad arrays of `pad` bytes in all (each at most 200), each
/// read once.
fn padded(manifest: &str, arrays: usize, scenes: usize, lines: usize, pad: usize) -> String {
    let mut g = game(manifest, arrays, scenes, lines);
    let mut left = pad;
    let mut k = 0;
    while left > 0 {
        let n = left.min(200);
        left -= n;
        let elems = vec!["1"; n].join(", ");
        g = g
            .replacen(
                "var x: u8 = 0\n",
                &format!("var x: u8 = 0\nlet P{k}: u8[{n}] = [{elems}]\n"),
                1,
            )
            .replacen(
                "    i +%= 1\n",
                &format!("    i +%= 1\n    x = P{k}[0]\n"),
                1,
            );
        k += 1;
    }
    g
}

/// Prints the outcomes just past the largest 32k game that builds, where
/// every section fits a bank: the window where the one-bank link fails
/// though the game's total may be within 32,768.
#[test]
#[ignore = "rv150 exploration: bisects the 32k edge; about 25 gbcli builds, 33 s"]
fn explore_32k_edge() {
    let Some(bin) = gbcli() else {
        eprintln!("skipped: no gbcli");
        return;
    };
    let (arrays, scenes, lines) = (56, 7, 120);
    let ok = |pad: usize| {
        let (code, _, _) = build(&bin, "edge", &padded(PLAIN, arrays, scenes, lines, pad));
        code == Some(0)
    };
    assert!(ok(0), "the base does not build");
    let (mut lo, mut hi) = (0usize, 8000usize);
    assert!(!ok(hi), "the top builds");
    while hi - lo > 1 {
        let mid = (lo + hi) / 2;
        if ok(mid) { lo = mid } else { hi = mid }
    }
    eprintln!("largest pad that builds: {lo}");
    let (_, _, dir) = build(&bin, "edge-fit", &padded(PLAIN, arrays, scenes, lines, lo));
    eprintln!(
        "  rom {} bytes",
        fs::metadata(dir.join("g.gb")).unwrap().len()
    );
    for pad in [
        hi,
        hi + 1,
        hi + 16,
        hi + 64,
        hi + 128,
        hi + 192,
        hi + 256,
        hi + 400,
    ] {
        let (code, v, _) = build(
            &bin,
            &format!("edge{pad}"),
            &padded(PLAIN, arrays, scenes, lines, pad),
        );
        let msg = v["error"]["message"].as_str().unwrap_or_default();
        let fix = v["error"]["remedy"].as_str().unwrap_or_default();
        eprintln!("--- pad {pad}: exit {code:?}\n  {msg}\n  {fix}");
    }
}

/// A `rom: 32k` game's assembly already names no MBC, so the flat
/// measuring build build_rom0.rs runs for it (Rom0Overflow::Bank) is the
/// very build that just failed: its "flat build's total" branch
/// (build_rom0.rs:128, 08 Revision 584) cannot be reached under 32k, and
/// every such game gets the third wording, with no total or classes.
#[test]
fn a_32k_games_flat_measuring_asm_is_its_own_asm() {
    let dir = scratch("flat-identity");
    let path = dir.join("g.ldh");
    fs::write(&path, game(PLAIN, 4, 1, 4)).unwrap();
    let path = path.display().to_string();
    let g = ldh::game::load(&path, None).expect("loads");
    let checked = ldh::game::check(&path, &g).expect("checks");
    let (_, asm) = ldh::build::lower_and_emit(
        &ldh::build::gbcli(),
        &path,
        &checked,
        &ldh_opt::Passes::all(),
    )
    .unwrap_or_else(|e| panic!("{e:?}"));
    assert_eq!(ldh_gb::flat_measuring_asm(&asm).trim_end(), asm.trim_end());
}

/// rv146 F2 with code beside the table: a `rom: 32k` game whose tables
/// take 17,500 bytes (one section past a bank) and whose scenes push it
/// past 32 KB is the cartridge's refusal (exit 4), never the backend's
/// "until it switches banks" (exit 5), and builds nothing.
#[test]
fn a_32k_game_with_a_big_table_and_much_code_is_d_rom_32k_overflow() {
    let Some(bin) = gbcli() else {
        eprintln!("skipped: no gbcli");
        return;
    };
    let (code, v, dir) = build(&bin, "a70-code-assert", &game(PLAIN, 70, 8, 120));
    assert!(!dir.join("g.gb").exists(), "{v}");
    assert_eq!(code, Some(4), "{v}");
    let msg = v["error"]["message"].as_str().unwrap_or_default();
    assert!(msg.contains("D-ROM-32K-OVERFLOW"), "{msg}");
    let fix = v["error"]["remedy"].as_str().unwrap_or_default();
    assert!(fix.starts_with("shrink the largest"), "{fix}");
}

/// rv146 F4: every animation's tick table is in the `animation tables`
/// section, which rom_class counts as tables, not in `animation step`'s
/// code (crates/ldh-gb/src/anims.rs). The class test alone passes with
/// anims.rs reverted; this one does not.
#[test]
fn plat_animation_tick_tables_are_in_their_own_section() {
    // Lowered without the sprites' art, which needs gbcli: the tick tables
    // come from the animations, not the sheets.
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/programs/plat.ldh")
        .display()
        .to_string();
    let g = ldh::game::load(&path, None).expect("plat loads");
    let checked = ldh_check::check(&g.parses);
    let lir = ldh_lower::lower(&checked).unwrap_or_else(|e| panic!("{e:?}"));
    let asm = ldh_gb::emit(&lir).unwrap_or_else(|e| panic!("{e:?}"));
    let mut section = String::new();
    let mut ticks = 0;
    for line in asm.lines() {
        if let Some(rest) = line.strip_prefix("SECTION \"") {
            section = rest.split('"').next().unwrap_or_default().to_owned();
        }
        if line.starts_with("AnimTicks_") {
            ticks += 1;
            assert!(
                section.ends_with(":animation tables"),
                "{line} in {section}"
            );
            assert_eq!(
                ldh_gb::rom_class(&section),
                ldh_gb::RomClass::Tables,
                "{section}"
            );
        }
    }
    assert!(ticks > 0, "plat has no tick tables");
}
