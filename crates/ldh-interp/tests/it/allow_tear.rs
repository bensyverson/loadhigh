//! `allow tear { }` as a block (04 §7 ▸ A group over B; leaf qVAamI): a
//! write made while a trail runs inside the block, in a proc it calls or
//! in a race branch inside it, opts its tick's group in to tearing, in
//! every tick the trail spends there; a write made elsewhere does not
//! (question 518). The figures are view.rs's: three texts of 60 glyphs
//! are entries of 65 behind a header of 8, so two drain and the third
//! waits, the stop inside the group a tear.

use ldh_interp::{DebugCheck, RunError, TraceShape};
use ldh_ir::TraceRecord;

use crate::support::{input, parse_clean, run_shaped};

const GAME: &str = "game G { target: dmg, edition: 1 }\ntiles ts (empty, wall)\n";

fn shaped(src: &str, ticks: u32) -> Result<Vec<TraceRecord>, RunError> {
    let files = parse_clean("t.ldh", src);
    let shape = TraceShape {
        display: true,
        ..TraceShape::default()
    };
    run_shaped(&files, &input(ticks, &[]), shape)
}

/// `(backlog.visible, tear)` after each tick.
fn queue(src: &str, ticks: u32) -> Vec<(u32, u32)> {
    shaped(src, ticks)
        .unwrap()
        .iter()
        .map(|r| {
            let d = r.display.unwrap();
            (d.backlog.visible, d.tear)
        })
        .collect()
}

fn three_texts(indent: &str) -> String {
    let long = "x".repeat(60);
    (0..3)
        .map(|r| format!("{indent}text \"{long}\" at (0, {r})\n"))
        .collect()
}

fn torn_at_1(src: &str) {
    match shaped(src, 3) {
        Err(RunError::Debug {
            tick: 1,
            check: DebugCheck::UnallowedTear,
        }) => {}
        other => panic!("expected the tear's debug check at tick 1, got {other:?}"),
    }
}

#[test]
fn a_write_inside_the_block_opts_its_group_in() {
    let src = format!(
        "{GAME}scene Level {{\n  wait 1\n  allow tear {{\n{}  }}\n  wait 9\n}}\nstart Level\n",
        three_texts("    ")
    );
    assert_eq!(queue(&src, 3), [(0, 0), (65, 1), (0, 1)]);
}

#[test]
fn a_wait_inside_the_block_keeps_its_later_ticks_opted_in() {
    let src = format!(
        "{GAME}scene Level {{\n  allow tear {{\n    wait 1\n{}    wait 9\n  }}\n}}\nstart Level\n",
        three_texts("    ")
    );
    assert_eq!(queue(&src, 3), [(0, 0), (65, 1), (0, 1)]);
}

#[test]
fn a_proc_called_inside_the_block_is_opted_in() {
    let src = format!(
        "{GAME}proc draw() {{\n{}}}\nscene Level {{\n  wait 1\n  allow tear {{ draw() }}\n  wait 9\n}}\nstart Level\n",
        three_texts("  ")
    );
    assert_eq!(queue(&src, 3), [(0, 0), (65, 1), (0, 1)]);
}

#[test]
fn a_race_branch_inside_the_block_is_opted_in() {
    let src = format!(
        "{GAME}scene Level {{\n  allow tear {{\n    race {{\n      wait 1\n{}      wait 9\n    }} with {{ wait 20 }}\n  }}\n}}\nstart Level\n",
        three_texts("      ")
    );
    assert_eq!(queue(&src, 3), [(0, 0), (65, 1), (0, 1)]);
}

#[test]
fn a_write_after_the_block_has_ended_is_not_opted_in() {
    let src = format!(
        "{GAME}scene Level {{\n  allow tear {{ wait 1 }}\n{}  wait 9\n}}\nstart Level\n",
        three_texts("  ")
    );
    torn_at_1(&src);
}

#[test]
fn another_trail_is_not_opted_in_while_one_waits_inside() {
    let src = format!(
        "{GAME}scene Level {{\n  every frame {{\n    if ticks == 1 {{\n{}    }}\n  }}\n  allow tear {{ wait 9 }}\n}}\nstart Level\n",
        three_texts("      ")
    );
    torn_at_1(&src);
}

#[test]
fn a_break_out_of_the_block_ends_it() {
    let src = format!(
        "{GAME}scene Level {{\n  loop {{\n    allow tear {{ break }}\n  }}\n  wait 1\n{}  wait 9\n}}\nstart Level\n",
        three_texts("  ")
    );
    torn_at_1(&src);
}

#[test]
fn an_emits_handlers_entered_inside_the_block_are_opted_in() {
    let src = format!(
        "{GAME}scene Level {{\n  on Draw {{\n{}  }}\n  wait 1\n  allow tear {{ emit Draw }}\n  wait 9\n}}\nstart Level\n",
        three_texts("    ")
    );
    assert_eq!(queue(&src, 3), [(0, 0), (65, 1), (0, 1)]);
}

// ---- an abort's `finally` (review rv97 F1) ----------------------------------

/// A race inside the block whose actor is killed: phase 5 aborts it, and
/// its `finally`, inside the block, is opted in.
#[test]
fn a_killed_actors_finally_inside_the_block_is_opted_in() {
    let src = format!(
        "{GAME}actor A 8x8 {{\n  allow tear {{\n    race {{ wait 99 }} with {{ wait 99 }} finally {{\n{}    }}\n  }}\n}}\nvar a: A? = none\nscene Level {{\n  a = spawn A\n  wait 2\n  if let q = a {{\n    kill q\n  }}\n  wait 9\n}}\nstart Level\n",
        three_texts("      ")
    );
    assert_eq!(queue(&src, 4), [(0, 0), (0, 0), (65, 1), (0, 1)]);
}

/// A race inside the block whose losing branch holds a race of its own:
/// that race's `finally`, run as the branch is aborted, is inside the
/// block too, though no frame of the branch is the block's.
#[test]
fn a_losing_branchs_finally_inside_the_block_is_opted_in() {
    let src = format!(
        "{GAME}scene Level {{\n  wait 1\n  allow tear {{\n    race {{ yield }} with {{\n      race {{ wait 99 }} with {{ wait 99 }} finally {{\n{}      }}\n    }}\n  }}\n  wait 9\n}}\nstart Level\n",
        three_texts("        ")
    );
    assert_eq!(queue(&src, 4), [(0, 0), (0, 0), (65, 1), (0, 1)]);
}

/// After that abort, the trail's own writes past the block are not.
#[test]
fn a_write_after_an_aborted_race_inside_the_block_is_not_opted_in() {
    let src = format!(
        "{GAME}scene Level {{\n  allow tear {{\n    race {{ yield }} with {{\n      race {{ wait 99 }} with {{ wait 99 }}\n    }}\n  }}\n{}  wait 9\n}}\nstart Level\n",
        three_texts("  ")
    );
    torn_at_1(&src);
}
