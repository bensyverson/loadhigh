//! Leaf rFk4FV's criterion: fixtures/programs/pong.ldh, lowered by
//! ldh-lower and emitted by ldh-gb, builds through gbcli, and the built ROM
//! agrees with the interpreter at every tick boundary of each frozen Pong
//! case (fixtures/traces/pong-*), read through the layout map ldh-lower
//! writes. Skipped, saying why, where gbcli or RGBDS is absent.
//!
//! Leaf NT1btM lowered Pong's `text` and `center` (patterns.md K9, Errata
//! 13) onto the write queue's visible lane, so Pong builds whole; its
//! layout lists `$display`, as every program that writes does, so the
//! lane's backlog and tears are compared too (they stay 0: Pong's writes
//! outside a scene's first tick are one 25-byte group). One case a test,
//! so they run side by side. Each case is one gbcli request a tick, so
//! the gate keeps the two cheapest that still cover the most (pong-score's
//! two scene changes and their cuts, pong-mash's buttons) and the
//! pre-release suite the rest (leaf CRY7Zd: the warm suite was past 30 s;
//! a build is 0.14 s, the runs are the cost, so sharing one build would
//! not help). Leaf rFk4FV, before the text
//! was lowered, compared the same program with its text left out
//! (`untexted`), kept in the pre-release suite.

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
#[ignore = "pre-release: 1,200 ticks of gbcli requests, 2.8 s alone; pong-score and pong-mash stay warm"]
fn prerelease_pong_idle_agrees_with_the_built_rom() {
    agree(&["pong-idle"], false);
}

#[test]
#[ignore = "pre-release: 600 ticks of gbcli requests, 1.6 s alone; pong-score and pong-mash stay warm"]
fn prerelease_pong_track_agrees_with_the_built_rom() {
    agree(&["pong-track"], false);
}

#[test]
#[ignore = "pre-release: about 4 s alone; 1,200 ticks of gbcli requests; pong_score keeps Pong's ROM warm"]
fn prerelease_pong_mash_agrees_with_the_built_rom() {
    agree(&["pong-mash"], false);
}

/// pong-rally returns the ball (phase 4's `on hit` and its binder; the
/// order case r19-hit keeps `on hit` in the warm suite).
#[test]
#[ignore = "pre-release: 1,200 ticks of gbcli requests, 2.9 s alone; r19-hit keeps on hit warm"]
fn prerelease_pong_rally_agrees_with_the_built_rom() {
    agree(&["pong-rally"], false);
}

/// pong-score reaches Result and back to Title: two scene changes, each
/// an implicit cut whose first tick's text lands with the LCD off.
#[test]
fn pong_score_agrees_with_the_built_rom() {
    agree(&["pong-score"], false);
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
