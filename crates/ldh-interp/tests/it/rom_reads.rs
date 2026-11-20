//! Leaf CLMZta: what a test needs of the ROM beside the interpreter (07 ▸
//! `ldh test --on rom`). A test whose statements read what the layout map
//! does not place, or do what the ROM side does not run, is refused by
//! name at the statement; one that reads only placed state is not.

use ldh_interp::rom_refusal;
use ldh_ir::Layout;

const LAYOUT: &str = r#"{
  "$ready": "[wReady] == 1",
  "ticks": { "address": "$C001", "type": "u32" },
  "vars.lives": { "address": "$C013", "type": "u8" },
  "scene_fields.moves": { "address": "$C211", "type": "u16" },
  "actors.Hero[0].pos.x": { "address": "$C222", "type": "px" },
  "actors.Hero[0].pos.y": { "address": "$C225", "type": "px" },
  "actors.Hero[0].hp": { "address": "$C228", "type": "u8" }
}"#;

const HEAD: &str = "game G { target: dmg, edition: 1 }
sfx boop
var lives: u8 = 3
var hidden: u8 = 0
var log: u8[4]
fn twice(n: u8) -> u8 { return n * 2 }
actor Hero 8x8 {
  hp: u8 = 3
  secret: u8 = 0
}
scene Level {
  moves: u16 = 0
  spawn Hero(pos: (8, 8))
  loop { yield }
}
scene Other {
  loop { yield }
}
start Level
";

/// The refusal of the program's one test: the statement's line and why.
fn refusal(test: &str) -> Option<(u32, String)> {
    let text = format!("{HEAD}{test}");
    let parses = vec![ldh_syntax::check("g.ldh", &text)];
    let checked = ldh_check::check(&parses);
    let errors: Vec<_> = checked
        .diagnostics
        .iter()
        .filter(|d| d.severity == ldh_diag::Severity::Error)
        .map(|d| d.message.clone())
        .collect();
    assert!(errors.is_empty(), "{errors:?}");
    let typed = checked.runnable().expect("runnable");
    let layout = Layout::from_json(LAYOUT).expect("the layout");
    rom_refusal(&checked, &typed.tests[0], &layout).map(|(at, why)| (at.line, why))
}

/// The line of a test's statement: the test starts on line 20.
const BODY: u32 = 21;

fn refused(test: &str, line: u32, why: &str) {
    match refusal(test) {
        Some((l, w)) => {
            assert!(w.contains(why), "{w}");
            assert_eq!(l, line, "{w}");
        }
        None => panic!("not refused, want {why}"),
    }
}

#[test]
fn a_test_reading_only_placed_state_is_not_refused() {
    let test = "test T \"t\" {
  set lives = 2
  tick 2
  hold right until Hero.pos.x > 9 within 10
  expect lives == 2 && Hero.hp == 3 && Level.moves == 0
  expect within 3: Hero.pos == (8, 8) || ticks > 0
}
";
    assert_eq!(refusal(test), None);
}

#[test]
fn a_var_the_layout_leaves_out_is_refused_by_name() {
    refused(
        "test T \"t\" {\n  tick 1\n  expect hidden == 0\n}\n",
        BODY + 1,
        "var hidden",
    );
}

#[test]
fn an_actor_field_the_layout_leaves_out_is_refused_by_name() {
    refused(
        "test T \"t\" {\n  expect Hero.secret == 0\n}\n",
        BODY,
        "Hero's secret",
    );
}

#[test]
fn an_array_element_is_refused_both_read_and_written() {
    refused(
        "test T \"t\" {\n  expect log[1] == 0\n}\n",
        BODY,
        "an element of var log",
    );
    refused(
        "test T \"t\" {\n  set log[1] = 2\n}\n",
        BODY,
        "writes an element of var log",
    );
}

#[test]
fn the_test_only_observers_and_measurements_are_refused_by_name() {
    refused(
        "test T \"t\" {\n  expect played(boop)\n}\n",
        BODY,
        "`played`",
    );
    refused(
        "test T \"t\" {\n  expect within 2: shown(\"HI\")\n}\n",
        BODY,
        "`shown`",
    );
    refused(
        "test T \"t\" {\n  tick 1\n  expect lag == 0\n}\n",
        BODY + 1,
        "`lag`",
    );
    refused(
        "test T \"t\" {\n  tick 1\n  expect tear == 0\n}\n",
        BODY + 1,
        "`tear`",
    );
}

#[test]
fn screen_and_power_cycle_are_refused_by_name() {
    refused(
        "test T \"t\" {\n  screen \"a.png\" masking sprites\n}\n",
        BODY,
        "`screen`",
    );
    refused("test T \"t\" {\n  power_cycle\n}\n", BODY, "`power_cycle`");
}

#[test]
fn a_fn_call_in_a_condition_is_refused_by_name() {
    refused(
        "test T \"t\" {\n  expect twice(lives) == 6\n}\n",
        BODY,
        "`twice`",
    );
}

#[test]
fn a_test_in_another_scene_than_start_is_refused() {
    refused(
        "test T \"t\" in Other {\n  tick 1\n}\n",
        BODY - 1,
        "starts in scene Other",
    );
}

/// A plain statement of the body is judged as a test statement is: a
/// local is fine, its reads are checked.
#[test]
fn a_plain_statements_reads_are_checked_too() {
    assert_eq!(
        refusal("test T \"t\" {\n  let x0 = Hero.pos.x\n  tick 1\n  expect Hero.pos.x == x0\n}\n"),
        None
    );
    refused("test T \"t\" {\n  let h = hidden\n}\n", BODY, "var hidden");
}
