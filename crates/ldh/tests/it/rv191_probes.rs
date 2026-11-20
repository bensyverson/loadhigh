//! Review rv191's probes of f1d6606d through `ldh test --on both`: a
//! test's writes reach the ROM as pokes (ldh-oracle steps.rs ▸
//! pokes_between), each resolved to an address by its path.

use std::path::{Path, PathBuf};
use std::process::Command;

use crate::rv102_probes::gbcli;

fn game_of(name: &str, source: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("rv191-probes")
        .join(name);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("a.ldh"), source).unwrap();
    dir.join("a.ldh")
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

/// F1 through a test: `set` changes a union's payload field that both
/// variants name, `k` (a `u8` in `A`, a `u16` in `B`); the poke goes to
/// the first field of that path, `A`'s one byte, so the ROM diverges
/// though the program agrees. In an array of unions and outside one.
#[test]
fn rv191_a_tests_write_of_a_payload_field_two_variants_name_reaches_the_rom() {
    let Some(bin) = gbcli() else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    let source = "game A { target: dmg, edition: 1 }
union U { A(k: u8), B(k: u16, z: u8) }
var one: U = U.B(k: 5, z: 1)
var us: U[2]
var t: u8 = 0
scene S {
  us[1] = U.B(k: 6, z: 2)
  every frame { t += 1 }
}
start S
test Write \"a payload write reaches the ROM\" {
  tick 2
  set one = U.B(k: 4660, z: 1)
  set us[1] = U.B(k: 4661, z: 2)
  tick 2
  expect t == 4
}
";
    let path = game_of("payload", source);
    let (code, v) = ldh(
        &bin,
        &["test", path.to_str().unwrap(), "--on", "both", "--json"],
    );
    let t = &v["result"]["tests"][0];
    assert_eq!(t["status"], "pass", "{v}");
    assert_eq!(t["rom"]["status"], "pass", "{v}");
    assert_eq!(code, Some(0), "{v}");
}

/// F1's neighbor: a `set` that changes the variant too, to one whose
/// payload field has the same name at another width, pokes the tag and
/// then the field the new variant places (the tag's write counts), and
/// the ROM agrees on both sides of it.
#[test]
fn rv191_a_tests_write_that_changes_the_variant_places_the_payload_by_the_new_one() {
    let Some(bin) = gbcli() else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    let source = "game A { target: dmg, edition: 1 }
union U { A(k: u8), B(k: u16) }
var one: U = U.B(k: 5)
var t: u8 = 0
scene S {
  every frame { t += 1 }
}
start S
test Write \"a variant change reaches the ROM\" {
  tick 2
  set one = U.A(k: 200)
  tick 2
  set one = U.B(k: 4660)
  tick 2
  expect t == 6
}
";
    let path = game_of("variant", source);
    let (code, v) = ldh(
        &bin,
        &["test", path.to_str().unwrap(), "--on", "both", "--json"],
    );
    let t = &v["result"]["tests"][0];
    assert_eq!(t["status"], "pass", "{v}");
    assert_eq!(t["rom"]["status"], "pass", "{v}");
    assert_eq!(code, Some(0), "{v}");
}
