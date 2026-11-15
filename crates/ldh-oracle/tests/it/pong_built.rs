//! Leaf rFk4FV's criterion: fixtures/programs/pong.ldh, lowered by
//! ldh-lower and emitted by ldh-gb, builds through gbcli, and the built ROM
//! agrees with the interpreter at every tick boundary of each frozen Pong
//! case (fixtures/traces/pong-*), read through the layout map ldh-lower
//! writes. Skipped, saying why, where gbcli or RGBDS is absent.
//!
//! The backend has no write queue, drain or font yet, so it refuses Pong's
//! `text` and `center` by name, and the whole program does not build (the
//! criterion's tests are red probes). Pong declares no display, so its text
//! is neither charged nor traced: the same program with its text left out
//! must leave every compared field as the interpreter's run of Pong itself
//! does, which the `untexted` tests check.

use ldh_oracle::compare;

use crate::built_roms::{built_trace, built_trace_of};
use crate::support::{case, interpret, program_source};

/// Pong with its `text` and `center` statements left out.
fn untexted(source: &str) -> String {
    let out: Vec<&str> = source
        .lines()
        .map(|l| {
            if l.starts_with("proc show_scores()") {
                "proc show_scores() { }"
            } else if l.trim_start().starts_with("center(") {
                ""
            } else {
                l
            }
        })
        .collect();
    assert_ne!(out.join("\n"), source.trim_end(), "nothing left out");
    out.join("\n") + "\n"
}

/// Every named Pong case on the ROM built from Pong itself, or with its
/// text left out, against the interpreter's run of Pong itself.
fn agree(names: &[&str], strip: bool) {
    let mut disagree = Vec::new();
    for name in names {
        let c = case(name);
        let source = program_source(&c);
        let built = if strip {
            built_trace_of("pong-untexted", &c, &untexted(&source))
        } else {
            built_trace("pong-built", &c)
        };
        let (rom, scope, shaped) = match built {
            Ok(Some(built)) => built,
            Ok(None) => return,
            Err(e) => {
                disagree.push(format!("{name}: {e}"));
                continue;
            }
        };
        let v = compare(&interpret(&shaped, &source), &rom, &scope, "rom");
        assert!(v.fields > 0, "{name}: nothing compared");
        if !v.agrees() || v.interpreter_records != v.other_records {
            disagree.push(format!("{name}:\n{v}"));
        }
    }
    assert!(
        disagree.is_empty(),
        "{} of {} disagree:\n{}",
        disagree.len(),
        names.len(),
        disagree.join("\n")
    );
}

#[test]
#[ignore = "red probe: leaf rFk4FV, the backend refuses `text` (no write queue, drain or font)"]
fn pong_idle_and_track_agree_with_the_built_rom() {
    agree(&["pong-idle", "pong-track"], false);
}

#[test]
#[ignore = "red probe: leaf rFk4FV, the backend refuses `text` (no write queue, drain or font)"]
fn pong_mash_rally_and_score_agree_with_the_built_rom() {
    agree(&["pong-mash", "pong-rally", "pong-score"], false);
}

/// The warm suite's two: pong-score reaches Result and back to Title (a
/// scene change, `rand`, scoring), pong-rally returns the ball (phase 4's
/// `on hit` and its binder).
#[test]
fn untexted_pong_score_and_rally_agree_with_pong() {
    agree(&["pong-score", "pong-rally"], true);
}

#[test]
#[ignore = "pre-release: five ROM runs, 4,200 ticks of gbcli requests, about 12 s under load"]
fn prerelease_untexted_pong_agrees_with_pong_on_every_case() {
    agree(
        &[
            "pong-idle",
            "pong-mash",
            "pong-rally",
            "pong-score",
            "pong-track",
        ],
        true,
    );
}
