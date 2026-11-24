//! Review rv253 of 928247af (the kernel audit's rulings applied: std.platformer's
//! `Controls`, `pad()` and `Hit.hazard`, std.framing, std.racer's `rammed`).
//!
//! F1 (red): the scroller's own `hurt` flag is cleared after its respawn's
//! `cut fade 16`, where `body = platformer.State()` cleared the kernel's
//! `body.hurt` inside the cut body; so for the fade-in's ticks the hero holds
//! `hurt` true where it held `body.hurt` false (15 ticks per hazard death under
//! random input, every other traced field equal). The platformer games and
//! 01-language's block clear it beside the body reset; the scroller does not.
//!
//! The pre-release probes are green: `pad()` in each place a `fn` may stand, and
//! std.framing's edges (a zone wider than the screen or backward, negative
//! targets, a map smaller than the screen on one axis, fractions, a 4096 px map).

use std::path::{Path, PathBuf};
use std::process::Command;

fn ldh(dir: &Path, args: &[&str]) -> (Option<i32>, String) {
    let o = Command::new(env!("CARGO_BIN_EXE_ldh"))
        .args(args)
        .current_dir(dir)
        .output()
        .expect("the ldh binary runs");
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&o.stdout),
        String::from_utf8_lossy(&o.stderr)
    );
    (o.status.code(), text)
}

fn copy_dir(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for e in std::fs::read_dir(from).unwrap() {
        let e = e.unwrap();
        let dst = to.join(e.file_name());
        if e.file_type().unwrap().is_dir() {
            copy_dir(&e.path(), &dst);
        } else {
            std::fs::copy(e.path(), dst).unwrap();
        }
    }
}

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

const SCROLLER_PROBE: &str = r#"

test RV253 "the hero's hurt clears with its body at the respawn, as body.hurt did" in Play {
  tick 2
  set Hero.pos = (164, 80)                         // over the water at columns 20 to 23
  expect within 60: Hero.dead && Hero.hurt
  expect within 300: Hero.dead && Hero.pos == Hero.respawn   // the cut body has run
  expect !Hero.hurt
}
"#;

#[test]
fn rv253_f1_the_scrollers_hurt_clears_with_its_body_inside_the_respawn_cut() {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("rv253/scroller");
    let _ = std::fs::remove_dir_all(&dir);
    copy_dir(&repo().join("examples/scroller"), &dir);
    let file = dir.join("scroller.ldh");
    let mut src = std::fs::read_to_string(&file).unwrap();
    src.push_str(SCROLLER_PROBE);
    std::fs::write(&file, src).unwrap();
    let (code, text) = ldh(&dir, &["test", "--on", "interp", "scroller.ldh"]);
    assert!(text.contains("RV253 pass"), "{text}");
    assert_eq!(code, Some(0), "{text}");
}

fn passes_on_both(name: &str) {
    let dir = repo().join("crates/ldh-std/tests");
    let (code, text) = ldh(&dir, &["test", "--on", "both", name]);
    assert_eq!(code, Some(0), "{text}");
    assert!(text.contains(" 0 fail, 0 diverged,"), "{text}");
}

#[test]
#[ignore = "pre-release: builds a ROM and runs its tests in gbcli"]
fn prerelease_rv253_pad_reads_the_same_buttons_everywhere_a_fn_stands() {
    passes_on_both("rv253_pad_probes.ldh");
}

#[test]
#[ignore = "pre-release: builds a ROM and runs its tests in gbcli"]
fn prerelease_rv253_framings_edges_agree_on_both_executors() {
    passes_on_both("rv253_framing_probes.ldh");
}
