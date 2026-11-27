//! Leaf KyXAi0: tilesets scoped to scenes on both machines (04 §7 ▸ Tile
//! data under `seamless`; 06 ▸ Memory layout ▸ VRAM, Revision 1929). Three
//! scenes of 200 kinds each, A to B and B to C by `goto seamless fade 4`,
//! converted from PNG strips: `ldh test --on both` holds the ROM's tile
//! data to the interpreter's art at the end of every test, and a test `tick
//! n` for each n compares each tick's screen. Needs gbcli for the art:
//! without one it says so and passes.

use std::path::{Path, PathBuf};
use std::process::Command;

use crate::rv102_probes::gbcli;

/// The PNG of a strip of `kinds` tiles, each drawn from its kind and
/// `seed`, so no two tiles of any tileset match.
fn strip(kinds: usize, seed: u32) -> Vec<u8> {
    let mut shades = Vec::new();
    for y in 0..8u32 {
        for k in 0..kinds as u32 {
            for x in 0..8u32 {
                let h = (k + 1)
                    .wrapping_mul(2_654_435_761)
                    .wrapping_add(seed.wrapping_mul(40_503))
                    .wrapping_add((y * 8 + x).wrapping_mul(97_531));
                shades.push(((h >> 13) & 3) as u8);
            }
        }
    }
    ldh_assets::png::encode((8 * kinds) as u16, 8, &shades)
}

fn tileset(name: &str, kinds: usize) -> String {
    let names: Vec<String> = (0..kinds).map(|k| format!("{name}_{k}")).collect();
    let rows: Vec<String> = (0..18)
        .map(|r| {
            let c = if r % 2 == 0 { '.' } else { 'x' };
            c.to_string().repeat(20)
        })
        .collect();
    format!(
        "tiles {name} ({})\nmap m_{name} cell 8 legend {{ '.': {name}_0, 'x': {name}_{} }} \"\"\"\n{}\n\"\"\"\n",
        names.join(", "),
        kinds - 1,
        rows.join("\n")
    )
}

/// A game folder of `source` and the strips, with a test `tick n` for
/// each n of `ticks`.
fn game(name: &str, source: &str, files: &[(&str, Vec<u8>)], ticks: &[u32]) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("tile-scopes-on-both")
        .join(name);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("assets/tiles")).unwrap();
    std::fs::create_dir_all(dir.join(".gbcli")).unwrap();
    for (file, bytes) in files {
        std::fs::write(dir.join(file), bytes).unwrap();
    }
    let mut text = format!("game G {{ target: dmg, edition: 1 }}\n{source}");
    for n in ticks {
        text.push_str(&format!(
            "test T{n} \"after {n} ticks\" {{\n  tick {n}\n}}\n"
        ));
    }
    std::fs::write(dir.join("g.ldh"), text).unwrap();
    dir
}

/// Runs the game's tests on both machines and asserts all of them agree.
#[track_caller]
fn agree(name: &str, source: &str, files: &[(&str, Vec<u8>)], ticks: &[u32]) {
    let Some(bin) = gbcli() else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    let dir = game(name, source, files, ticks);
    let o = Command::new(env!("CARGO_BIN_EXE_ldh"))
        .args(["test", "g.ldh", "--on", "both"])
        .current_dir(&dir)
        .env("LDH_GBCLI", bin)
        .output()
        .unwrap();
    let out = format!(
        "{}{}",
        String::from_utf8_lossy(&o.stdout),
        String::from_utf8_lossy(&o.stderr)
    );
    assert!(
        out.contains(&format!(
            "{n} tests on both: {n} pass, 0 fail, 0 diverged, 0 skipped, 0 rom-only, 0 error",
            n = ticks.len()
        )),
        "{name}:\n{out}"
    );
}

fn three() -> String {
    format!(
        "{}{}{}\
         scene A {{\n  map m_ta\n  wait 3\n  goto B seamless fade 4\n}}\n\
         scene B {{\n  map m_tb\n  wait until !loading\n  wait 8\n  goto C seamless fade 4\n}}\n\
         scene C {{\n  map m_tc\n  loop {{ yield }}\n}}\nstart A\n",
        tileset("ta", 200),
        tileset("tb", 200),
        tileset("tc", 200),
    )
}

/// Each scene of the three, converted from art, is held to its own tiles
/// at every tick's end: A's at power-on, B's and C's as they stream in.
#[test]
fn scenes_of_200_tiles_each_show_their_own_art_on_both_machines() {
    agree(
        "three",
        &three(),
        &[
            ("assets/tiles/ta.png", strip(200, 1)),
            ("assets/tiles/tb.png", strip(200, 2)),
            ("assets/tiles/tc.png", strip(200, 3)),
        ],
        // A's at power-on, while B's tiles stream (the screen is held to
        // none until they land), B's, while C's stream, and C's.
        &[1, 3, 8, 20, 36, 60, 70, 95, 110],
    );
}

/// `ldh budget` in `dir`, standard output.
fn budget(dir: &Path, args: &[&str]) -> String {
    let bin = gbcli().expect("gbcli");
    let o = Command::new(env!("CARGO_BIN_EXE_ldh"))
        .arg("budget")
        .arg("g.ldh")
        .args(args)
        .current_dir(dir)
        .env("LDH_GBCLI", bin)
        .output()
        .unwrap();
    assert_eq!(
        o.status.code(),
        Some(0),
        "{}{}",
        String::from_utf8_lossy(&o.stdout),
        String::from_utf8_lossy(&o.stderr)
    );
    String::from_utf8_lossy(&o.stdout).into_owned()
}

/// The budget names each scene's tiles, the tile each tileset starts at,
/// and whether the tilesets are scoped to scenes.
#[test]
fn budget_prints_each_scenes_tile_count() {
    if gbcli().is_none() {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    }
    let files = [
        ("assets/tiles/ta.png", strip(200, 1)),
        ("assets/tiles/tb.png", strip(200, 2)),
        ("assets/tiles/tc.png", strip(200, 3)),
    ];
    let dir = game("budget", &three(), &files, &[]);
    let text = budget(&dir, &["--rom"]);
    for want in [
        "background tiles by scene, tilesets scoped to scenes, of the 256 ids the background addresses:",
        "  scene A: 200 (ta 200 from tile 1)",
        "  scene B: 200 (tb 200 from tile 1)",
        "  scene C: 200 (tc 200 from tile 1)",
    ] {
        assert!(text.contains(want), "`{want}` in\n{text}");
    }
    let json: serde_json::Value =
        serde_json::from_str(budget(&dir, &["--rom", "--json"]).trim()).unwrap();
    let tiles = &json["result"]["tiles"];
    assert_eq!(tiles["scoped"], true, "{json}");
    assert_eq!(tiles["scenes"][1]["scene"], "B");
    assert_eq!(tiles["scenes"][1]["tiles"], 200);
    assert_eq!(tiles["scenes"][1]["tilesets"][0]["first_tile"], 1);
}

/// A game whose tilesets fit says they are all resident.
#[test]
fn budget_says_when_the_tilesets_are_all_resident() {
    if gbcli().is_none() {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    }
    let source = format!(
        "{}{}scene A {{\n  map m_ta\n  wait 3\n  goto B seamless\n}}\nscene B {{\n  map m_tb\n  loop {{ yield }}\n}}\nstart A\n",
        tileset("ta", 40),
        tileset("tb", 60),
    );
    let files = [
        ("assets/tiles/ta.png", strip(40, 1)),
        ("assets/tiles/tb.png", strip(60, 2)),
    ];
    let dir = game("budget-resident", &source, &files, &[]);
    let text = budget(&dir, &["--rom"]);
    assert!(
        text.contains("background tiles by scene, tilesets all resident,"),
        "{text}"
    );
    assert!(text.contains("  scene A: 40 (ta 40 from tile 1)"), "{text}");
    assert!(
        text.contains("  scene B: 60 (tb 60 from tile 41)"),
        "{text}"
    );
}

/// `ldh build` in `dir`.
fn build(dir: &Path, args: &[&str]) -> std::process::Output {
    let bin = gbcli().expect("gbcli");
    Command::new(env!("CARGO_BIN_EXE_ldh"))
        .arg("build")
        .arg("g.ldh")
        .args(args)
        .current_dir(dir)
        .env("LDH_GBCLI", bin)
        .output()
        .unwrap()
}

/// A seamless change that streams tiles with no fade shows them arriving
/// under the old screen: the build warns (W-SEAMLESS-STREAMS), on stderr
/// and in `--json`'s `warnings`; with a fade it does not.
#[test]
fn build_warns_of_an_unfaded_seamless_change_that_streams() {
    if gbcli().is_none() {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    }
    let files = [
        ("assets/tiles/ta.png", strip(200, 1)),
        ("assets/tiles/tb.png", strip(200, 2)),
        ("assets/tiles/tc.png", strip(200, 3)),
    ];
    let faded = three();
    let unfaded = faded.replace("goto B seamless fade 4", "goto B seamless");
    let dir = game("build-warns", &unfaded, &files, &[]);
    let o = build(&dir, &[]);
    assert_eq!(
        o.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&o.stderr)
    );
    let err = String::from_utf8_lossy(&o.stderr);
    assert!(
        err.contains("warning[W-SEAMLESS-STREAMS]: goto B seamless at :"),
        "{err}"
    );
    assert!(err.contains("streams 200 tiles over 29 ticks"), "{err}");
    assert!(
        err.contains("remedy: add fade N: goto B seamless fade 4"),
        "{err}"
    );
    let o = build(&dir, &["--json"]);
    let json: serde_json::Value = serde_json::from_slice(&o.stdout).unwrap();
    assert_eq!(json["warnings"].as_array().map(Vec::len), Some(1), "{json}");
    // Faded: nothing to say.
    let dir = game("build-quiet", &faded, &files, &[]);
    let o = build(&dir, &[]);
    assert_eq!(o.status.code(), Some(0));
    assert_eq!(String::from_utf8_lossy(&o.stderr), "");
}

/// A build of scoped tilesets says each scene's tiles, as `ldh budget`
/// does; one whose tilesets are all resident says nothing more.
#[test]
fn build_prints_each_scenes_tile_count_when_the_tilesets_are_scoped() {
    if gbcli().is_none() {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    }
    let files = [
        ("assets/tiles/ta.png", strip(200, 1)),
        ("assets/tiles/tb.png", strip(200, 2)),
        ("assets/tiles/tc.png", strip(200, 3)),
    ];
    let dir = game("build-tiles", &three(), &files, &[]);
    let o = build(&dir, &[]);
    let out = String::from_utf8_lossy(&o.stdout);
    assert!(
        out.contains("background tiles by scene, tilesets scoped to scenes"),
        "{out}"
    );
    assert!(out.contains("  scene B: 200 (tb 200 from tile 1)"), "{out}");
    let o = build(&dir, &["--json"]);
    let json: serde_json::Value = serde_json::from_slice(&o.stdout).unwrap();
    assert_eq!(json["result"]["tiles"]["scoped"], true, "{json}");
    // Resident: the build's output is what it was.
    let source = format!(
        "{}scene A {{\n  map m_ta\n  loop {{ yield }}\n}}\nstart A\n",
        tileset("ta", 40)
    );
    let dir = game(
        "build-tiles-resident",
        &source,
        &[("assets/tiles/ta.png", strip(40, 1))],
        &[],
    );
    let out = String::from_utf8_lossy(&build(&dir, &[]).stdout).into_owned();
    assert!(!out.contains("background tiles"), "{out}");
}
