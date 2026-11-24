//! The kernel audit's new members (project/2026-11-22-kernel-audit-*.md):
//! std.platformer's `Controls`, `pad`, `try_jump`'s result and `Hit.hazard`
//! (crates/ldh-std/tests/platformer_intent.ldh), std.racer's `rammed` beside
//! `bump` (racer_rammed.ldh), and std.framing's camera functions
//! (framing.ldh). Each runs on the interpreter here, and on both executors
//! in the pre-release suite. The programs draw with the platformer's
//! placeholder art under fixtures/programs/assets/, by relative `from`
//! paths, so each runs where it is.

use std::path::Path;
use std::process::Command;

/// Runs `ldh test` with `on` (`interp` or `both`) on crates/ldh-std/tests/
/// `name` in place, and asserts every test passes.
fn passes(name: &str, on: &str) {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../ldh-std/tests");
    let o = Command::new(env!("CARGO_BIN_EXE_ldh"))
        .args(["test", "--on", on, name])
        .current_dir(&dir)
        .output()
        .expect("the ldh binary runs");
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&o.stdout),
        String::from_utf8_lossy(&o.stderr)
    );
    assert_eq!(o.status.code(), Some(0), "{text}");
    assert!(text.contains(" 0 fail, "), "{text}");
}

const PROGRAMS: [&str; 3] = ["platformer_intent.ldh", "racer_rammed.ldh", "framing.ldh"];

#[test]
fn the_platformers_intent_and_hazard_tests_pass() {
    passes(PROGRAMS[0], "interp");
}

#[test]
fn the_racers_rammed_and_bump_tests_pass() {
    passes(PROGRAMS[1], "interp");
}

#[test]
fn the_framing_tests_pass() {
    passes(PROGRAMS[2], "interp");
}

#[test]
#[ignore = "pre-release: builds three ROMs and runs their tests in gbcli (about 6 s)"]
fn prerelease_the_kernel_audits_tests_pass_on_both_executors() {
    for name in PROGRAMS {
        passes(name, "both");
    }
}
