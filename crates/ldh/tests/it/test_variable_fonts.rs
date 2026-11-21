//! Leaf Wd6vYo: a message box in a variable font through `ldh`. The run
//! converts the font's glyphs through gbcli (ldh-assets sends a variable
//! font too), hands their widths and rows to the interpreter's placement,
//! and the say types, waits on ▼ and ends on A under `ldh test`.

use std::path::{Path, PathBuf};
use std::process::Command;

use crate::rv102_probes::gbcli;

/// `talk`'s glyphs: each key, its rows (one string a row, its length the
/// glyph's width).
const GLYPHS: [(&str, &str); 4] = [
    ("u+0020", "..."),
    ("'H'", "@...@."),
    ("'I'", "@."),
    ("'\u{25BC}'", ".@@@@@@."),
];

fn yaff() -> String {
    let mut s = String::from("name: talk\n");
    for (key, row) in GLYPHS {
        s.push_str(&format!("\n{key}:\n"));
        for _ in 0..8 {
            s.push_str(&format!("    {row}\n"));
        }
    }
    s
}

const SOURCE: &str = "game F { target: dmg, edition: 1 }
font talk variable from \"assets/fonts/talk.yaff\"
var done: u8 = 0
scene S {
  messages rows 2 at row 16 font talk
  await say \"HI HI\" speed max
  done = 1
  loop { yield }
}
start S
test T \"a say in a variable font\" {
  tick 2
  expect done == 0
  press a
  tick 1
  expect done == 1
}
";

fn game(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("test-variable-fonts")
        .join(name);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("assets/fonts")).unwrap();
    std::fs::create_dir_all(dir.join(".gbcli")).unwrap();
    std::fs::write(dir.join("assets/fonts/talk.yaff"), yaff()).unwrap();
    std::fs::write(dir.join("f.ldh"), SOURCE).unwrap();
    dir
}

#[test]
fn a_say_in_a_variable_font_runs_under_ldh_test() {
    let Some(bin) = gbcli() else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    let dir = game("interp");
    let o = Command::new(env!("CARGO_BIN_EXE_ldh"))
        .args(["test", "f.ldh", "--json"])
        .current_dir(&dir)
        .env("LDH_GBCLI", &bin)
        .output()
        .unwrap();
    let out = format!(
        "{}{}",
        String::from_utf8_lossy(&o.stdout),
        String::from_utf8_lossy(&o.stderr)
    );
    assert_eq!(o.status.code(), Some(0), "{out}");
    let v: serde_json::Value =
        serde_json::from_str(out.trim()).unwrap_or_else(|e| panic!("{e}: {out}"));
    assert_eq!(v["result"]["tests"][0]["status"], "pass", "{v}");
}

/// `ldh test --on both` on `source` in a game folder holding talk: every
/// test passes on the interpreter and on the ROM, which agree tick by tick
/// and on every `screen`'s cells and owned tiles' pixels.
fn passes_on_both(name: &str, source: &str) {
    let Some(bin) = gbcli() else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    let dir = game(name);
    std::fs::write(dir.join("f.ldh"), source).unwrap();
    let o = Command::new(env!("CARGO_BIN_EXE_ldh"))
        .args(["test", "f.ldh", "--on", "both", "--json"])
        .current_dir(&dir)
        .env("LDH_GBCLI", &bin)
        .output()
        .unwrap();
    let out = format!(
        "{}{}",
        String::from_utf8_lossy(&o.stdout),
        String::from_utf8_lossy(&o.stderr)
    );
    assert_eq!(o.status.code(), Some(0), "{out}");
    let v: serde_json::Value =
        serde_json::from_str(out.trim()).unwrap_or_else(|e| panic!("{e}: {out}"));
    for t in v["result"]["tests"].as_array().unwrap() {
        assert_eq!(t["status"], "pass", "{v}");
        assert_eq!(t["rom"]["status"], "pass", "{v}");
    }
}

/// Criterion YPT at `max`: the page is drawn as fast as each tick allows,
/// ▼ waits, and A ends the say, on both.
#[test]
fn a_say_in_a_variable_font_at_max_agrees_on_both() {
    passes_on_both(
        "max",
        &SOURCE.replace(
            "  tick 2\n  expect done == 0\n",
            "  tick 2\n  screen \"max.png\"\n  expect done == 0\n",
        ),
    );
}

/// Leaf HEMi8c (06 Revisions 1173 and 1210): `speed max` in a narrow font,
/// about 13 letters to a tick, fits the frame on the ROM. Sixteen words of
/// `HIHIHI`, paged by A every 10 ticks: no tick overruns.
#[test]
fn a_variable_font_at_max_fits_the_frame() {
    let Some(bin) = gbcli() else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    let dir = game("measure");
    let text = vec!["HIHIHI"; 16].join(" ");
    let source = format!(
        "game F {{ target: dmg, edition: 1 }}
font talk variable from \"assets/fonts/talk.yaff\"
scene S {{
  messages rows 2 at row 16 font talk
  loop {{
    await say \"{text}\" speed max
  }}
}}
start S
"
    );
    std::fs::write(dir.join("f.ldh"), source).unwrap();
    let keys: Vec<String> = (1..10)
        .flat_map(|i| [format!("A@{}", 10 * i), format!("-A@{}", 10 * i + 1)])
        .collect();
    let o = Command::new(env!("CARGO_BIN_EXE_ldh"))
        .args(["measure", "f.ldh", "--logic-ticks", "100", "--json"])
        .args(["--keys", &keys.join(" ")])
        .current_dir(&dir)
        .env("LDH_GBCLI", &bin)
        .output()
        .unwrap();
    let out = String::from_utf8_lossy(&o.stdout);
    assert_eq!(o.status.code(), Some(0), "{out}");
    let v: serde_json::Value =
        serde_json::from_str(out.trim()).unwrap_or_else(|e| panic!("{e}: {out}"));
    let scene = &v["result"]["scenes"][0];
    assert_eq!(scene["overran"], 0, "{v}");
    assert!(scene["worst"]["m"].as_u64().unwrap() < 17_556, "{v}");
}

/// Twelve words of 24 px: five to a 144 px line, so two pages of a two-row
/// box, the second of one line.
const WORDS: &str =
    "HIHIHI HIHIHI HIHIHI HIHIHI HIHIHI HIHIHI HIHIHI HIHIHI HIHIHI HIHIHI HIHIHI HIHI";

/// Criterion YPT at a speed: a letter every 2 ticks across tile edges
/// (6 px and 2 px glyphs), A rushing the rest of the page to `max`, ▼
/// answered, and the second page typed into tiles the first page used.
#[test]
fn a_say_in_a_variable_font_at_a_speed_agrees_on_both() {
    let source = format!(
        "game F {{ target: dmg, edition: 1 }}
font talk variable from \"assets/fonts/talk.yaff\"
var done: u8 = 0
scene S {{
  messages rows 2 at row 16 font talk
  await say \"{WORDS}\" speed 2
  done = 1
  loop {{ yield }}
}}
start S
test T \"a say in a variable font at a speed\" {{
  tick 9
  screen \"a.png\"
  tick 30
  screen \"b.png\"
  press a
  tick 1
  screen \"c.png\"
  tick 3
  press a
  tick 1
  tick 6
  screen \"d.png\"
  tick 40
  press a
  tick 1
  expect done == 1
}}
"
    );
    passes_on_both("speed", &source);
}
