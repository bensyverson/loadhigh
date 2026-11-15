//! `ldh trace` prints a union and a raster band as 06 ▸ Trace format gives
//! them (rulings ▸ Eighty-eighth round 11, questions 527 and 529 (b)), on
//! its JSON Lines output and inside `--json`'s records alike.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const GAME: &str = "game T { target: dmg, edition: 1 }\n\
union Act { Hit(power: u8), Rest }\n\
var cur: Act = .Hit(power: 4)\n\
var t: u8 = 0\n\
raster lift scroll.y {\n  lines 2..4: t\n}\n\
scene S {\n  raster lift\n  t = 5\n  yield\n  cur = .Rest\n  loop { yield }\n}\nstart S\n";

fn scratch(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("cli-trace-unions-bands")
        .join(name);
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("a scratch directory");
    fs::write(dir.join("t.ldh"), GAME).unwrap();
    dir
}

fn ldh(dir: &Path, args: &[&str]) -> Output {
    let o = Command::new(env!("CARGO_BIN_EXE_ldh"))
        .args(args)
        .current_dir(dir)
        .output()
        .expect("the ldh binary runs");
    assert_eq!(
        o.status.code(),
        Some(0),
        "{}{}",
        String::from_utf8_lossy(&o.stdout),
        String::from_utf8_lossy(&o.stderr)
    );
    o
}

#[test]
fn trace_prints_a_unions_leaves_and_the_bands() {
    let dir = scratch("lines");
    let o = ldh(&dir, &["trace", "t.ldh", "--logic-ticks", "2"]);
    let text = String::from_utf8(o.stdout).unwrap();
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(lines.len(), 2, "{text}");
    assert!(
        lines[0].contains(r#""bands": {"scroll.y": [[2, 5], [3, 5]]}, "budget": null"#),
        "{}",
        lines[0]
    );
    assert!(
        lines[0].contains(r#""vars": {"cur": 0, "cur.power": 4, "t": 5}"#),
        "{}",
        lines[0]
    );
    assert!(
        lines[1].contains(r#""vars": {"cur": 1, "t": 5}"#),
        "{}",
        lines[1]
    );
}

#[test]
fn trace_json_carries_them_in_its_records() {
    let dir = scratch("json");
    let o = ldh(&dir, &["trace", "t.ldh", "--logic-ticks", "1", "--json"]);
    let v: serde_json::Value = serde_json::from_slice(&o.stdout).unwrap();
    let r = &v["result"]["records"][0];
    assert_eq!(r["bands"]["scroll.y"], serde_json::json!([[2, 5], [3, 5]]));
    assert_eq!(r["vars"]["cur"], 0);
    assert_eq!(r["vars"]["cur.power"], 4);
}
