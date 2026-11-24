//! A picture's tiles are a plan unit in a banked game and bank 1 data in
//! an unbanked one, not ROM0 data (leaf tGcOM4; 09 Revision 1800): the
//! rogue's two 48x48 poses (62 tiles, 1,010 bytes with the routine that
//! copies them) overflowed ROM0 by 87 bytes. `PicturesInit`, the copy,
//! maps the tiles' bank around it. Each case needs gbcli (`LDH_GBCLI`);
//! without one it says so and passes.

use std::path::{Path, PathBuf};
use std::process::Command;

use crate::rv102_probes::gbcli;

/// A 32x16 picture of eight different tiles.
fn pixels() -> String {
    let mut rows = String::new();
    for y in 0..16usize {
        for x in 0..32usize {
            let tile = (y / 8) * 4 + x / 8;
            let on = match tile % 4 {
                0 => x % 8 == y % 8,
                1 => (x % 8 + y % 8) % 2 == 0,
                2 => x % 8 < 4,
                _ => y % 8 < 4,
            };
            rows.push(if on { '3' } else { '.' });
        }
        rows.push('\n');
    }
    format!("format gbcli-pixels 1\nsize 32 16\ncolor . #ffffff\ncolor 3 #000000\nrows 0 0\n{rows}")
}

fn folder(name: &str, source: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("picture-tiles-banked")
        .join(name);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join(".gbcli")).unwrap();
    std::fs::write(dir.join("pic.pixels"), pixels()).unwrap();
    std::fs::write(dir.join("g.ldh"), source).unwrap();
    dir
}

fn ldh(dir: &Path, bin: &Path, args: &[&str]) -> (Option<i32>, String) {
    let o = Command::new(env!("CARGO_BIN_EXE_ldh"))
        .args(args)
        .current_dir(dir)
        .env("LDH_GBCLI", bin)
        .output()
        .unwrap();
    let out = format!(
        "{}{}",
        String::from_utf8_lossy(&o.stdout),
        String::from_utf8_lossy(&o.stderr)
    );
    (o.status.code(), out)
}

/// The bank the build's symbol file puts `label` in.
fn bank_of(dir: &Path, label: &str) -> Option<u16> {
    let sym = std::fs::read_to_string(dir.join("build/g.sym")).ok()?;
    sym.lines().find_map(|l| {
        let (at, name) = l.split_once(' ')?;
        (name.trim() == label).then(|| u16::from_str_radix(at.split(':').next()?, 16).ok())?
    })
}

const SMALL: &str = "game G { target: dmg, edition: 1 }
picture pic 32x16 from \"pic.pixels\"
scene S {
  blit(pic, 2, 3)
  loop { yield }
}
start S
test T \"the picture is drawn\" {
  tick 3
}
";

/// 28 tables of 1 KB, the first 14 read by R alone and the rest by S
/// alone, so the game is banked (rv215_probes.rs).
fn banked_game() -> String {
    let mut src = String::new();
    let (mut r, mut s) = (String::new(), String::new());
    for j in 0..28u64 {
        let values: Vec<String> = (0..256u64)
            .map(|k| ((j * 2_654_435 + k * 40_503 + 17) % 2_000_000_000).to_string())
            .collect();
        src.push_str(&format!("let T{j}: u32[256] = [{}]\n", values.join(", ")));
        let to = if j < 14 { &mut r } else { &mut s };
        to.push_str(&format!("    g = T{j}[i]\n"));
    }
    format!(
        "game G {{ target: dmg, edition: 1 }}
picture pic 32x16 from \"pic.pixels\"
var g: u32 = 0
var i: u8 = 0
{src}scene S {{
  loop {{
{s}    i +%= 1
    yield
  }}
}}
scene R {{
  blit(pic, 2, 3)
  loop {{
{r}    i +%= 37
    if i == 111 {{ goto S }}
    yield
  }}
}}
start R
test T \"the picture is drawn\" {{
  tick 3
}}
"
    )
}

#[test]
fn an_unbanked_games_picture_tiles_are_bank_1_data() {
    let Some(bin) = gbcli() else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    let dir = folder("unbanked", SMALL);
    let (code, out) = ldh(&dir, &bin, &["build", "g.ldh"]);
    assert_eq!(code, Some(0), "{out}");
    assert_eq!(bank_of(&dir, "PictureTiles"), Some(1), "{out}");
    let (code, out) = ldh(&dir, &bin, &["test", "g.ldh", "--on", "both"]);
    assert_eq!(code, Some(0), "{out}");
    assert!(out.contains("interp: pass, rom: pass"), "{out}");
}

#[test]
fn a_banked_games_picture_tiles_are_a_plan_unit_and_the_picture_is_drawn() {
    let Some(bin) = gbcli() else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    let dir = folder("banked", &banked_game());
    let (code, out) = ldh(&dir, &bin, &["build", "g.ldh"]);
    assert_eq!(code, Some(0), "{out}");
    let len = std::fs::metadata(dir.join("build/g.gb")).unwrap().len();
    assert!(len > 32 * 1024, "{len} bytes: not banked");
    let tiles = bank_of(&dir, "PictureTiles");
    assert!(tiles.is_some_and(|b| b >= 1), "PictureTiles in {tiles:?}");
    let (code, out) = ldh(&dir, &bin, &["test", "g.ldh", "--on", "both"]);
    assert_eq!(code, Some(0), "{out}");
    assert!(out.contains("interp: pass, rom: pass"), "{out}");
}
