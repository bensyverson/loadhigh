//! D-FONT-MISSING-GLYPH reaches every text the game draws (leaf `WnX6Em`;
//! review rv213): a text picked from a constant array by an index (a
//! top-level `let`'s, a table's column, a field of a `let` array of
//! records), every value it can take; a text passed to a callable's
//! parameter that it draws; and a `say` or `dialog` in a task, a proc or an
//! actor, judged against the box font of each scene that can run it.

use ldh_ir::lir::{FontArt, FontArtGlyph};

fn font(name: &str, keys: &str) -> FontArt {
    FontArt {
        name: name.to_owned(),
        glyphs: keys
            .chars()
            .map(|k| FontArtGlyph {
                key: k.to_string(),
                width: 8,
                rows: [0; 8],
            })
            .collect(),
    }
}

/// The fonts: `talk` lacks Q and Z, `big` lacks Q and W.
fn fonts() -> Vec<FontArt> {
    vec![
        font("talk", "ABCDEFGHIJKLMNOPRSTUVWXY\u{25BC}"),
        font("big", "ABCDEFGHIJKLMNOPRSTUVXYZ\u{25B6}"),
    ]
}

const HEAD: &str = "game G { target: dmg, edition: 1, font: big }\nfont talk fixed from \"assets/fonts/talk.yaff\"\nfont big fixed from \"assets/fonts/big.yaff\"\nvar lang: u8 = 0\n";

/// Each D-FONT-MISSING-GLYPH of `src` (after HEAD), as `line:col message`.
fn missing(src: &str) -> Vec<String> {
    let src = format!("{HEAD}{src}");
    let parses = [ldh_syntax::check("t.ldh", &src)];
    assert!(parses[0].errors().is_empty(), "{:?}", parses[0].errors());
    let checked = ldh_check::check(&parses);
    let errors: Vec<_> = checked
        .diagnostics
        .iter()
        .filter(|d| d.severity == ldh_diag::Severity::Error)
        .map(|d| format!("{} {}", d.code.name(), d.message))
        .collect();
    assert!(errors.is_empty(), "the program checks: {errors:?}\n{src}");
    ldh_check::missing_glyphs(&checked, &fonts())
        .iter()
        .map(|d| format!("{}:{} {}", d.primary.line, d.primary.col, d.message))
        .collect()
}

fn clean(src: &str) {
    assert_eq!(missing(src), Vec::<String>::new(), "{src}");
}

/// A scene with a box in `talk` whose script is `body`.
fn boxed(body: &str) -> String {
    format!(
        "scene S {{\n  messages rows 4 at row 14 font talk\n{body}  loop {{ yield }}\n}}\nstart S\n"
    )
}

/// A scene with no box whose script is `body`.
fn plain(body: &str) -> String {
    format!("scene S {{\n{body}  loop {{ yield }}\n}}\nstart S\n")
}

// ---- a text picked from a constant array -----------------------------------

#[test]
fn a_say_picked_by_a_variable_index_judges_every_element() {
    let src = format!(
        "let X = [\"HI\", \"QI\"]\n{}",
        boxed("  await say X[lang]\n")
    );
    assert_eq!(missing(&src), ["5:16 'Q' (U+0051) is not in font talk"]);
}

#[test]
fn a_say_picked_from_an_array_the_font_holds_is_clean() {
    clean(&format!(
        "let X = [\"HI\", \"OK\"]\n{}",
        boxed("  await say X[lang]\n")
    ));
}

#[test]
fn a_dialog_and_its_choices_picked_by_an_index_are_judged() {
    let src = format!(
        "let ASK = [\"GO\", \"QO\"]\nlet YES = [\"Y\", \"W\"]\nlet NO = [\"N\", \"Z\"]\n{}",
        boxed("  let c = await dialog ASK[lang] choice [YES[lang], NO[lang]]\n")
    );
    assert_eq!(
        missing(&src),
        [
            "5:18 'Q' (U+0051) is not in font talk",
            "7:16 'Z' (U+005A) is not in font talk",
        ]
    );
}

#[test]
fn menu_items_and_center_picked_by_an_index_draw_in_the_game_font() {
    let src = format!(
        "let TALK = [\"TALK\", \"WALK\"]\nlet START = [\"GO\", \"QO\"]\n{}",
        plain("  center(START[lang], 3)\n  let c = await menu [TALK[lang], \"OK\"]\n")
    );
    assert_eq!(
        missing(&src),
        [
            "5:21 'W' (U+0057) is not in font big",
            "6:20 'Q' (U+0051) is not in font big",
        ]
    );
}

#[test]
fn a_text_statement_picked_by_an_index_draws_in_its_font_clause() {
    let src = format!(
        "let X = [\"HI\", \"ZI\"]\n{}",
        plain("  text X[lang] at (0, 0) on bg font talk\n  text X[lang] at (0, 1) on bg\n")
    );
    assert_eq!(missing(&src), ["5:16 'Z' (U+005A) is not in font talk"]);
}

#[test]
fn a_constant_index_judges_only_the_element_it_picks() {
    let src = format!(
        "let X = [\"HI\", \"QI\", \"ZI\"]\n{}",
        boxed("  await say X[2]\n")
    );
    assert_eq!(missing(&src), ["5:22 'Z' (U+005A) is not in font talk"]);
}

/// Question 985: each scene says its own language's element at an index a
/// top-level `let` names, in a box whose font holds only that language's
/// glyphs.
#[test]
fn an_index_a_let_names_judges_only_its_element_in_each_scenes_box() {
    let src = "let EN: u8 = 0\nlet JP: u8 = 1\nlet LINES = [\"QI\", \"WI\"]\nscene S {\n  messages rows 4 at row 14 font big\n  await say LINES[EN]\n  goto T\n}\nscene T {\n  messages rows 4 at row 14 font talk\n  await say LINES[JP]\n  loop { yield }\n}\nstart S\n";
    assert_eq!(
        missing(src),
        ["7:14 'Q' (U+0051) is not in font big",],
        "big lacks Q and W, talk lacks Q and Z: S says QI in big"
    );
    let ok = src.replace("[\"QI\", \"WI\"]", "[\"ZI\", \"WI\"]");
    clean(&ok);
}

#[test]
fn a_table_column_picked_by_an_index_judges_every_row() {
    let src = format!(
        "record Word {{ s: text, n: u8 }}\ntable WORDS: Word (s, n) {{\n  \"HI\" 1\n  \"QI\" 2\n}}\n{}",
        boxed("  await say WORDS[lang].s\n")
    );
    assert_eq!(missing(&src), ["8:3 'Q' (U+0051) is not in font talk"]);
}

#[test]
fn a_field_of_a_let_array_of_records_picked_by_an_index_is_judged() {
    let src = format!(
        "record Words {{ hi: text, bye: text }}\nlet W = [Words(hi: \"HI\", bye: \"BYE\"), Words(hi: \"QI\", bye: \"OK\")]\n{}",
        boxed("  await say W[lang].hi\n")
    );
    assert_eq!(missing(&src), ["6:49 'Q' (U+0051) is not in font talk"]);
}

#[test]
fn a_let_text_named_bare_is_judged() {
    let src = format!("let X = \"QI\"\n{}", boxed("  await say X\n"));
    assert_eq!(missing(&src), ["5:9 'Q' (U+0051) is not in font talk"]);
}

// ---- a text passed to a callable that draws it -----------------------------

#[test]
fn a_text_a_proc_centers_through_its_parameter_is_judged_at_each_call() {
    let src = format!(
        "let ROOM = [\"HALL\", \"QUAD\"]\nproc show_room(name: text) {{\n  center(name, 1)\n}}\n{}",
        plain("  show_room(ROOM[lang])\n  show_room(\"ZOO\")\n")
    );
    assert_eq!(missing(&src), ["5:21 'Q' (U+0051) is not in font big"]);
}

#[test]
fn a_text_a_task_says_through_its_parameter_takes_the_awaiting_scenes_box() {
    let src = format!(
        "task speak(s: text) {{\n  await say s\n}}\nproc relay(s: text) {{\n  center(s, 1)\n}}\n{}",
        boxed("  await speak(\"QI\")\n  relay(\"WOO\")\n")
    );
    assert_eq!(
        missing(&src),
        [
            "13:15 'Q' (U+0051) is not in font talk",
            "14:9 'W' (U+0057) is not in font big",
        ]
    );
}

#[test]
fn a_parameter_passed_on_through_a_second_callable_is_judged() {
    let src = format!(
        "proc inner(t: text) {{\n  center(t, 1)\n}}\nproc outer(t: text) {{\n  inner(t)\n}}\n{}",
        plain("  outer(\"QI\")\n")
    );
    assert_eq!(missing(&src), ["12:9 'Q' (U+0051) is not in font big"]);
}

#[test]
fn a_parameter_the_callable_never_draws_is_not_judged() {
    clean(&format!(
        "proc keep(t: text, n: u8) {{\n  lang = n\n}}\n{}",
        plain("  keep(\"QZ\", 1)\n")
    ));
}

// ---- a say in code a scene runs --------------------------------------------

#[test]
fn a_say_in_an_awaited_task_takes_the_awaiting_scenes_box_font() {
    let src = format!(
        "task t() {{\n  await say \"QI\"\n}}\n{}",
        boxed("  await t()\n")
    );
    assert_eq!(missing(&src), ["6:13 'Q' (U+0051) is not in font talk"]);
}

#[test]
fn a_say_in_a_task_reached_through_another_task_and_a_handler_is_judged() {
    let src = "task t() {\n  await say \"QI\"\n}\ntask u() {\n  await t()\n}\nscene S {\n  messages rows 4 at row 14 font talk\n  on press a {\n    await u()\n  }\n  loop { yield }\n}\nstart S\n";
    assert_eq!(missing(src), ["6:13 'Q' (U+0051) is not in font talk"]);
}

#[test]
fn a_task_run_by_two_scenes_is_judged_against_each_box_font() {
    let src = "task t() {\n  await say \"QW\"\n}\nscene S {\n  messages rows 4 at row 14 font talk\n  await t()\n  goto T\n}\nscene T {\n  messages rows 4 at row 14 font big\n  await t()\n  loop { yield }\n}\nstart S\n";
    assert_eq!(
        missing(src),
        [
            "6:13 'Q' (U+0051) is not in font talk",
            "6:13 'Q' (U+0051) is not in font big",
            "6:13 'W' (U+0057) is not in font big",
        ]
    );
}

#[test]
fn a_task_whose_glyphs_the_awaiting_box_holds_is_clean() {
    clean(
        "task t() {\n  await say \"WHY\"\n}\nscene S {\n  messages rows 4 at row 14 font talk\n  await t()\n  loop { yield }\n}\nstart S\n",
    );
}

#[test]
fn a_say_in_an_actor_a_box_scene_holds_takes_its_box_font() {
    let src = format!(
        "actor A 8x8 {{\n  await say \"QI\"\n}}\n{}",
        boxed("  spawn A(pos: (0, 0))\n")
    );
    assert_eq!(missing(&src), ["6:13 'Q' (U+0051) is not in font talk"]);
}

#[test]
fn a_task_no_scene_runs_is_judged_by_no_box() {
    clean(&format!(
        "task t() {{\n  await say \"QZ\"\n}}\n{}",
        boxed("")
    ));
}

// ---- the walk over the code scenes run (leaf `xskPjX`) ---------------------

/// How long the chains below are: past the depth a walk that recursed
/// through calls could take on the test thread's 2 MiB stack.
const CHAIN: usize = 6000;

#[test]
fn a_say_at_the_end_of_a_long_chain_of_tasks_takes_the_scenes_box() {
    let mut src = String::new();
    for i in 0..CHAIN {
        src.push_str(&format!("task t{i}() {{\n  await t{}()\n}}\n", i + 1));
    }
    src.push_str(&format!("task t{CHAIN}() {{\n  await say \"QI\"\n}}\n"));
    src.push_str(&boxed("  await t0()\n"));
    assert_eq!(
        missing(&src),
        [format!(
            "{}:13 'Q' (U+0051) is not in font talk",
            3 * CHAIN + 6
        )]
    );
}

#[test]
fn a_parameter_passed_down_a_long_chain_is_judged_at_the_first_call() {
    // Each proc is declared before the one it passes the text on to.
    let mut src = String::new();
    for i in 0..CHAIN {
        src.push_str(&format!("proc p{i}(t: text) {{\n  p{}(t)\n}}\n", i + 1));
    }
    src.push_str(&format!("proc p{CHAIN}(t: text) {{\n  center(t, 1)\n}}\n"));
    src.push_str(&plain("  p0(\"QI\")\n"));
    assert_eq!(
        missing(&src),
        [format!(
            "{}:6 'Q' (U+0051) is not in font big",
            3 * CHAIN + 9
        )]
    );
}

#[test]
fn an_actor_two_scenes_hold_is_judged_against_each_box_font() {
    let src = "actor A 8x8 {\n  await say \"QW\"\n}\nscene S {\n  messages rows 4 at row 14 font talk\n  spawn A(pos: (0, 0))\n  goto T\n}\nscene T {\n  messages rows 4 at row 14 font big\n  spawn A(pos: (0, 0))\n  goto U\n}\nscene U {\n  messages rows 4 at row 14 font talk\n  spawn A(pos: (0, 0))\n  loop { yield }\n}\nstart S\n";
    assert_eq!(
        missing(src),
        [
            "6:13 'Q' (U+0051) is not in font talk",
            "6:13 'Q' (U+0051) is not in font big",
            "6:13 'W' (U+0057) is not in font big",
        ]
    );
}
