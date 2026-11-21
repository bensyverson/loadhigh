//! Leaf YugxXJ (06 Revision 1235): a variable font's says, picked texts
//! and glyph tables stay out of ROM0. Each site's descriptor goes with the
//! code that steps it, a glyph table to bank 1 in a game that switches no
//! bank, and `TextMarks` is one loop whatever the sites, so a dialog game
//! of a 200-glyph font and 40 picked says leaves most of ROM0 free.

use std::path::{Path, PathBuf};
use std::process::Command;

use crate::rv102_probes::gbcli;

/// The glyphs of [`font`]: `n` CJK ideographs from U+4E00.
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
        .join("var-rom0")
        .join(name);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("assets/fonts")).unwrap();
    std::fs::create_dir_all(dir.join(".gbcli")).unwrap();
    std::fs::write(dir.join("assets/fonts/talk.yaff"), font).unwrap();
    std::fs::write(dir.join("f.ldh"), source).unwrap();
    dir
}

/// `ldh` with `args` in `dir`: the exit code and stdout and stderr.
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

/// The bank of `label` in the `.sym` beside `rom`.
fn bank_of(rom: &Path, label: &str) -> Option<u16> {
    let sym = std::fs::read_to_string(rom.with_extension("sym")).ok()?;
    sym.lines().find_map(|l| {
        let (at, name) = l.split_once(' ')?;
        (name.trim() == label).then(|| u16::from_str_radix(at.split(':').next()?, 16).ok())?
    })
}

/// `says` picked says of two values each in a font of `glyphs` glyphs,
/// and two says that type every glyph, so the table holds them all.
fn dialog_game(glyphs: usize, says: usize) -> String {
    let cs = chars(glyphs);
    let line = |k: usize, v: usize| -> String {
        let s: String = (0..12).map(|j| cs[(k * 13 + v * 7 + j) % glyphs]).collect();
        let (a, b) = s.split_at(s.char_indices().nth(6).unwrap().0);
        format!("{a} {b}")
    };
    let mut lets = String::new();
    let mut body = String::new();
    for k in 0..says {
        lets.push_str(&format!(
            "let L{k} = [\"{}\", \"{}\"]\n",
            line(k, 0),
            line(k, 1)
        ));
        body.push_str(&format!("  await say L{k}[lang]\n"));
    }
    let all: String = cs.iter().collect();
    let half = all.char_indices().nth(glyphs / 2).unwrap().0;
    body.push_str(&format!("  await say \"{}\"\n", &all[..half]));
    body.push_str(&format!("  await say \"{}\"\n", &all[half..]));
    format!(
        "game F {{ target: dmg, edition: 1 }}
font talk variable from \"assets/fonts/talk.yaff\"
var lang: u8 = 0
{lets}scene S {{
  messages rows 2 at row 16 font talk
{body}  loop {{ yield }}
}}
start S
"
    )
}

/// Criterion RhO: 40 picked says of two values in a 200-glyph font leave
/// most of ROM0 free, as `ldh budget --json` reads the build's `.map`
/// (14,768 bytes before this leaf, 6,974 after, so 8,000 leaves a
/// margin and still half of ROM0 free).
#[test]
fn forty_picked_says_in_a_200_glyph_font_leave_most_of_rom0_free() {
    let Some(bin) = gbcli() else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    let dir = folder("forty", &font(200), &dialog_game(200, 40));
    let (code, out) = ldh(&dir, &bin, &["budget", "f.ldh", "--json"]);
    assert_eq!(code, Some(0), "{out}");
    let v: serde_json::Value =
        serde_json::from_str(out.trim()).unwrap_or_else(|e| panic!("{e}: {out}"));
    let banks = v["result"]["rom"]["banks"].as_array().unwrap();
    let rom0 = banks.iter().find(|b| b["bank"] == 0).unwrap();
    let used = rom0["used"].as_u64().unwrap();
    assert!(
        used <= 8_000,
        "ROM0 holds {used} bytes: {}",
        v["result"]["rom"]
    );
    assert_eq!(v["result"]["layout"], "mbc5", "{v}");
    assert_eq!(
        banks.len(),
        2,
        "ROM0 and bank 1 alone: {}",
        v["result"]["rom"]
    );
}

const SMALL: &str = "game F { target: dmg, edition: 1 }
font talk variable from \"assets/fonts/talk.yaff\"
let LINES = [\"\u{4e00}\u{4e01} \u{4e02}\", \"\u{4e03}\u{4e04}\"]
var lang: u8 = 1
var done: u8 = 0
scene S {
  messages rows 2 at row 16 font talk
  await say LINES[lang] speed 1
  await say \"\u{4e05}\u{4e06}\" speed max
  done = 1
  loop { yield }
}
start S
test T \"two says\" {
  tick 6
  screen \"a.png\"
  press a
  tick 1
  tick 1
  screen \"b.png\"
  press a
  tick 1
  tick 1
  expect done == 1
}
";

/// In a game that switches no bank, a variable font's say's descriptor
/// goes with its script to bank 1, and the glyph table to bank 1, which
/// is always mapped; a picked say that nothing shows as a stored text
/// keeps no stored text's descriptor. Both sides still agree.
#[test]
fn an_unbanked_games_var_say_data_is_in_bank_1_and_agrees() {
    let Some(bin) = gbcli() else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    let dir = folder("small", &font(8), SMALL);
    let (code, out) = ldh(&dir, &bin, &["build", "f.ldh", "--out", "build/f.gb"]);
    assert_eq!(code, Some(0), "{out}");
    let rom = dir.join("build/f.gb");
    for label in ["TwDesc0", "TwDesc1", "TwDesc2", "VarFont0", "TwZeros"] {
        assert_eq!(bank_of(&rom, label), Some(1), "{label}");
    }
    assert_eq!(bank_of(&rom, "TextMarks"), Some(0));
    assert_eq!(bank_of(&rom, "TextDescs"), None, "no stored text is shown");
    let (code, out) = ldh(&dir, &bin, &["test", "f.ldh", "--on", "both", "--json"]);
    assert_eq!(code, Some(0), "{out}");
    let v: serde_json::Value =
        serde_json::from_str(out.trim()).unwrap_or_else(|e| panic!("{e}: {out}"));
    for t in v["result"]["tests"].as_array().unwrap() {
        assert_eq!(t["status"], "pass", "{v}");
        assert_eq!(t["rom"]["status"], "pass", "{v}");
    }
}

/// A game past 32 KB of tables, so it is banked, that starts in scene R
/// and goes to S, which types a picked say in a variable font, each
/// scene reading 14 KB of tables only it reads, so each has a bank of its
/// own: the say's descriptors go to the bank of S's script, which S's
/// start maps in place of R's, and the glyph table stays in ROM0, which
/// every bank sees. Both sides agree on every screen.
#[test]
fn a_banked_games_var_say_is_read_from_its_scripts_bank_and_agrees() {
    let Some(bin) = gbcli() else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    let mut src = String::new();
    let (mut reads, mut s_reads) = (String::new(), String::new());
    for j in 0..28u64 {
        let values: Vec<String> = (0..256u64)
            .map(|k| ((j * 2_654_435 + k * 40_503 + 17) % 2_000_000_000).to_string())
            .collect();
        src.push_str(&format!("let T{j}: u32[256] = [{}]\n", values.join(", ")));
        let to = if j < 14 { &mut reads } else { &mut s_reads };
        to.push_str(&format!("  g = T{j}[i]\n"));
    }
    let reads = reads.replace("  g = ", "    g = ");
    let game = SMALL
        .replace(
            "var done: u8 = 0\n",
            &format!("var done: u8 = 0\nvar g: u32 = 0\nvar i: u8 = 0\n{src}"),
        )
        .replace(
            "  messages rows 2 at row 16 font talk\n",
            &format!("  messages rows 2 at row 16 font talk\n{s_reads}"),
        )
        .replace("test T \"two says\" {\n", "test T \"two says\" {\n  tick 4\n")
        .replace(
            "  done = 1\n  loop { yield }\n}\nstart S\n",
            &format!(
                "  done = 1\n  loop {{ yield }}\n}}\nscene R {{\n  loop {{\n{reads}    i +%= 37\n    if i == 111 {{ goto S }}\n    yield\n  }}\n}}\nstart R\n"
            ),
        );
    let dir = folder("banked", &font(8), &game);
    let (code, out) = ldh(&dir, &bin, &["build", "f.ldh", "--out", "build/f.gb"]);
    assert_eq!(code, Some(0), "{out}");
    let rom = dir.join("build/f.gb");
    let len = std::fs::metadata(&rom).unwrap().len();
    assert!(len > 32 * 1024, "{len} bytes: not banked");
    let script = bank_of(&rom, "S0_B0").expect("S's script's entry");
    let other = bank_of(&rom, "S1_B0").expect("R's script's entry");
    assert!(
        script >= 1 && script != other,
        "S's script in bank {script}, R's {other}"
    );
    for label in ["TwDesc0", "TwDesc1", "TwDesc2"] {
        assert_eq!(bank_of(&rom, label), Some(script), "{label}");
    }
    assert_eq!(bank_of(&rom, "VarFont0"), Some(0));
    let (code, out) = ldh(&dir, &bin, &["test", "f.ldh", "--on", "both", "--json"]);
    assert_eq!(code, Some(0), "{out}");
    let v: serde_json::Value =
        serde_json::from_str(out.trim()).unwrap_or_else(|e| panic!("{e}: {out}"));
    for t in v["result"]["tests"].as_array().unwrap() {
        assert_eq!(t["status"], "pass", "{v}");
        assert_eq!(t["rom"]["status"], "pass", "{v}");
    }
}
