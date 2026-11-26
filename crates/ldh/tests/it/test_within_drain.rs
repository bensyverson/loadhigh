//! Leaf ld7Mtd (rogue DX run, friction item 4): `expect within n: cond`
//! returns in the first tick where `cond` holds, and the state it tests is
//! the tick's own. What the screen shows is what the VBlank drain has
//! landed, which moves a bounded amount a tick (04 ▸ Commit groups), so a
//! scene that queues more than one drain's worth under `allow tear` shows
//! its last line a tick or two after the tick that wrote it. A plain
//! `expect shown(..)` right after `expect within n: done` therefore fails
//! on the interpreter and the ROM alike, and polling the screen itself
//! passes: the behavior `ldh help tests` states. The build needs gbcli:
//! without one the case says so and passes.

use std::fs;
use std::path::Path;
use std::process::Command;

use crate::rv102_probes::gbcli;

/// Sixteen full rows of text queued in one tick of an `allow tear` scene
/// (twice the drain's budget), a map cell set in the same tick, and the
/// three reads a test can make of it.
fn game() -> String {
    let rows: String = ('A'..='P')
        .enumerate()
        .map(|(r, c)| format!("  text \"{}\" at (0, {r})\n", c.to_string().repeat(20)))
        .collect();
    format!(
        r#"game Within {{ target: dmg, edition: 1 }}
tiles cells (wall, floor, target)
map m cell 8 edits 4 legend {{ 'w': wall, 'f': floor }} """
wwww
ffff
"""
var done: bool = false
scene Draw allow tear {{
  map m
  yield
{rows}  settile(m, 3, 1, cells.target)
  done = true
  loop {{ yield }}
}}
start Draw
test STATE "state is final in the tick that sets it" {{
  expect within 10: done
  expect tile_at(m, 3, 1) == cells.target
}}
test SCREEN "the screen lags the tick by the drain" {{
  expect within 10: done
  expect shown("PPPPPPPPPPPPPPPPPPPP")
}}
test POLL "polling the screen itself waits for the drain" {{
  expect within 10: shown("PPPPPPPPPPPPPPPPPPPP")
}}
"#
    )
}

#[test]
fn within_returns_at_the_ticks_state_and_the_screen_lands_later() {
    let Some(bin) = gbcli() else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("test-within-drain");
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join("assets/tiles")).unwrap();
    fs::copy(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/sokoban/assets/tiles/cells.png"),
        dir.join("assets/tiles/cells.png"),
    )
    .unwrap();
    fs::write(dir.join("g.ldh"), game()).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_ldh"))
        .args(["test", "g.ldh", "--on", "both", "--json"])
        .current_dir(&dir)
        .env("LDH_GBCLI", bin)
        .output()
        .unwrap();
    let text = String::from_utf8_lossy(&out.stdout);
    let all = format!("{text}{}", String::from_utf8_lossy(&out.stderr));
    assert_eq!(out.status.code(), Some(1), "{all}");
    let row = |name: &str| -> serde_json::Value {
        let v: serde_json::Value = serde_json::from_str(text.trim()).unwrap();
        v["result"]["tests"]
            .as_array()
            .unwrap_or_else(|| panic!("{all}"))
            .iter()
            .find(|t| t["name"] == name)
            .unwrap_or_else(|| panic!("no row {name}: {all}"))
            .clone()
    };
    for (name, status) in [("STATE", "pass"), ("SCREEN", "fail"), ("POLL", "pass")] {
        let r = row(name);
        assert_eq!(r["status"], status, "{name}: {all}");
        assert_eq!(
            r["interp_status"], status,
            "{name} on the interpreter: {all}"
        );
        assert_eq!(r["rom"]["status"], status, "{name} on the ROM: {all}");
    }
}
