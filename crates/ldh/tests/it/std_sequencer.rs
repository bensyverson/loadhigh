//! std.sequencer's sound, run on the interpreter: `ldh test` on
//! crates/ldh-std/tests/sequencer_sound.ldh, whose test blocks check what the
//! kernel writes to std.sound's image for each family's handles (the slide-in,
//! the wave's stepped level, the noise kit) and the wobble's depth
//! (05-kernel-sequencer.md ▸ The kernel; rulings ▸ Eighty-fourth round 4, 7),
//! and reviews rv87's and rv88b's probes beside it.

use std::fs;
use std::path::Path;
use std::process::Command;

/// Runs `ldh test` on `program`, written as `name` in a scratch directory of
/// its own, and asserts every test passes.
fn passes(name: &str, program: &str) {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("std-sequencer-{name}"));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("a scratch directory");
    fs::write(dir.join(name), program).unwrap();
    let o = Command::new(env!("CARGO_BIN_EXE_ldh"))
        .args(["test", name])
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

#[test]
fn the_kernels_sound_tests_pass_on_the_interpreter() {
    passes(
        "sequencer_sound.ldh",
        include_str!("../../../ldh-std/tests/sequencer_sound.ldh"),
    );
}

/// The `ldh` blocks of 05-kernel-sequencer.md ▸ Two programs, the beeper
/// and the waltz, in order.
fn two_programs() -> Vec<&'static str> {
    const PART: &str = include_str!("../../../../project/design/05-kernel-sequencer.md");
    let section = PART
        .split("\n## Two programs\n")
        .nth(1)
        .and_then(|s| s.split("\n## ").next())
        .expect("the section");
    section
        .split("```ldh\n")
        .skip(1)
        .map(|b| b.split("```\n").next().expect("a closed block"))
        .collect()
}

/// Both programs check clean as printed, and their tests pass on the
/// interpreter.
#[test]
fn the_two_programs_check_and_their_tests_pass() {
    let programs = two_programs();
    assert_eq!(programs.len(), 2, "the beeper and the waltz");
    for (n, program) in programs.iter().enumerate() {
        let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("std-sequencer-two-{n}"));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("a scratch directory");
        fs::write(dir.join("printed.ldh"), program).unwrap();
        let o = Command::new(env!("CARGO_BIN_EXE_ldh"))
            .args(["check", "printed.ldh"])
            .current_dir(&dir)
            .output()
            .expect("the ldh binary runs");
        let said = String::from_utf8_lossy(&o.stderr);
        assert_eq!(o.status.code(), Some(0), "{program}\n{said}");
        assert!(said.trim().is_empty(), "{said}");
        passes(&format!("two-{n}.ldh"), program);
    }
}

/// Review rv87's probes: a creature changed mid-slide, a slide into a
/// pattern where the part rests, and a wave woken mid-note after `sit`.
#[test]
fn review_rv87s_probes_pass_on_the_interpreter() {
    passes(
        "rv87_sequencer_probes.ldh",
        include_str!("../../../ldh-std/tests/rv87_sequencer_probes.ldh"),
    );
}

/// Review rv88b's probes: sync round a bar of 5, a bar shrunk on a step's
/// last tick, a note put past the bar, and a creature changed mid-note.
#[test]
fn review_rv88bs_probes_pass_on_the_interpreter() {
    passes(
        "rv88b_probes.ldh",
        include_str!("../../../ldh-std/tests/rv88b_probes.ldh"),
    );
}
