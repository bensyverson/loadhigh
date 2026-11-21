//! Review rv215 of bfa59725 (variable-font says' descriptors and glyph
//! tables out of ROM0, `hTwMarked`): probes of the cases its own tests
//! leave out, two scenes in two banks that each type a variable-font say,
//! one of them through a task both scenes await.

use std::path::{Path, PathBuf};
use std::process::Command;

use crate::rv102_probes::gbcli;

fn chars(n: usize) -> Vec<char> {
    (0..n as u32)
        .map(|i| char::from_u32(0x4E00 + i).unwrap())
        .collect()
}

/// A variable font of `n` glyphs 3 to 8 px wide, a 3 px space and ▼.
fn font(n: usize) -> String {
    let mut s = String::from("name: talk\n");
    for (i, c) in chars(n).into_iter().enumerate() {
        let w = 3 + i % 6;
        s.push_str(&format!("\nu+{:04x}:\n", c as u32));
        for r in 0..8usize {
            let bits = ((0x9D ^ (r * 37) ^ (i * 11)) & 0xFF) | 0x80;
            let row: String = (0..w)
                .map(|x| if bits & (0x80 >> x) != 0 { '@' } else { '.' })
                .collect();
            s.push_str(&format!("    {row}\n"));
        }
    }
    s.push_str(&format!("\nu+0020:\n{}", "    ...\n".repeat(8)));
    s.push_str(&format!("\nu+25bc:\n{}", "    .@@@@@@.\n".repeat(8)));
    s
}

fn folder(name: &str, font: &str, source: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("rv215")
        .join(name);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("assets/fonts")).unwrap();
    std::fs::create_dir_all(dir.join(".gbcli")).unwrap();
    std::fs::write(dir.join("assets/fonts/talk.yaff"), font).unwrap();
    std::fs::write(dir.join("f.ldh"), source).unwrap();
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

fn bank_of(rom: &Path, label: &str) -> Option<u16> {
    let sym = std::fs::read_to_string(rom.with_extension("sym")).ok()?;
    sym.lines().find_map(|l| {
        let (at, name) = l.split_once(' ')?;
        (name.trim() == label).then(|| u16::from_str_radix(at.split(':').next()?, 16).ok())?
    })
}

/// 28 tables of 1 KB, the first 14 read by R alone and the rest by S
/// alone, so the game is banked and each scene has a bank of its own.
fn tables() -> (String, String, String) {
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
    (src, r, s)
}

/// Builds `game`, reports the banks of `labels`, and runs its tests on
/// both sides, each of which must pass.
fn build_and_agree(name: &str, game: &str, labels: &[&str]) -> Vec<(String, Option<u16>)> {
    let bin = gbcli().expect("gbcli");
    let dir = folder(name, &font(8), game);
    let (code, out) = ldh(&dir, &bin, &["build", "f.ldh", "--out", "build/f.gb"]);
    assert_eq!(code, Some(0), "{out}");
    let rom = dir.join("build/f.gb");
    let len = std::fs::metadata(&rom).unwrap().len();
    assert!(len > 32 * 1024, "{len} bytes: not banked");
    let banks: Vec<(String, Option<u16>)> = labels
        .iter()
        .map(|l| (l.to_string(), bank_of(&rom, l)))
        .collect();
    let (code, out) = ldh(&dir, &bin, &["test", "f.ldh", "--on", "both", "--json"]);
    assert_eq!(code, Some(0), "banks {banks:?}: {out}");
    let v: serde_json::Value =
        serde_json::from_str(out.trim()).unwrap_or_else(|e| panic!("{e}: {out}"));
    for t in v["result"]["tests"].as_array().unwrap() {
        assert_eq!(t["status"], "pass", "banks {banks:?}: {v}");
        assert_eq!(t["rom"]["status"], "pass", "banks {banks:?}: {v}");
    }
    banks
}

const HEAD: &str = "game F { target: dmg, edition: 1 }
font talk variable from \"assets/fonts/talk.yaff\"
let LINES = [\"\u{4e00}\u{4e01} \u{4e02}\", \"\u{4e03}\u{4e04}\"]
let MORE = [\"\u{4e05}\u{4e06}\", \"\u{4e07} \u{4e01}\"]
var lang: u8 = 1
var done: u8 = 0
var g: u32 = 0
var i: u8 = 0
";

/// R types a picked say and S another, each scene in its own bank, so two
/// variable-font says' descriptors lie in two banks: each is read only
/// with its own bank mapped, and both sides agree on every screen.
#[test]
fn two_scenes_in_two_banks_each_type_a_var_say_and_agree() {
    if gbcli().is_none() {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    }
    let (src, r, s) = tables();
    let game = format!(
        "{HEAD}{src}scene S {{
  messages rows 2 at row 16 font talk
  if lang == 9 {{
{s}  }}
  await say MORE[lang] speed 1
  done = 1
  loop {{ yield }}
}}
scene R {{
  messages rows 2 at row 16 font talk
  await say LINES[lang] speed 1
  loop {{
{r}    i +%= 37
    if i == 111 {{ goto S }}
    yield
  }}
}}
start R
test T \"two banks\" {{
  tick 6
  screen \"a.png\"
  press a
  tick 1
  tick 1
  tick 8
  screen \"b.png\"
  tick 6
  screen \"c.png\"
  press a
  tick 1
  tick 1
  expect done == 1
}}
"
    );
    let banks = build_and_agree(
        "two-banks",
        &game,
        &[
            "S0_B0",
            "S1_B0",
            "TwDesc0",
            "TwDesc1",
            "VarFont0",
            "TextMarks",
        ],
    );
    eprintln!("{banks:?}");
    let at = |l: &str| banks.iter().find(|(n, _)| n == l).unwrap().1;
    assert_ne!(at("S0_B0"), at("S1_B0"), "{banks:?}");
}

/// A task that types a variable-font say, awaited by two scenes in two
/// banks: its site is stepped from both scenes' scripts (or a routine),
/// so its descriptor must be readable from both, and both sides agree.
#[test]
fn a_task_awaited_from_two_banked_scenes_types_its_var_say_and_agrees() {
    if gbcli().is_none() {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    }
    let (src, r, s) = tables();
    let game = format!(
        "{HEAD}{src}task speak() {{
  await say LINES[lang] speed 1
}}
scene S {{
  messages rows 2 at row 16 font talk
  if lang == 9 {{
{s}  }}
  await speak()
  done = 1
  loop {{ yield }}
}}
scene R {{
  messages rows 2 at row 16 font talk
  await speak()
  loop {{
{r}    i +%= 37
    if i == 111 {{ goto S }}
    yield
  }}
}}
start R
test T \"one task, two banks\" {{
  tick 6
  screen \"a.png\"
  press a
  tick 1
  tick 1
  tick 8
  screen \"b.png\"
  tick 6
  screen \"c.png\"
  press a
  tick 1
  tick 1
  expect done == 1
}}
"
    );
    let banks = build_and_agree(
        "task",
        &game,
        &[
            "S0_B0", "S1_B0", "TwDesc0", "TwDesc1", "TwDesc2", "VarFont0",
        ],
    );
    eprintln!("{banks:?}");
}

fn copy_dir(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for e in std::fs::read_dir(from).unwrap() {
        let e = e.unwrap();
        let dst = to.join(e.file_name());
        if e.file_type().unwrap().is_dir() {
            copy_dir(&e.path(), &dst);
        } else {
            std::fs::copy(e.path(), dst).unwrap();
        }
    }
}

/// The adventure (examples/adventure) made banked: Gate and Well each
/// read 14 KB of tables only they read, in a branch never taken, so each
/// has a bank of its own and every say, dialog and menu descriptor of the
/// two scenes lies in a different bank, with the save's restore, the
/// variable and fixed fonts, and scene changes back and forth between the
/// banks. Its eight tests must still agree on both sides.
#[test]
#[ignore = "pre-release: builds and runs the whole adventure on both sides, about 30 s"]
fn prerelease_the_adventure_banked_by_two_scenes_tables_agrees_on_both_sides() {
    let Some(bin) = gbcli() else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    let ex = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/adventure");
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("rv215")
        .join("adventure");
    let _ = std::fs::remove_dir_all(&dir);
    copy_dir(&ex, &dir);
    std::fs::create_dir_all(dir.join(".gbcli")).unwrap();
    let src = std::fs::read_to_string(dir.join("adventure.ldh")).unwrap();
    let (tables, gate, well) = tables();
    let src = src
        .replace(
            "var has_key: bool = false\n",
            &format!("var has_key: bool = false\nvar g: u32 = 0\nvar i: u8 = 0\n{tables}"),
        )
        .replace(
            "  show_room(GATE[lang])\n  await say GATE_SHUT[lang]\n",
            &format!("  show_room(GATE[lang])\n  if lang == 9 {{\n{gate}  }}\n  await say GATE_SHUT[lang]\n"),
        )
        .replace(
            "  show_room(WELL[lang])\n  await say WELL_DARK[lang]\n",
            &format!("  show_room(WELL[lang])\n  if lang == 9 {{\n{well}  }}\n  await say WELL_DARK[lang]\n"),
        );
    std::fs::write(dir.join("adventure.ldh"), &src).unwrap();
    let (code, out) = ldh(
        &dir,
        &bin,
        &["build", "adventure.ldh", "--out", "build/a.gb"],
    );
    assert_eq!(code, Some(0), "{out}");
    let rom = dir.join("build/a.gb");
    let len = std::fs::metadata(&rom).unwrap().len();
    assert!(len > 32 * 1024, "{len} bytes: not banked");
    let sym = std::fs::read_to_string(rom.with_extension("sym")).unwrap();
    let placed: Vec<&str> = sym
        .lines()
        .filter(|l| {
            let n = l.split_once(' ').map_or("", |x| x.1);
            (n.starts_with("TwDesc") && !n.contains('.')) || n.ends_with("_B0") || n == "VarFont0"
        })
        .collect();
    eprintln!("{placed:?}");
    let banks: std::collections::BTreeSet<&str> = placed
        .iter()
        .filter(|l| l.contains("TwDesc"))
        .map(|l| &l[..2])
        .collect();
    assert!(banks.len() >= 2, "descriptors in one bank only: {placed:?}");
    let (code, out) = ldh(
        &dir,
        &bin,
        &["test", "adventure.ldh", "--on", "both", "--json"],
    );
    assert_eq!(code, Some(0), "{placed:?}: {out}");
    let v: serde_json::Value =
        serde_json::from_str(out.trim()).unwrap_or_else(|e| panic!("{e}: {out}"));
    let tests = v["result"]["tests"].as_array().unwrap();
    assert_eq!(tests.len(), 8, "{v}");
    for t in tests {
        assert_eq!(t["status"], "pass", "{v}");
        assert_eq!(t["rom"]["status"], "pass", "{v}");
    }
}
