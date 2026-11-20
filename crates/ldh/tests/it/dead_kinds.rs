//! Question 810 (b): a kind no scene can spawn is dead code. `ldh check`
//! warns of it (W-KIND-NEVER-SPAWNED), and `ldh build` builds the game,
//! leaving the kind's code out, where the backend refused it by name
//! (2YA2NC); the ROM and the interpreter then agree on the rest. The
//! builds need gbcli: without one they say so and pass.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use crate::rv102_probes::gbcli;

/// D-DEFAULT-SPAWNS-OWN-KIND's fixed example without its scene.
const NO_SCENE: &str = "actor Shot 8x8 {
  ammo: u8 = 1
  if ammo > 0 { spawn Shot(ammo: ammo - 1) in shots }
}
pool shots: Shot[4]
";

/// One scene, and a kind it never spawns.
const ONE_SCENE: &str = "game T { target: dmg, edition: 1 }
var n: u8 = 0
actor Shot 8x8 {
  ammo: u8 = 1
  if ammo > 0 { spawn Shot(ammo: ammo - 1) in shots }
}
pool shots: Shot[4]
scene S {
  loop {
    n += 1
    yield
  }
}
start S
test T \"the scene counts\" {
  tick 5
  expect n == 5
}
";

fn scratch(name: &str, source: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("dead-kinds")
        .join(name);
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("g.ldh"), source).unwrap();
    dir
}

fn ldh(dir: &Path, gbcli: Option<&Path>, args: &[&str]) -> Output {
    let mut c = Command::new(env!("CARGO_BIN_EXE_ldh"));
    c.args(args).current_dir(dir);
    if let Some(bin) = gbcli {
        c.env("LDH_GBCLI", bin);
    }
    c.output().unwrap()
}

#[test]
fn ldh_check_warns_of_a_program_with_no_scene() {
    let dir = scratch("check", NO_SCENE);
    let out = ldh(&dir, None, &["check", "g.ldh"]);
    let text = String::from_utf8_lossy(&out.stdout);
    assert_eq!(out.status.code(), Some(0), "{text}");
    assert!(
        text.starts_with(
            "g.ldh:1:7 in actor Shot: warning[W-KIND-NEVER-SPAWNED]: actor Shot never runs: the program has no scene to spawn it\n"
        ),
        "{text}"
    );
}

#[test]
fn ldh_build_builds_a_program_with_no_scene() {
    let Some(bin) = gbcli() else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    let dir = scratch("no-scene", NO_SCENE);
    let out = ldh(&dir, Some(&bin), &["build", "g.ldh", "--out", "g.gb"]);
    assert_eq!(
        out.status.code(),
        Some(0),
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(dir.join("g.gb").is_file());
}

#[test]
fn a_kind_one_scene_never_spawns_builds_and_agrees_on_both() {
    let Some(bin) = gbcli() else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    let dir = scratch("one-scene", ONE_SCENE);
    let out = ldh(&dir, Some(&bin), &["test", "g.ldh", "--on", "both"]);
    let text = String::from_utf8_lossy(&out.stdout);
    assert_eq!(out.status.code(), Some(0), "{text}");
    assert!(
        text.starts_with("T pass \"the scene counts\"\n  interp: pass, rom: pass\n"),
        "{text}"
    );
}
