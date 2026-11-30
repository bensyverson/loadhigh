//! `ldh build [PATH] [--out FILE.gb]` (07 ▸ Verbs, the Act row; leaf
//! emtvDw): the game lowered, emitted and built through gbcli, writing the
//! ROM, its `.sym` beside it as gbcli's `--out FILE` does, and the layout
//! map the oracle reads beside both. The cases that build need gbcli:
//! `LDH_GBCLI`, else a sibling checkout's debug build; without one they say
//! so and pass.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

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
        .join("cli-build")
        .join(name);
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn ldh(gbcli: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_ldh"))
        .args(args)
        .current_dir(repo())
        .env("LDH_GBCLI", gbcli)
        .output()
        .expect("the ldh binary runs")
}

#[test]
fn the_default_rom_is_named_for_the_folder_or_the_file() {
    // With no `--out` the ROM is named for the folder (however PATH spells
    // it, `..` too) or for the single file, never for the `game` name.
    let Some(bin) = gbcli() else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    let dir = scratch("default-name").join("outer");
    let game = dir.join("myfolder");
    fs::create_dir_all(game.join("art")).unwrap();
    fs::write(
        game.join("main.ldh"),
        "game Zebra { target: dmg, edition: 1 }\nscene S {\n  wait 1\n}\nstart S\n",
    )
    .unwrap();
    for (from, path, rom) in [
        (game.join("art"), "..", "../build/myfolder.gb"),
        (game.clone(), ".", "build/myfolder.gb"),
        (dir.clone(), "myfolder/main.ldh", "myfolder/build/main.gb"),
    ] {
        let out = Command::new(env!("CARGO_BIN_EXE_ldh"))
            .args(["build", path, "--json"])
            .current_dir(&from)
            .env("LDH_GBCLI", &bin)
            .output()
            .unwrap();
        let stdout = String::from_utf8_lossy(&out.stdout);
        let v: serde_json::Value = serde_json::from_str(stdout.trim()).unwrap();
        assert_eq!(v["result"]["rom"], rom, "{path}: {stdout}");
        assert!(from.join(rom).is_file(), "{path}");
    }
}

#[test]
fn build_writes_the_rom_its_sym_and_its_layout_map() {
    let Some(bin) = gbcli() else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    let dir = scratch("writes");
    let rom = dir.join("wait.gb");
    let rom_arg = rom.display().to_string();
    let out = ldh(
        &bin,
        &[
            "build",
            "fixtures/programs/r13-wait.ldh",
            "--out",
            &rom_arg,
            "--json",
        ],
    );
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(
        out.status.success(),
        "{stdout}\n{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let v: serde_json::Value = serde_json::from_str(stdout.trim()).unwrap();
    assert_eq!(v["ok"], true, "{stdout}");
    assert_eq!(v["result"]["rom"], rom_arg, "{stdout}");
    let rom_bytes = fs::read(&rom).expect("the ROM");
    assert_eq!(rom_bytes.len(), 32 * 1024);
    assert_eq!(rom_bytes[0x147], 0x19, "MBC5");
    let sym = fs::read_to_string(dir.join("wait.sym")).expect("the .sym beside it");
    assert!(sym.contains("wReady"), "{sym}");
    let layout = fs::read_to_string(dir.join("wait.layout.json")).expect("the layout map");
    assert!(ldh_ir::Layout::from_json(&layout).is_ok(), "{layout}");
    assert_eq!(
        v["result"]["layout"],
        dir.join("wait.layout.json").display().to_string()
    );
}

/// A game the backend cannot lower yet is exit 5, unsupported, named, as
/// `ldh ir` gives it; nothing is built. (fixtures/programs/plat.ldh was
/// this game until leaf nKrsTG lowered `race`; then a `par`, until leaf V2ggwo
/// lowered it; a named `suspend`, until leaf V2ggwo's races65 lowered it;
/// a `race` in a task, until leaf L8yS5B lowered it; a `cut` in a `race`
/// branch is still refused.)
#[test]
fn build_refuses_a_game_the_backend_does_not_lower_yet() {
    let Some(bin) = gbcli() else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    let dir = scratch("unsupported");
    let game = dir.join("par.ldh");
    fs::write(
        &game,
        // A cut in a task stood here until leaf jfh0SY lowered it.
        "game G { target: dmg, edition: 1 }
var n: u8 = 0
scene S {
  race {
    wait 1
    cut { n += 1 }
  } with { wait 9 }
  n += 1
  loop { yield }
}
start S
",
    )
    .unwrap();
    let rom = dir.join("par.gb").display().to_string();
    let game = game.display().to_string();
    let out = ldh(&bin, &["build", &game, "--out", &rom, "--json"]);
    assert_eq!(
        out.status.code(),
        Some(5),
        "{}",
        String::from_utf8_lossy(&out.stdout)
    );
    let v: serde_json::Value =
        serde_json::from_str(String::from_utf8_lossy(&out.stdout).trim()).unwrap();
    assert_eq!(v["error"]["code"], "unsupported");
    assert!(!Path::new(&rom).exists());
}

/// A sprite whose art file is missing stops the build, naming the file
/// (09 ▸ How the language references assets: a declaration without `from`
/// reads assets/sprites/<name>.png), as `--shot` does; nothing is built.
#[test]
fn build_stops_at_a_sprite_whose_art_is_missing() {
    let Some(bin) = gbcli() else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    let dir = scratch("no-art");
    fs::write(
        dir.join("g.ldh"),
        "game G { target: dmg, edition: 1 }
sprite dot 8x8 (d)
actor B 8x8 sprite dot {
  every frame { pos.x += 1 }
}
scene S {
  spawn B(pos: (8, 8))
  loop { wait 1 }
}
start S
",
    )
    .unwrap();
    let game = dir.join("g.ldh").display().to_string();
    let rom = dir.join("g.gb").display().to_string();
    let out = ldh(&bin, &["build", &game, "--out", &rom, "--json"]);
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert_eq!(out.status.code(), Some(4), "{stdout}");
    let v: serde_json::Value = serde_json::from_str(stdout.trim()).unwrap();
    assert_eq!(v["error"]["code"], "build_failed", "{stdout}");
    let msg = v["error"]["message"].as_str().unwrap();
    assert!(msg.contains("the art for ldh build"), "{msg}");
    assert!(msg.contains("assets/sprites/dot.png"), "{msg}");
    assert!(!Path::new(&rom).exists());
}

/// Pong builds with its art (fixtures/programs/assets/sprites/): the ROM
/// carries the sheets' tiles and phase 6 (leaf FMJucd).
#[test]
fn pong_builds_with_its_sprites() {
    let Some(bin) = gbcli() else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    let dir = scratch("pong");
    let rom = dir.join("pong.gb");
    let rom_arg = rom.display().to_string();
    let out = ldh(
        &bin,
        &["build", "fixtures/programs/pong.ldh", "--out", &rom_arg],
    );
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let sym = fs::read_to_string(dir.join("pong.sym")).unwrap();
    for label in ["Phase6", "ObjActor", "SpriteTiles", "wOAM", "hDMA"] {
        assert!(sym.contains(label), "no {label} in the .sym");
    }
}

/// Review rv121: a build that fails leaves no output of an earlier build
/// at `--out`, so a stale ROM, `.sym`, `.map` or layout map is never read
/// as this game's (07 ▸ Verbs, `ldh build`).
#[test]
fn a_failed_build_leaves_no_earlier_outputs_at_out() {
    let Some(bin) = gbcli() else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    let dir = scratch("stale");
    let game = dir.join("g.ldh");
    let rom = dir.join("g.gb");
    let (game_arg, rom_arg) = (game.display().to_string(), rom.display().to_string());
    fs::write(
        &game,
        "game G { target: dmg, edition: 1 }\nvar x: u8 = 0\nscene S {\n  loop { x += 1\n wait 1 }\n}\nstart S\n",
    )
    .unwrap();
    let out = ldh(&bin, &["build", &game_arg, "--out", &rom_arg]);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let outputs = ["g.gb", "g.sym", "g.map", "g.layout.json"].map(|f| dir.join(f));
    // gbcli may not write a `.map` beside the ROM; one there is stale too.
    fs::write(&outputs[2], "stale").unwrap();
    for f in &outputs {
        assert!(f.exists(), "{}", f.display());
    }
    // The same game drawing a sprite whose art is missing fails to build.
    fs::write(
        &game,
        "game G { target: dmg, edition: 1 }
sprite dot 8x8 (d)
actor B 8x8 sprite dot {
  every frame { pos.x += 1 }
}
scene S {
  spawn B(pos: (8, 8))
  loop { wait 1 }
}
start S
",
    )
    .unwrap();
    let out = ldh(&bin, &["build", &game_arg, "--out", &rom_arg]);
    assert_eq!(out.status.code(), Some(4));
    for f in &outputs {
        assert!(!f.exists(), "a stale {} stays", f.display());
    }
}

/// The pixel text of a background in `#ffffff` and `#c0c0c0` alone, the
/// art whose stretched rule guesses (the shade table ▸ the correction to
/// What today does): every gray but white lies past the dark end.
fn stretched_pixels() -> String {
    let rows: String = (0..8).map(|_| "11222222\n").collect();
    format!("format gbcli-pixels 1\nsize 8 8\ncolor 1 #ffffff\ncolor 2 #c0c0c0\nrows 0 0\n{rows}")
}

/// `game` with the pixel-text `pic.pixels` beside it, written under
/// `dir`, and built with the gbcli at `bin`: its stdout, as `--json`
/// answers when `json`, else the text summary.
fn build_stretched(bin: &Path, dir: &Path, game: &str, json: bool) -> String {
    fs::write(dir.join("pic.pixels"), stretched_pixels()).unwrap();
    let game_path = dir.join("g.ldh");
    fs::write(&game_path, game).unwrap();
    let rom_arg = dir.join("g.gb").display().to_string();
    let game_arg = game_path.display().to_string();
    let out = if json {
        ldh(bin, &["build", &game_arg, "--out", &rom_arg, "--json"])
    } else {
        ldh(bin, &["build", &game_arg, "--out", &rom_arg])
    };
    let stdout = String::from_utf8_lossy(&out.stdout).into_owned();
    assert!(
        out.status.success(),
        "{stdout}\n{}",
        String::from_utf8_lossy(&out.stderr)
    );
    stdout
}

/// `ldh build --json` ends with every color a `shade` pin can move and what
/// decided them (the shade table ▸ 4): the art's, and each palette's hex
/// entries — this palette is grays, which it never carries — pinned colors
/// marked, every time.
#[test]
fn build_json_carries_every_shade_the_rule_decided() {
    let Some(bin) = gbcli() else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    let stdout = build_stretched(
        &bin,
        &scratch("shades-json"),
        "game G { target: dmg, edition: 1 }
palette normal (white, lightgray, darkgray, black)
picture pic 8x8 from \"pic.pixels\"
scene S {
  wait 1
}
start S
",
        true,
    );
    let v: serde_json::Value = serde_json::from_str(stdout.trim()).unwrap();
    let rows = v["result"]["shades"].as_array().expect("shades");
    let read: Vec<(&str, &str, &str)> = rows
        .iter()
        .map(|r| {
            (
                r["color"].as_str().unwrap(),
                r["shade"].as_str().unwrap(),
                r["rule"].as_str().unwrap(),
            )
        })
        .collect();
    assert_eq!(
        read,
        [
            // The art's colors: this palette's entries are grays, which
            // went to gbcli as its known gray colors, and their answers are
            // discarded by the byte the palette builds, so the listing
            // leaves them out (review rv227 F1, F2; a hex entry is carried,
            // rv232 F2). A color prints as the hardware shows its RGB555 (a
            // 5-bit channel drawn as `(x << 3) | (x >> 2)`), which
            // truncates back to the same color, so a pasted line pins it.
            ("#c6c6c6", "black", "stretched"),
            ("#ffffff", "white", "stretched"),
        ]
    );
}

/// The text build ends with the colors the rule had to guess, as lines
/// ready to paste back as `shade` pins, only when the stretched or
/// nearest rule decided something (the shade table ▸ 4): a game drawn in
/// one known palette has made its choice, so its build stays quiet.
#[test]
fn build_lists_the_shades_the_rule_guessed_and_a_known_palette_stays_quiet() {
    let Some(bin) = gbcli() else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    let dir = scratch("shades-listing");
    let stdout = build_stretched(
        &bin,
        &dir,
        "game G { target: dmg, edition: 1 }
palette normal (white, lightgray, darkgray, black)
picture pic 8x8 from \"pic.pixels\"
scene S {
  wait 1
}
start S
",
        false,
    );
    assert_eq!(
        stdout,
        format!(
            "built {rom}\n  symbols {sym}\n  layout  {lay}\n\
             \nshades chosen automatically (pin any of these to keep it):\n\
             \x20\x20shade #c6c6c6 black   // stretched\n\
             \x20\x20shade #ffffff white   // stretched\n",
            rom = dir.join("g.gb").display(),
            sym = dir.join("g.sym").display(),
            lay = dir.join("g.layout.json").display(),
        ),
        "{stdout}\ndir is {dir:?}"
    );

    // A picture in one known palette's color: the rule maps it, which is
    // no guess, so the build says nothing beyond its summary — and the
    // json still carries the one decided color.
    let known = scratch("shades-known");
    fs::write(
        known.join("pic.pixels"),
        "format gbcli-pixels 1\nsize 8 8\ncolor 1 #aaaaaa\nrows 0 0\n11111111\n11111111\n11111111\n11111111\n11111111\n11111111\n11111111\n11111111\n",
    )
    .unwrap();
    fs::write(
        known.join("g.ldh"),
        "game G { target: dmg, edition: 1 }\npicture pic 8x8 from \"pic.pixels\"\nscene S {\n  wait 1\n}\nstart S\n",
    )
    .unwrap();
    let rom = known.join("g.gb").display().to_string();
    let out = ldh(
        &bin,
        &["build", &known.display().to_string(), "--out", &rom],
    );
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let stdout = String::from_utf8_lossy(&out.stdout).into_owned();
    assert!(
        !stdout.contains("shades chosen automatically"),
        "a known palette's build stays quiet: {stdout}"
    );
}

/// A pinned color is left out of the text listing — it was not guessed —
/// and marked `pinned` in the json.
#[test]
fn a_pinned_color_is_left_out_of_the_listing_and_marked_in_json() {
    let Some(bin) = gbcli() else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    let dir = scratch("shades-pinned");
    let game = "game G { target: dmg, edition: 1 }
shade #c0c0c0 lightgray
palette normal (white, lightgray, darkgray, black)
picture pic 8x8 from \"pic.pixels\"
scene S {
  wait 1
}
start S
";
    let stdout = build_stretched(&bin, &dir, game, false);
    assert!(
        stdout.contains("shades chosen automatically"),
        "the other colors were still guessed: {stdout}"
    );
    assert!(
        !stdout.contains("#c6c6c6"),
        "a pinned color is not listed: {stdout}"
    );
    let stdout = build_stretched(&bin, &dir, game, true);
    let v: serde_json::Value = serde_json::from_str(stdout.trim()).unwrap();
    let pinned = v["result"]["shades"]
        .as_array()
        .expect("shades")
        .iter()
        .find(|r| r["color"] == "#c6c6c6")
        .expect("the pinned color is in the json");
    assert_eq!(pinned["shade"], "lightgray");
    assert_eq!(pinned["rule"], "pinned");
}
