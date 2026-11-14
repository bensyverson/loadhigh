//! std.sequencer's sound, run on the interpreter: `ldh test` on
//! crates/ldh-std/tests/sequencer_sound.ldh, whose test blocks check what the
//! kernel writes to std.sound's image for each family's handles (the slide-in,
//! the wave's stepped level, the noise kit) and the wobble's depth
//! (05-kernel-sequencer.md ▸ The kernel; rulings ▸ Eighty-fourth round 4, 7).

use std::fs;
use std::path::Path;
use std::process::Command;

#[test]
fn the_kernels_sound_tests_pass_on_the_interpreter() {
    let program = include_str!("../../../ldh-std/tests/sequencer_sound.ldh");
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("std-sequencer");
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("a scratch directory");
    fs::write(dir.join("sequencer_sound.ldh"), program).unwrap();
    let o = Command::new(env!("CARGO_BIN_EXE_ldh"))
        .args(["test", "sequencer_sound.ldh"])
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
