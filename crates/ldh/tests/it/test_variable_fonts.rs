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
