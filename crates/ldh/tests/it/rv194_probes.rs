//! Review rv194's probes of commit feaf276e (leaf `Oip0GD`): buttons held
//! across a `power_cycle` into a rebuilt ROM (a test `in` a scene other
//! than `start`) are pressed again, and neither pressed twice nor left
//! held when the test let go, through `ldh test --on both`.

use std::path::Path;

use crate::rv102_probes::gbcli;

/// `ldh test --on both --json` of `source`'s tests.
fn both(name: &str, source: &str) -> Option<serde_json::Value> {
    let bin = gbcli()?;
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("rv194-{name}-cli"));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("p.ldh"), source).unwrap();
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_ldh"))
        .args([
            "test",
            dir.join("p.ldh").to_str().unwrap(),
            "--on",
            "both",
            "--json",
        ])
        .env("LDH_GBCLI", &bin)
        .output()
        .unwrap();
    let text = String::from_utf8_lossy(&out.stdout).to_string();
    Some(serde_json::from_str(text.trim()).unwrap())
}

#[track_caller]
fn passes_on_both(name: &str, source: &str) {
    let Some(v) = both(name, source) else {
        eprintln!("skipped: no gbcli");
        return;
    };
    for t in v["result"]["tests"].as_array().unwrap() {
        assert_eq!(t["interp_status"], "pass", "{v}");
        assert_eq!(t["rom"]["status"], "pass", "{v}");
    }
}

const GAME: &str = "game G { target: dmg, edition: 1 }
var down: u8 = 0
var edges: u8 = 0
var bdown: u8 = 0
var inb: u8 = 0
scene A {
  every frame {
    if held.a { down +%= 1 }
    if pressed.a { edges +%= 1 }
    if held.b { bdown +%= 1 }
  }
  loop { yield }
}
scene B {
  every frame { if held.a { inb +%= 1 } }
  loop { yield }
}
start A
";

/// Two cycles from another scene, A held through both: the first boots a
/// rebuilt ROM (keys up), the second the same ROM again (keys kept), so
/// the harness must press again only after the first.
#[test]
fn a_button_held_through_two_cycles_from_another_scene_agrees() {
    let src = format!(
        "{GAME}test H2 \"held through two cycles\" in B {{
  hold a until inb >= 2 within 5
  power_cycle
  tick 2
  expect down == 2 && edges == 1
  power_cycle
  tick 3
  expect down == 3 && edges == 1
  release a
  tick 2
  expect down == 3 && edges == 1
}}
"
    );
    passes_on_both("two", &src);
}

/// A released between its last tick and the cycle: the rebuilt ROM boots
/// with its keys up and nothing presses it again.
#[test]
fn a_button_released_before_a_cycle_from_another_scene_stays_up() {
    let src = format!(
        "{GAME}test R \"released before the cycle\" in B {{
  hold a until inb >= 2 within 5
  release a
  power_cycle
  tick 3
  expect down == 0 && edges == 0
}}
"
    );
    passes_on_both("released", &src);
}

/// B held from before the cycle and A pressed after it: each is counted
/// from the first tick after the cycle, and B's release is not dropped.
#[test]
fn two_buttons_across_a_cycle_from_another_scene_agree() {
    let src = format!(
        "{GAME}test T \"two buttons\" in B {{
  hold b until inb >= 0 within 5
  tick 2
  power_cycle
  tick 1
  expect bdown == 1
  hold a until down >= 2 within 5
  release b
  tick 2
  expect bdown == 3 && edges == 1
}}
"
    );
    passes_on_both("twobuttons", &src);
}
