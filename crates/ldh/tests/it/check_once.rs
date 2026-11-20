//! The verbs that load a game (run, trace, test, build, ir, measure) parse
//! and check it once, through `game::load` and `Game::check` (leaf oeYFjX):
//! no other file of the crate parses or checks a game itself.

use std::fs;
use std::path::Path;

/// The calls that parse or check a game's sources.
const PARSE_OR_CHECK: [&str; 4] = [
    "ldh_syntax::check(",
    "ldh_check::check(",
    "check_sources(",
    "ldh_check::parse_game(",
];

#[test]
fn only_game_rs_parses_or_checks_a_game() {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut found = Vec::new();
    let mut stack = vec![src];
    while let Some(dir) = stack.pop() {
        for entry in fs::read_dir(&dir).expect("src reads") {
            let path = entry.expect("entry").path();
            if path.is_dir() {
                stack.push(path);
                continue;
            }
            if path.file_name().is_some_and(|n| n == "game.rs") {
                continue;
            }
            let text = fs::read_to_string(&path).expect("source reads");
            for (i, line) in text.lines().enumerate() {
                if PARSE_OR_CHECK.iter().any(|c| line.contains(c)) {
                    found.push(format!("{}:{}: {}", path.display(), i + 1, line.trim()));
                }
            }
        }
    }
    assert!(
        found.is_empty(),
        "parsed or checked outside game.rs:\n{}",
        found.join("\n")
    );
}

#[test]
fn game_rs_parses_and_checks_each_game_once() {
    let text = fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("src/game.rs"))
        .expect("game.rs reads");
    let calls = |c: &str| text.matches(c).count();
    assert_eq!(
        calls("ldh_syntax::check("),
        0,
        "game.rs parses through parse_game only"
    );
    assert_eq!(calls("check_sources("), 0, "check_sources parses again");
    assert_eq!(calls("parse_game("), 1);
    assert_eq!(
        calls("ldh_check::check("),
        0,
        "a check goes through ParsedGame::check"
    );
}
