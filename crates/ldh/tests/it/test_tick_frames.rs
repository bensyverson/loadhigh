//! Leaf ld7Mtd (rogue DX run, friction item 2 and rogue-dx-cli item 9): the
//! frames `ldh test --on rom` gives a tick before it calls the ROM hung
//! (ldh-oracle `BOUNDARY_FRAMES`). A tick of real LCD-on work, a world's
//! generation, takes tens of frames and is not a hang; a tick past the
//! allowance fails with a message that names the tick and the allowance
//! (`tick N took more than K frames on the ROM`), not gbcli's
//! `budget_exhausted … never held`. The build needs gbcli: without one the
//! case says so and passes.

use std::fs;
use std::path::Path;
use std::process::{Command, Output};

use crate::rv102_probes::gbcli;

/// One call of the counter loop is 6,000 spins, about 25 frames
/// (`ldh measure`, 74 M-cycles a spin). The scene's second tick, which runs with the LCD on,
/// does `rounds` of them.
fn game(rounds: u8) -> String {
    format!(
        "game Spin {{ target: dmg, edition: 1 }}
var spin: u16 = 0
var arrived: u8 = 0
proc burn(n: u16) {{
  for i in 0..n {{ spin +%= i }}
}}
proc burn_rounds() {{
  for r in 0..{rounds} {{ burn(6000) }}
}}
scene Work {{
  yield
  burn_rounds()
  arrived = 1
  loop {{ yield }}
}}
start Work
test T \"a long tick still arrives\" {{
  expect within 4: arrived == 1
}}
"
    )
}

/// `ldh test --on rom` of `source` in a folder of its own, with a wall guard
/// so a boundary that never ends cannot hold the suite.
fn run(name: &str, source: &str) -> Option<Output> {
    let bin = gbcli()?;
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("g.ldh"), source).unwrap();
    Some(
        Command::new(env!("CARGO_BIN_EXE_ldh"))
            .args(["test", "g.ldh", "--on", "rom", "--wall-guard", "120"])
            .current_dir(&dir)
            .env("LDH_GBCLI", bin)
            .output()
            .unwrap(),
    )
}

fn text(out: &Output) -> String {
    format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    )
}

#[test]
fn a_tick_of_fifty_lcd_on_frames_is_slow_not_hung() {
    let Some(out) = run("test-tick-frames-slow", &game(2)) else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    assert_eq!(out.status.code(), Some(0), "{}", text(&out));
    assert!(text(&out).contains("T pass"), "{}", text(&out));
}

#[test]
fn a_tick_past_the_allowance_names_the_tick_and_the_frames() {
    let Some(out) = run("test-tick-frames-hung", &game(6)) else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    let all = text(&out);
    assert_eq!(out.status.code(), Some(1), "{all}");
    assert!(
        all.contains("tick 1 took more than 120 frames on the ROM"),
        "{all}"
    );
    assert!(!all.contains("never held"), "{all}");
}
