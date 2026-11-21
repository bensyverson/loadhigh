//! D-FIXED-ROW-UNDECLARED reaches the code a scene runs (leaf `WnX6Em`):
//! a `text` or a `menu` in a proc, a task or an actor draws on the fixed
//! layer of the scene running it, so one at a constant row outside every
//! row that scene declares is refused at the draw, naming the first such
//! scene in declaration order, once; before, it checked clean and stopped
//! both executors (`fixed_row_undeclared`). A row known only at run time in
//! a scene with rows is still the debug check's.

use super::rv101_probes::all;

const PROC: &str = "proc banner() {\n  text \"X\" at (0, 3)\n}\n";

fn box_scene(name: &str, body: &str) -> String {
    format!(
        "scene {name} {{\n  messages rows 4 at row 14\n  wait 1\n{body}  loop {{ yield }}\n}}\n"
    )
}

fn clean(src: &str) {
    assert_eq!(all(src), Vec::<String>::new(), "{src}");
}

#[test]
fn a_text_in_a_proc_outside_the_box_rows_is_refused() {
    let src = format!("{PROC}{}start S\n", box_scene("S", "  banner()\n"));
    assert_eq!(
        all(&src),
        [
            "t.ldh:2:19 D-FIXED-ROW-UNDECLARED: text at row 3 is on the fixed layer, outside the rows scene S declares (rows 14 to 17), so it never shows"
        ]
    );
}

#[test]
fn a_text_in_a_proc_in_the_box_rows_or_on_bg_or_in_a_plain_scene_is_clean() {
    clean(&format!(
        "proc banner() {{\n  text \"X\" at (0, 15)\n}}\n{}start S\n",
        box_scene("S", "  banner()\n")
    ));
    clean(&format!(
        "proc banner() {{\n  text \"X\" at (0, 3) on bg\n}}\n{}start S\n",
        box_scene("S", "  banner()\n")
    ));
    clean(&format!(
        "{PROC}scene S {{\n  banner()\n  loop {{ yield }}\n}}\nstart S\n"
    ));
}

#[test]
fn a_proc_no_scene_calls_is_not_judged() {
    clean(&format!("{PROC}{}start S\n", box_scene("S", "")));
}

#[test]
fn a_text_in_an_awaited_task_and_in_a_proc_it_calls_is_refused() {
    let src = format!(
        "{PROC}task t() {{\n  text \"Y\" at (0, 5)\n  banner()\n  wait 1\n}}\n{}start S\n",
        box_scene("S", "  await t()\n")
    );
    assert_eq!(
        all(&src),
        [
            "t.ldh:2:19 D-FIXED-ROW-UNDECLARED: text at row 3 is on the fixed layer, outside the rows scene S declares (rows 14 to 17), so it never shows",
            "t.ldh:5:19 D-FIXED-ROW-UNDECLARED: text at row 5 is on the fixed layer, outside the rows scene S declares (rows 14 to 17), so it never shows",
        ]
    );
}

#[test]
fn a_proc_called_by_two_box_scenes_is_refused_once_naming_the_first() {
    let src = format!(
        "{PROC}{}{}start S\n",
        box_scene("S", "  banner()\n  on press a {\n    goto T\n  }\n"),
        box_scene("T", "  banner()\n")
    );
    assert_eq!(
        all(&src),
        [
            "t.ldh:2:19 D-FIXED-ROW-UNDECLARED: text at row 3 is on the fixed layer, outside the rows scene S declares (rows 14 to 17), so it never shows"
        ]
    );
}

#[test]
fn a_proc_called_by_a_plain_scene_and_a_box_scene_names_the_box_scene() {
    let src = format!(
        "{PROC}scene P {{\n  banner()\n  goto S\n}}\n{}start P\n",
        box_scene("S", "  banner()\n")
    );
    assert_eq!(
        all(&src),
        [
            "t.ldh:2:19 D-FIXED-ROW-UNDECLARED: text at row 3 is on the fixed layer, outside the rows scene S declares (rows 14 to 17), so it never shows"
        ]
    );
}

#[test]
fn a_text_in_an_actor_a_box_scene_holds_is_refused() {
    let src = format!(
        "actor A 8x8 {{\n  text \"X\" at (0, 3)\n  loop {{ yield }}\n}}\n{}start S\n",
        box_scene("S", "  spawn A(pos: (0, 0))\n")
    );
    assert_eq!(
        all(&src),
        [
            "t.ldh:2:19 D-FIXED-ROW-UNDECLARED: text at row 3 is on the fixed layer, outside the rows scene S declares (rows 14 to 17), so it never shows"
        ]
    );
}

#[test]
fn a_menu_in_a_task_at_an_undeclared_row_is_refused() {
    let src = format!(
        "task pick() {{\n  let c = await menu [\"A\", \"B\"] at (1, 3)\n}}\n{}start S\n",
        box_scene("S", "  await pick()\n")
    );
    assert_eq!(
        all(&src),
        [
            "t.ldh:2:40 D-FIXED-ROW-UNDECLARED: menu at row 3 is on the fixed layer, outside the rows scene S declares (rows 14 to 17), so it never shows"
        ]
    );
}

#[test]
fn a_row_a_parameter_gives_is_the_debug_checks_in_a_scene_with_rows() {
    clean(&format!(
        "proc at_row(r: u8) {{\n  text \"X\" at (0, r)\n}}\n{}start S\n",
        box_scene("S", "  at_row(3)\n")
    ));
}

#[test]
fn a_text_on_fixed_in_a_proc_a_scene_with_no_rows_runs_is_refused_at_any_row() {
    let src = "proc at_row(r: u8) {\n  text \"X\" at (0, r) on fixed\n}\nscene S {\n  at_row(3)\n  loop { yield }\n}\nstart S\n";
    assert_eq!(
        all(src),
        [
            "t.ldh:2:19 D-FIXED-ROW-UNDECLARED: text at row r is on the fixed layer, outside the rows scene S declares (none: it has no hud or messages), so it never shows"
        ]
    );
}

// ---- the walk over the code scenes run (leaf `xskPjX`) ---------------------

/// How long the chains below are: past the depth a walk that recursed
/// through calls could take on the test thread's 2 MiB stack.
const CHAIN: usize = 6000;

/// Procs `p0` to `p{CHAIN}`, each calling the next, the last drawing a
/// text at row 3 on line `3 * CHAIN + 2`.
fn proc_chain() -> String {
    let mut s = String::new();
    for i in 0..CHAIN {
        s.push_str(&format!("proc p{i}() {{\n  p{}()\n}}\n", i + 1));
    }
    s.push_str(&format!("proc p{CHAIN}() {{\n  text \"X\" at (0, 3)\n}}\n"));
    s
}

#[test]
fn a_text_at_the_end_of_a_long_chain_of_calls_is_refused() {
    let src = format!("{}{}start S\n", proc_chain(), box_scene("S", "  p0()\n"));
    assert_eq!(
        all(&src),
        [format!(
            "t.ldh:{}:19 D-FIXED-ROW-UNDECLARED: text at row 3 is on the fixed layer, outside the rows scene S declares (rows 14 to 17), so it never shows",
            3 * CHAIN + 2
        )]
    );
}

/// A scene whose box is at rows 0 to 3, so row 15 is none of its rows.
fn top_box_scene(name: &str, body: &str) -> String {
    format!("scene {name} {{\n  messages rows 4 at row 0\n  wait 1\n{body}  loop {{ yield }}\n}}\n")
}

#[test]
fn an_actor_and_a_proc_two_scenes_of_different_rows_run_are_judged_by_each() {
    // Scene S shows row 15, T does not, and U (S's rows again) does: each
    // draw is refused once, naming T.
    let src = format!(
        "proc banner() {{\n  text \"X\" at (0, 15)\n}}\nactor A 8x8 {{\n  text \"Y\" at (0, 15)\n  banner()\n  loop {{ yield }}\n}}\n{}{}{}start S\n",
        box_scene(
            "S",
            "  spawn A(pos: (0, 0))\n  banner()\n  on press a {\n    goto T\n  }\n"
        ),
        top_box_scene(
            "T",
            "  spawn A(pos: (0, 0))\n  on press a {\n    goto U\n  }\n"
        ),
        box_scene("U", "  spawn A(pos: (0, 0))\n  banner()\n"),
    );
    assert_eq!(
        all(&src),
        [
            "t.ldh:2:19 D-FIXED-ROW-UNDECLARED: text at row 15 is on the fixed layer, outside the rows scene T declares (rows 0 to 3), so it never shows",
            "t.ldh:5:19 D-FIXED-ROW-UNDECLARED: text at row 15 is on the fixed layer, outside the rows scene T declares (rows 0 to 3), so it never shows",
        ]
    );
}
