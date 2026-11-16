//! Leaf nKrsTG's criterion for the platformer: fixtures/programs/plat.ldh,
//! lowered by ldh-lower (std.platformer's bodies compiled as its own
//! routines) and emitted by ldh-gb, builds through gbcli, and the built
//! ROM agrees with the interpreter at every tick boundary of each frozen
//! platformer case (fixtures/traces/plat-*), read through the layout map
//! ldh-lower writes, as pong_built.rs does for Pong. plat_roms.rs compares
//! the same cases with spike S7's hand-written ROM. The traces' `at` and
//! `wrote` carry S2's and S7's encodings (plat_lines.rs), and the compare
//! reads neither (06 ▸ Trace format). Each case is 600 ticks of gbcli
//! requests, so all three are in the pre-release suite; each reaches the
//! hero's death and its `race` (a ROM built with `wait 89` for `wait 90`
//! diverges in every case), and races.rs keeps `race` in the warm suite.

use ldh_oracle::compare;

use crate::built_roms::built_trace;
use crate::support::{case, interpret, program_source};

fn agree(name: &str) {
    let c = case(name);
    let source = program_source(&c);
    let (rom, scope, shaped) = match built_trace("plat-built", &c) {
        Ok(Some(built)) => built,
        Ok(None) => return,
        Err(e) => panic!("{name}: {e}"),
    };
    let v = compare(&interpret(&shaped, &source), &rom, &scope, "rom");
    assert!(v.fields > 0, "{name}: nothing compared");
    assert!(
        v.agrees() && v.interpreter_records == v.other_records,
        "{name}:\n{v}"
    );
}

#[test]
#[ignore = "pre-release: 600 ticks of gbcli requests; races.rs keeps race warm"]
fn prerelease_plat_mash_agrees_with_the_built_rom() {
    agree("plat-mash");
}

#[test]
#[ignore = "pre-release: 600 ticks of gbcli requests; races.rs keeps race warm"]
fn prerelease_plat_run_agrees_with_the_built_rom() {
    agree("plat-run");
}

#[test]
#[ignore = "pre-release: 600 ticks of gbcli requests; races.rs keeps race warm"]
fn prerelease_plat_exit_agrees_with_the_built_rom() {
    agree("plat-exit");
}
