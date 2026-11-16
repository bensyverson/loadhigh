//! Each traced program in fixtures/programs runs 1,200 ticks, idle and under
//! a button mash, without a debug check (leaf `VA9ZS3`). The frozen traces
//! are 18 to 60 ticks long, so a counter that stops on the hard line's
//! overflow check past tick 255 passes them; this run is what sees it.

use std::fs;

use ldh_ir::{Button, Input, KeyChange};

use crate::support::{fixtures, parse_clean, run};

const TICKS: u32 = 1200;

/// Programs the interpreter does not run yet: each must still stop with
/// `Unsupported`, so the list shrinks when one starts running.
// plat runs since leaf JOXGM2.
const NOT_RUN_YET: [&str; 0] = [];

/// Every button but Select, pressed in pseudo-random sets every 5 ticks.
fn mash() -> Input {
    let all = [
        Button::A,
        Button::B,
        Button::Right,
        Button::Left,
        Button::Up,
        Button::Down,
        Button::Start,
    ];
    let mut seed: u32 = 12345;
    let keys = (1..TICKS)
        .step_by(5)
        .map(|tick| {
            seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12345);
            let held = all
                .iter()
                .enumerate()
                .filter(|(i, _)| (seed >> (8 + i)) & 1 == 1)
                .map(|(_, b)| *b)
                .collect();
            KeyChange { tick, held }
        })
        .collect();
    Input {
        ticks: TICKS,
        keys,
        pokes: Vec::new(),
    }
}

fn idle() -> Input {
    Input {
        ticks: TICKS,
        keys: Vec::new(),
        pokes: Vec::new(),
    }
}

#[test]
#[ignore = "pre-release: about 1.7 s alone; 1,200 ticks of every program; plat_lines and the trace tests keep the programs warm"]
fn prerelease_every_traced_program_runs_1200_ticks_idle_and_mashed() {
    let mut paths: Vec<_> = fs::read_dir(fixtures().join("programs"))
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|x| x == "ldh"))
        .collect();
    paths.sort();
    assert!(paths.len() > NOT_RUN_YET.len(), "no programs found");
    let mut failures = Vec::new();
    for path in &paths {
        let name = path.file_stem().unwrap().to_str().unwrap();
        let files = parse_clean(name, &fs::read_to_string(path).unwrap());
        for (how, input) in [("idle", idle()), ("mash", mash())] {
            let result = run(&files, &input);
            let fine = if NOT_RUN_YET.contains(&name) {
                matches!(result, Err(ldh_interp::RunError::Unsupported(_)))
            } else {
                result.as_ref().is_ok_and(|r| r.len() == TICKS as usize)
            };
            if !fine {
                failures.push(format!("{name} {how}: {:?}", result.map(|r| r.len())));
            }
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
}
