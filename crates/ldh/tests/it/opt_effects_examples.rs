//! Every example game, lowered as `ldh ir` lowers it, goes through all of
//! ldh-opt's passes with each pass run checked (ldh-opt effects.rs): none
//! drops, adds or reorders an effect of any script or routine. The art
//! the host would convert is not read (a game lowers without it), so what
//! the passes see is each game's code and its constants.

use std::path::{Path, PathBuf};

use ldh_opt::{Passes, optimize_checked};

fn examples() -> Vec<PathBuf> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples");
    let mut games: Vec<PathBuf> = std::fs::read_dir(dir)
        .expect("the examples folder")
        .map(|e| e.expect("an entry").path())
        .filter(|p| {
            // `music` holds art alone.
            std::fs::read_dir(p).is_ok_and(|mut d| {
                d.any(|f| f.is_ok_and(|f| f.path().extension().is_some_and(|x| x == "ldh")))
            })
        })
        .collect();
    games.sort();
    games
}

/// Game `path` through every pass, checked; what the check looked at.
fn through_every_pass(path: &Path) -> Result<ldh_opt::Checked, String> {
    let at = path.to_str().expect("a UTF-8 path");
    let game = ldh::game::load(at, None).map_err(|e| e.message)?;
    let checked = ldh::game::check(at, &game).map_err(|e| e.message)?;
    let mut lir = ldh_lower::lower(&checked).map_err(|e| e.to_string())?;
    optimize_checked(&mut lir, &Passes::all()).map_err(|v| format!("{at}: {v}"))
}

#[test]
fn no_pass_changes_an_effect_of_any_example() {
    // The check walks recursion deeper than a test thread's default stack.
    let run = std::thread::Builder::new()
        .stack_size(256 << 20)
        .spawn(|| {
            let mut compared = 0;
            for game in examples() {
                let c = through_every_pass(&game).unwrap_or_else(|e| panic!("{e}"));
                assert!(
                    c.skipped.is_empty(),
                    "{}: too large to check: {:?}",
                    game.display(),
                    c.skipped
                );
                compared += 1;
            }
            compared
        })
        .expect("a thread")
        .join();
    let compared = run.unwrap_or_else(|e| std::panic::resume_unwind(e));
    assert!(compared >= 10, "only {compared} examples were checked");
}
