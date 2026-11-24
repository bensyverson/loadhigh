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
var target: Hero? = none
record Pair { a: u8, b: u8[2] }
var pair: Pair
var spot: v2 = (0, 0)
fn twice(n: u8) -> u8 { return n * 2 }
fn peek() -> u8 { return twice(hidden) }
actor Hero 8x8 {
  hp: u8 = 3
  secret: u8 = 0
  bag: u8[2] = [0, 0]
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

/// The line of a test's statement: the test starts on line 26.
const BODY: u32 = 27;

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

/// Leaf N9UfZG: the ROM side observes `shown` and `played`, reads its
/// measurements and compares its screen, so none is refused any more (it
/// refused each before the ROM side read them).
#[test]
fn the_test_only_observers_and_measurements_run_on_the_rom() {
    for test in [
        "test T \"t\" {\n  expect played(boop)\n}\n",
        "test T \"t\" {\n  expect within 2: shown(\"HI\")\n}\n",
        "test T \"t\" {\n  tick 1\n  expect lag == 0\n}\n",
        "test T \"t\" {\n  tick 1\n  expect tear <= lives\n}\n",
        "test T \"t\" {\n  tick 1\n  expect 0 == tear\n}\n",
        "test T \"t\" {\n  screen \"a.png\" masking sprites, hud\n}\n",
        "test T \"t\" {\n  screen \"a.png\"\n}\n",
    ] {
        assert_eq!(refusal(test), None, "{test}");
    }
}

/// A measurement is read a boundary late on the ROM (the drain that
/// tears runs after the tick's stop), so only a plain `expect` comparing
/// it with a value that reads no other measurement is judged there; a
/// wait on it, or a condition of another shape, is refused by name.
#[test]
fn a_measurement_outside_a_plain_comparison_is_refused_by_name() {
    refused(
        "test T \"t\" {\n  expect within 2: lag == 0\n}\n",
        BODY,
        "`lag` in a wait",
    );
    refused(
        "test T \"t\" {\n  hold right until tear == 0 within 3\n}\n",
        BODY,
        "`tear` in a wait",
    );
    refused(
        "test T \"t\" {\n  expect lag == 0 && lives == 3\n}\n",
        BODY,
        "a comparison of `lag` or `tear` with a value",
    );
    refused(
        "test T \"t\" {\n  expect lag == tear\n}\n",
        BODY,
        "a comparison of `lag` or `tear` with a value",
    );
    refused(
        "test T \"t\" {\n  let l = lag\n}\n",
        BODY,
        "`lag` outside an `expect`",
    );
}

/// `screen`'s masks the ROM side knows: `sprites` (the comparison is of
/// the background's cells, which no sprite covers) and `hud`; any other
/// is refused by name.
#[test]
fn a_screen_mask_the_rom_side_does_not_know_is_refused_by_name() {
    refused(
        "test T \"t\" {\n  screen \"a.png\" masking edits\n}\n",
        BODY,
        "masking edits",
    );
}

/// Leaf qMT4Z1: a line's scroll and whether a line is shown are read from
/// gbcli's raster result (`drawn`), so the ROM side runs them, in a wait
/// too, as `shown` is; the line's expression is read through, so one that
/// reads what the layout does not place is still refused.
#[test]
fn a_line_scroll_and_show_at_are_not_refused() {
    for read in [
        "scroll_x_at(3) == 0",
        "scroll_y_at(3) == 0",
        "show_at(3)",
        "!show_at(lives)",
    ] {
        let one = format!("test T \"t\" {{\n  tick 1\n  expect {read}\n}}\n");
        assert_eq!(refusal(&one), None, "{read}");
        let within = format!("test T \"t\" {{\n  expect within 3: {read}\n}}\n");
        assert_eq!(refusal(&within), None, "{read} in a wait");
    }
}

#[test]
fn a_line_read_still_reads_its_argument_through() {
    refused(
        "test T \"t\" {\n  expect show_at(hidden)\n}\n",
        BODY,
        "var hidden",
    );
    refused(
        "test T \"t\" {\n  expect scroll_x_at(hidden) == 0\n}\n",
        BODY,
        "var hidden",
    );
}

/// Leaf N9UfZG: a `fn` a condition calls is read through, its body's
/// reads checked as the condition's, through the `fn`s it calls (Sokoban's
/// S1 tests `all(crates, on_target(it.cell))`); it was refused whatever
/// it read.
#[test]
fn a_fn_call_in_a_condition_is_judged_by_its_bodys_reads() {
    assert_eq!(
        refusal("test T \"t\" {\n  expect twice(lives) == 6\n}\n"),
        None
    );
    refused(
        "test T \"t\" {\n  expect peek() == 0\n}\n",
        BODY,
        "var hidden",
    );
}

/// Leaf N9UfZG: a test `in` another scene runs on a ROM built to power on
/// there, as the interpreter's run does (it was refused).
#[test]
fn a_test_in_another_scene_than_start_is_not_refused() {
    assert_eq!(refusal("test T \"t\" in Other {\n  tick 1\n}\n"), None);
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

/// Review rv162 F2: a write the record does not carry (a whole array, a
/// reference, a record holding an array, an actor's array) could reach the
/// ROM as no poke, so the test is refused by name at the write, as 07 says
/// ("a write no poke can carry skips the test"); it ran with the write
/// dropped and blamed the ROM.
#[test]
fn a_write_the_record_does_not_carry_is_refused_by_name() {
    refused(
        "test T \"t\" {\n  set log = [1, 2, 3, 4]\n}\n",
        BODY,
        "writes var log",
    );
    refused(
        "test T \"t\" {\n  set target = none\n}\n",
        BODY,
        "writes var target",
    );
    refused(
        "test T \"t\" {\n  tick 1\n  pair.b = [1, 1]\n}\n",
        BODY + 1,
        "writes var pair",
    );
    refused(
        "test T \"t\" {\n  set pair = Pair(a: 1, b: [1, 1])\n}\n",
        BODY,
        "writes var pair",
    );
    refused(
        "test T \"t\" {\n  set Hero.bag = [1, 1]\n}\n",
        BODY,
        "writes Hero's bag",
    );
    refused(
        "test T \"t\" {\n  set Hero.bag[0] = 1\n}\n",
        BODY,
        "writes an element of Hero's bag",
    );
}

/// A write the record carries, whole or by a scalar field, is not refused
/// here: it reaches the ROM as pokes, or is refused as the run finds it.
#[test]
fn a_write_the_record_carries_is_not_refused() {
    assert_eq!(
        refusal("test T \"t\" {\n  set pair.a = 2\n  set spot = (1, 2)\n  set Hero.hp = 1\n}\n"),
        None
    );
}

/// Leaf h22o4w: the ROM side runs `power_cycle` (gbcli's power cycle,
/// which keeps the battery's RAM), so it is no longer refused (it was,
/// beside the line scroll above, before the ROM side ran it).
#[test]
fn power_cycle_is_not_refused() {
    assert_eq!(
        refusal("test T \"t\" {\n  tick 1\n  power_cycle\n  tick 1\n  expect lives == 3\n}\n"),
        None
    );
}

/// Leaf aCwvdp: the ROM side loads a test's `sav` into its save RAM
/// (`Companion::load_battery`), so it is no longer refused.
#[test]
fn sav_is_not_refused() {
    assert_eq!(
        refusal("test T \"t\" {\n  sav \"one.sav\"\n  power_cycle\n  expect lives == 3\n}\n"),
        None
    );
}

/// Leaf h22o4w: an element read below a var's field (`pair.b` is an array
/// inside a record) was admitted though the layout placed no element, and
/// judged on the interpreter's state alone. Question 925 (a) (rulings ▸
/// Hundred-eighteenth round 1): an element read of an array the layout
/// does not place is refused by name, below a field or not, an actor's
/// too.
#[test]
fn an_element_below_a_vars_field_is_refused() {
    refused(
        "test T \"t\" {\n  expect pair.b[0] == 0\n}\n",
        BODY,
        "an element of var pair",
    );
    refused(
        "test T \"t\" {\n  expect Hero.bag[1] == 0\n}\n",
        BODY,
        "an element of Hero's bag",
    );
    // With `pair.a` placed, the var itself is: its elements still are not.
    let layout = LAYOUT.replacen(
        "\n}",
        ",\n  \"vars.pair.a\": { \"address\": \"$C02F\", \"type\": \"u8\" }\n}",
        1,
    );
    let why = refusal_in(&layout, "test T \"t\" {\n  expect pair.b[0] == 0\n}\n");
    assert!(
        why.as_deref()
            .is_some_and(|w| w.contains("an element of var pair")),
        "{why:?}"
    );
    assert_eq!(
        refusal_in(&layout, "test T \"t\" {\n  expect pair.a == 0\n}\n"),
        None
    );
}

/// The refusal of the program's one test against the layout `json`.
fn refusal_in(json: &str, test: &str) -> Option<String> {
    let text = format!("{HEAD}{test}");
    let parses = vec![ldh_syntax::check("g.ldh", &text)];
    let checked = ldh_check::check(&parses);
    let typed = checked.runnable().expect("runnable");
    let layout = Layout::from_json(json).expect("the layout");
    rom_refusal(&checked, &typed.tests[0], &layout).map(|(_, why)| why)
}

/// The layout above, with `log`'s, `pair.b`'s and Hero's `bag`'s elements
/// placed, as ldh-lower places them since question 925 (a).
fn with_arrays() -> String {
    let mut extra = String::new();
    for i in 0..4 {
        extra.push_str(&format!(
            ",\n  \"vars.log[{i}]\": {{ \"address\": \"$C02{i}\", \"type\": \"u8\" }}"
        ));
    }
    for i in 0..2 {
        extra.push_str(&format!(
            ",\n  \"vars.pair.b[{i}]\": {{ \"address\": \"$C03{i}\", \"type\": \"u8\" }}"
        ));
        extra.push_str(&format!(
            ",\n  \"actors.Hero[0].bag[{i}]\": {{ \"address\": \"$C2{:02X}\", \"type\": \"u8\" }}",
            0x29 + i
        ));
    }
    extra.push_str(",\n  \"vars.pair.a\": { \"address\": \"$C02F\", \"type\": \"u8\" }");
    LAYOUT.replacen("\n}", &format!("{extra}\n}}"), 1)
}

fn refusal_with_arrays(test: &str) -> Option<String> {
    refusal_in(&with_arrays(), test)
}

/// Question 925 (a): where the layout places an array's elements, a read
/// or a write of one, below a field or not, an actor's too, runs on the
/// ROM (its record carries them, a write reaching it as pokes), and so do
/// a whole array read and written.
#[test]
fn a_placed_arrays_elements_are_read_and_written_on_the_rom() {
    for test in [
        "test T \"t\" {\n  tick 1\n  expect log[1] == 0 && pair.b[1] == 0 && Hero.bag[0] == 0\n}\n",
        "test T \"t\" {\n  expect twice(log[lives]) == 0\n}\n",
        "test T \"t\" {\n  set log[2] = 1\n  set pair.b[0] = 3\n  set Hero.bag[1] = 2\n  tick 1\n}\n",
        "test T \"t\" {\n  set log = [1, 2, 3, 4]\n  set pair = Pair(a: 1, b: [1, 1])\n  tick 1\n}\n",
        "test T \"t\" {\n  let l = log\n  expect l[0] == log[0]\n}\n",
    ] {
        assert_eq!(refusal_with_arrays(test), None, "{test}");
    }
}

/// An element's index is read too: one the layout does not place is
/// refused by name, though the element is placed.
#[test]
fn an_unplaced_index_of_a_placed_element_is_refused_by_name() {
    let why = refusal_with_arrays("test T \"t\" {\n  expect log[hidden] == 0\n}\n");
    assert!(
        why.as_deref().is_some_and(|w| w.contains("var hidden")),
        "{why:?}"
    );
    let why = refusal_with_arrays("test T \"t\" {\n  set log[hidden] = 1\n}\n");
    assert!(
        why.as_deref().is_some_and(|w| w.contains("var hidden")),
        "{why:?}"
    );
}

const SCENE_ARRAY: &str = "game G { target: dmg, edition: 1 }
scene Level {
  grid: u8[2] = [0, 0]
  rows: u8[2] = [0, 0]
  loop { yield }
}
start Level
";

/// A scene field's elements, placed (`grid`) and not (`rows`).
const SCENE_ARRAY_LAYOUT: &str = r#"{
  "$ready": "[wReady] == 1",
  "ticks": { "address": "$C001", "type": "u32" },
  "scene_fields.grid[0]": { "address": "$C211", "type": "u8" },
  "scene_fields.grid[1]": { "address": "$C212", "type": "u8" }
}"#;

#[test]
fn a_scene_fields_element_runs_on_the_rom_where_the_layout_places_it() {
    let refusal = |test: &str| {
        let text = format!("{SCENE_ARRAY}{test}");
        let parses = vec![ldh_syntax::check("g.ldh", &text)];
        let checked = ldh_check::check(&parses);
        let typed = checked.runnable().expect("runnable");
        let layout = Layout::from_json(SCENE_ARRAY_LAYOUT).expect("the layout");
        rom_refusal(&checked, &typed.tests[0], &layout).map(|(_, why)| why)
    };
    assert_eq!(
        refusal(
            "test T \"t\" {\n  set Level.grid[1] = 2\n  tick 1\n  expect Level.grid[1] == 2\n}\n"
        ),
        None
    );
    let why = refusal("test T \"t\" {\n  expect Level.rows[0] == 0\n}\n");
    assert!(
        why.as_deref()
            .is_some_and(|w| w.contains("an element of Level.rows")),
        "{why:?}"
    );
    let why = refusal("test T \"t\" {\n  set Level.rows[0] = 1\n}\n");
    assert!(
        why.as_deref()
            .is_some_and(|w| w.contains("writes an element of Level.rows")),
        "{why:?}"
    );
}

const PARTED: &str = "game G { target: dmg, edition: 1 }
sprite lead 16x16 (rest)
  part who (a, b)
  part hat from \"hat.pixels\" (cap, bare)
actor Singer 16x16 sprite lead { }
scene S {
  spawn Singer(pos: (16, 24))
  loop { yield }
}
start S
";

/// A layout that places `lead.who`'s byte (06 ▸ Trace format ▸
/// Streaming: the record's `stream.sprites.<sprite>.variants.<part>`),
/// not `lead.hat`'s.
const PARTED_LAYOUT: &str = r#"{
  "$ready": "[wReady] == 1",
  "ticks": { "address": "$C001", "type": "u32" },
  "stream.sprites.lead.variants.who": { "address": "$C010", "type": "enum:a,b" }
}"#;

fn parted_refusal(test: &str) -> Option<String> {
    let text = format!("{PARTED}{test}");
    let parses = vec![ldh_syntax::check("g.ldh", &text)];
    let checked = ldh_check::check(&parses);
    let typed = checked.runnable().expect("runnable");
    let layout = Layout::from_json(PARTED_LAYOUT).expect("the layout");
    rom_refusal(&checked, &typed.tests[0], &layout).map(|(_, why)| why)
}

/// Leaf h22o4w: a layout that places a part's byte asks the interpreter's
/// record for `stream`, where the look is; one that places none does not.
#[test]
fn a_layout_placing_a_part_asks_for_the_stream() {
    let shape = |text: &str| ldh_interp::TraceShape::from_layout(&Layout::from_json(text).unwrap());
    assert!(shape(PARTED_LAYOUT).stream);
    assert!(!shape(LAYOUT).stream);
}

/// Leaf h22o4w: a sprite part's read is compared state where the layout
/// places its byte, so it runs on the ROM; a part it does not place and
/// `pending` are still refused by name.
#[test]
fn a_part_the_layout_places_is_read_on_the_rom() {
    assert_eq!(
        parted_refusal("test T \"t\" {\n  tick 1\n  expect lead.who == .a\n}\n"),
        None
    );
    let why = parted_refusal("test T \"t\" {\n  expect lead.hat == .cap\n}\n");
    assert!(
        why.as_deref().is_some_and(|w| w.contains("lead.hat")),
        "{why:?}"
    );
    let why = parted_refusal("test T \"t\" {\n  expect !lead.pending\n}\n");
    assert!(
        why.as_deref().is_some_and(|w| w.contains("pending")),
        "{why:?}"
    );
}

const CANVASES: &str = "game G { target: dmg, edition: 1 }
canvas pad 16x16
canvas side 8x8
var busy: bool = false
scene S {
  plot(pad, 1, 2, 3)
  loop { yield }
}
start S
";

const CANVAS_LAYOUT: &str = r#"{
  "ticks": { "address": "$C001", "type": "u32" },
  "$canvases": {
    "pad": { "buffer": "$C100", "bytes": 64, "dirty": "$C140", "tiles": 4 },
    "side": { "buffer": "$C200", "bytes": 16, "dirty": "$C210", "tiles": 1 }
  }
}"#;

fn canvas_refusal(json: &str, test: &str) -> Option<String> {
    let text = format!("{CANVASES}{test}");
    let parses = vec![ldh_syntax::check("g.ldh", &text)];
    let checked = ldh_check::check(&parses);
    let typed = checked.runnable().expect("runnable");
    let layout = Layout::from_json(json).expect("the layout");
    rom_refusal(&checked, &typed.tests[0], &layout).map(|(_, why)| why)
}

/// Leaf bclJUH (4): a canvas's `ink_at`, `extent` and `pending` are read
/// on the ROM through the record's `canvases.<name>.sum` and `.dirty`
/// (06 ▸ Trace format ▸ Canvases in the trace), compared at every tick, so
/// a layout that places the canvas lets a condition read them; its sides
/// are constants and read nothing.
#[test]
fn a_canvas_the_layout_places_is_read_on_the_rom() {
    for test in [
        "test T \"t\" {\n  tick 1\n  expect ink_at(pad, 1, 2) == 3\n}\n",
        "test T \"t\" {\n  tick 1\n  expect !pad.pending\n}\n",
        "test T \"t\" {\n  expect extent(side, 0, 0, 1) == 0\n}\n",
        "test T \"t\" {\n  let h: canvas = pad\n  expect h.pending == false && ink_at(h, 0, 0) == 0\n}\n",
        "test T \"t\" {\n  expect pad.width == 16\n}\n",
    ] {
        assert_eq!(canvas_refusal(CANVAS_LAYOUT, test), None, "{test}");
    }
}

/// A layout that places no canvas, or not the one read, leaves the read to
/// the interpreter alone, so the test is refused by name.
#[test]
fn a_canvas_the_layout_leaves_out_is_refused_by_name() {
    let none = r#"{ "ticks": { "address": "$C001", "type": "u32" } }"#;
    let only_side = r#"{ "$canvases": {
  "side": { "buffer": "$C200", "bytes": 16, "dirty": "$C210", "tiles": 1 } } }"#;
    let reads = [
        ("ink_at(pad, 1, 2) == 3", "ink_at", "canvas pad"),
        ("!pad.pending", "pending", "canvas pad"),
        ("extent(pad, 0, 0, 1) == 0", "extent", "canvas pad"),
    ];
    for (cond, word, what) in reads {
        let test = format!("test T \"t\" {{\n  expect {cond}\n}}\n");
        for json in [none, only_side] {
            let why = canvas_refusal(json, &test).unwrap_or_default();
            assert!(
                why.contains(what) && why.contains("layout does not place"),
                "{word}: {why:?}"
            );
        }
    }
    // The canvas the layout does place is still read.
    assert_eq!(
        canvas_refusal(
            only_side,
            "test T \"t\" {\n  expect ink_at(side, 0, 0) == 0\n}\n"
        ),
        None
    );
    // A handle may hold any canvas: one placed canvas is not enough to
    // say which, none is.
    let why = canvas_refusal(
        none,
        "test T \"t\" {\n  let h: canvas = pad\n  expect !h.pending\n}\n",
    )
    .unwrap_or_default();
    assert!(why.contains("a canvas through a handle"), "{why:?}");
    // The sides read nothing, whatever the layout holds.
    assert_eq!(
        canvas_refusal(none, "test T \"t\" {\n  expect pad.width == 16\n}\n"),
        None
    );
}
