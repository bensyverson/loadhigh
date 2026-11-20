//! A parted sprite under `ldh run`, `ldh trace` and `ldh test` without
//! `--shot` (leaf PGh239 (1); question 803 (a)'s second half): the host
//! converts the art of a program with parted sprites whatever the flags,
//! so the interpreter streams a mid-scene part change as the ROM does,
//! `pending` true until it lands, and `ldh test --on both` agrees. The
//! change's tiles pass one tick's share of the budget, so the stream is
//! split across ticks (PGh239 (3)): `pending` is read in the assigning
//! tick and again after the first share, so `waited` reaching 2 is a split
//! stream, compared tick for tick with the ROM's.

use std::path::{Path, PathBuf};
use std::process::Command;

use crate::rv102_probes::gbcli;

/// `lead`, 16x32 frames, `rest` and `sing` across and `who` a and b
/// down, every unit of each `who` its own picture; `hat`, `cap` and
/// `bare` across, the cap painting each frame's top rows.
fn art(dir: &Path) {
    let head =
        "format gbcli-pixels 1\ncolor . clear\ncolor 1 #aaaaaa\ncolor 2 #555555\ncolor 3 #000000\n";
    let mut lead = String::new();
    let mut hat = String::new();
    for who in 0..2 {
        for y in 0..32 {
            for frame in 0..2 {
                let row = match (who, frame, y % 4) {
                    (0, _, 0) => "3......3333.....",
                    (0, 0, _) => "1.2.3.1.1.2.3.1.",
                    (0, _, _) => "11..22..33..11..",
                    (_, _, 0) => "2222....3333....",
                    (_, 0, _) => "12121212.3.3.3.3",
                    _ => "3.2.1.3.2.1.3.2.",
                };
                lead.push_str(row);
            }
            // `cap`, then `bare`, clear.
            hat.push_str(if y < 3 {
                "2233223322332233"
            } else {
                "................"
            });
            hat.push_str("................");
            lead.push('\n');
            hat.push('\n');
        }
    }
    std::fs::write(
        dir.join("lead.pixels"),
        format!("{head}size 32 64\nrows 0 0\n{lead}"),
    )
    .unwrap();
    std::fs::write(
        dir.join("hat.pixels"),
        format!("{head}size 32 64\nrows 0 0\n{hat}"),
    )
    .unwrap();
}

const SOURCE: &str = "game P { target: dmg, edition: 1 }
sprite lead 16x32 from \"lead.pixels\" (rest, sing)
  part who (a, b)
  part hat from \"hat.pixels\" (cap, bare)
actor Singer 16x32 sprite lead { }
var waited: u8 = 0
scene S {
  spawn Singer(pos: (16, 24))
  wait 2
  lead.who = .b
  loop {
    if lead.pending {
      waited += 1
    }
    yield
  }
}
start S
test Change \"a mid-scene part change streams across ticks before it lands\" {
  tick 12
  expect waited >= 2
}
";

fn game(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("test-on-rom-parts")
        .join(name);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    art(&dir);
    std::fs::write(dir.join("p.ldh"), SOURCE).unwrap();
    dir.join("p.ldh")
}

fn ldh(bin: &Path, args: &[&str]) -> (Option<i32>, serde_json::Value) {
    let out = Command::new(env!("CARGO_BIN_EXE_ldh"))
        .args(args)
        .env("LDH_GBCLI", bin)
        .output()
        .unwrap();
    let v = serde_json::from_str(String::from_utf8_lossy(&out.stdout).trim())
        .unwrap_or_else(|e| panic!("{e}: {}", String::from_utf8_lossy(&out.stderr)));
    (out.status.code(), v)
}

/// The interpreter alone counts the part's stream without `--shot`, and
/// the ROM agrees tick for tick.
#[test]
fn ldh_test_on_both_agrees_on_a_mid_scene_part_change() {
    let Some(bin) = gbcli() else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    let path = game("both");
    let path = path.to_str().unwrap();
    let (code, v) = ldh(&bin, &["test", path, "--json"]);
    assert_eq!(code, Some(0), "the interpreter streams the change: {v}");
    let (code, v) = ldh(&bin, &["test", path, "--on", "both", "--json"]);
    assert_eq!(code, Some(0), "{v}");
    let r = &v["result"];
    let t = &r["tests"][0];
    assert_eq!(t["status"], "pass", "{v}");
    assert_eq!(t["rom"]["status"], "pass", "{v}");
    assert_eq!(
        (r["diverged"].as_u64(), r["error"].as_u64()),
        (Some(0), Some(0)),
        "{v}"
    );
}

/// `ldh run` and `ldh trace` without `--shot` read the same counts:
/// `waited` is past 0 at the end.
#[test]
fn ldh_run_and_trace_count_a_part_change_without_a_shot() {
    let Some(bin) = gbcli() else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    let path = game("run");
    let path = path.to_str().unwrap();
    let waited = |record: &serde_json::Value| {
        let s = record.to_string();
        assert!(s.contains("\"waited\":"), "{s}");
        !s.contains("\"waited\":0")
    };
    let (code, v) = ldh(
        &bin,
        &["run", path, "--logic-ticks", "12", "--state", "--json"],
    );
    assert_eq!(code, Some(0), "{v}");
    assert!(waited(&v["result"]["state"]), "{v}");
    let (code, v) = ldh(&bin, &["trace", path, "--logic-ticks", "12", "--json"]);
    assert_eq!(code, Some(0), "{v}");
    let last = v["result"]["records"]
        .as_array()
        .and_then(|r| r.last())
        .unwrap_or_else(|| panic!("{v}"));
    assert!(waited(last), "{last}");
}

/// A conversion that fails on a file other than the parts' (here a
/// tileset not whole tiles) names that file and does not blame the parts
/// (review rv172 F3): the run converts the game's art for its parted
/// sprite, but the parts are not what failed.
#[test]
fn a_failed_unrelated_sheet_is_named_not_the_parts() {
    let Some(bin) = gbcli() else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    let path = game("unrelated");
    let dir = path.parent().unwrap();
    let rows: String = (0..7).map(|_| "0000333303030303\n").collect();
    std::fs::write(
        dir.join("tt.pixels"),
        format!(
            "format gbcli-pixels 1\ncolor 0 #ffffff\ncolor 3 #000000\nsize 16 7\nrows 0 0\n{rows}"
        ),
    )
    .unwrap();
    let source = SOURCE.replace(
        "actor Singer",
        "tiles tt from \"tt.pixels\" (empty, wall)\nactor Singer",
    );
    std::fs::write(&path, source).unwrap();
    let (code, v) = ldh(
        &bin,
        &[
            "run",
            path.to_str().unwrap(),
            "--logic-ticks",
            "2",
            "--json",
        ],
    );
    assert_ne!(code, Some(0), "{v}");
    let message = v["error"]["message"]
        .as_str()
        .unwrap_or_else(|| panic!("{v}"));
    assert!(message.contains("tt.pixels"), "{message}");
    assert!(!message.contains("parted sprite's parts"), "{message}");
}

/// Without gbcli, a run of a parted sprite says what it cannot do and
/// why it needed gbcli (review rv172 F3's wording).
#[test]
fn a_run_without_gbcli_says_why_it_needed_one() {
    let path = game("no-gbcli");
    let missing = path.with_file_name("no-such-gbcli");
    let (code, v) = ldh(
        &missing,
        &[
            "run",
            path.to_str().unwrap(),
            "--logic-ticks",
            "2",
            "--json",
        ],
    );
    assert_ne!(code, Some(0), "{v}");
    let message = v["error"]["message"]
        .as_str()
        .unwrap_or_else(|| panic!("{v}"));
    assert!(
        message.starts_with(
            "cannot convert the game's art with gbcli for the run, which composes the game's parted sprites: "
        ),
        "{message}"
    );
}
