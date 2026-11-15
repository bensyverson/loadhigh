//! Leaf 9FCEhg: the platformer's interpreter traces against spike S7's
//! ROM (spikes/s7/rom/plat) through gbcli, its layout's `$display`,
//! `$measured` and `$scoped` read as `spikes/s2/plat_oracle.py` reads
//! them, and its whole-pixel camera as `px` raw (question 452 (d)).
//!
//! The ROM's animation counter is S7's `DrawActor16`, which 04 §7 ▸
//! Animation as ruled replaces (rulings ▸ Eighty-second round 7, question
//! 436): until S7's ROM is rebuilt with the ruled counter, an animating
//! actor's `frame` differs at 108, 34 and 21 actor-ticks of plat-run,
//! plat-exit and plat-mash, the counts 436 records, and each case.json
//! says so (`rom_agrees: false`). Every other compared field agrees.

use ldh_ir::TraceRecord;
use ldh_oracle::{Comparison, Scope, compare};

use crate::roms::rom_trace;
use crate::support::{case_and_verdict, interpret, program_source};

/// Both sides' records of plat case `name`, cut to its first `ticks` when
/// given, and the layout's scope; None when the test must skip.
fn plat(
    test: &str,
    name: &str,
    ticks: Option<u32>,
) -> Option<(Vec<TraceRecord>, Vec<TraceRecord>, Scope)> {
    let (mut c, _) = case_and_verdict(name);
    if let Some(n) = ticks {
        c.input.ticks = n;
    }
    let (rom, scope) = rom_trace(test, &c)?;
    Some((interpret(&c, &program_source(&c)), rom, scope))
}

/// What the layout lets the comparison see beyond Pong's: `display`, by
/// its `how`.
fn assert_reads_the_platformers_keys(v: &Comparison, scope: &Scope) {
    for p in ["display.tear", "display.shown", "display.backlog.visible"] {
        assert!(scope.fields.contains(p), "{p}");
    }
    assert_eq!(scope.empty.len(), 1);
    assert_eq!(scope.scoped.len(), 2);
    assert_eq!(v.tear_unallowed, None, "{v}");
    assert!(v.lag.is_some(), "{v}");
}

/// plat-run's first 200 ticks, before the hero's first animation (tick
/// 207): every compared field agrees, `display` included. About 1 s.
#[test]
fn plat_run_agrees_with_its_rom_through_tick_200() {
    let Some((ours, rom, scope)) = plat("plat200", "plat-run", Some(200)) else {
        return;
    };
    let v = compare(&ours, &rom, &scope, "rom");
    assert!(v.agrees(), "{v}");
    assert_eq!(v.interpreter_records, 200);
    assert_reads_the_platformers_keys(&v, &scope);
}

/// All three cases whole: the only divergences are an animating actor's
/// `frame`, as many as question 436 counts; and plat-mash, which enters
/// GameOver, diverges on its Level-only paths when `$scoped` is dropped.
#[test]
#[ignore = "pre-release: three ROM builds and 1,800 gbcli requests, about 6 s"]
fn prerelease_every_plat_case_agrees_with_its_rom_but_the_ruled_animation_counter() {
    let mut wrong = Vec::new();
    for (name, frames) in [("plat-run", 108), ("plat-exit", 34), ("plat-mash", 21)] {
        let (_, disagrees) = case_and_verdict(name);
        let why = disagrees.unwrap_or_default();
        assert!(why.contains("question 436"), "{name}: {why}");
        let Some((ours, rom, scope)) = plat("platall", name, None) else {
            return;
        };
        let v = compare(&ours, &rom, &scope, "rom");
        assert_reads_the_platformers_keys(&v, &scope);
        let others: Vec<&str> = v
            .paths
            .iter()
            .map(|p| p.first.path.as_str())
            .filter(|p| !(p.starts_with("actors.") && p.ends_with("].frame")))
            .collect();
        if !others.is_empty() || v.divergences != frames || v.interpreter_records != v.other_records
        {
            wrong.push(format!(
                "{name}: {others:?}, {frames} frames expected:\n{v}"
            ));
        }
        if name == "plat-mash" {
            let unscoped = Scope {
                scoped: Vec::new(),
                ..scope
            };
            let u = compare(&ours, &rom, &unscoped, "rom");
            assert!(
                u.paths
                    .iter()
                    .any(|p| p.first.path.starts_with("maps.level.")),
                "{u}"
            );
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}
