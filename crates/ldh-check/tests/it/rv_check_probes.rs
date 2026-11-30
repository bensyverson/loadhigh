//! Review rv-check's probes of 6bd98094 (box width checks) and 796f7261
//! (map grid faults).

use super::rv101_probes::all;

fn map(legend: &str, grid: &str) -> String {
    format!(
        "tiles ts (empty, wall)\nmap level cell 8 ram legend {{ {legend} }} \"\"\"\n{grid}\"\"\"\n"
    )
}

/// A repeat of `*`, a character the legend may name, read before 796f7261.
#[test]
fn rv_check_a_repeat_of_a_star_is_read() {
    let src = map("'.': empty, '*': wall", "{**3}\n...\n");
    assert_eq!(all(&src), Vec::<String>::new());
}

/// A multibyte legend character: the fault's row and column count cells,
/// and the diagnostic points at the character.
#[test]
fn rv_check_a_fault_after_a_multibyte_cell_points_at_its_character() {
    let src = map("'木': empty, '#': wall", "木木\n木x\n");
    assert_eq!(
        all(&src),
        [
            "t.ldh:4:2 D-MAP-CELL-CHARACTER: map level row 2 column 2 is x, which the legend does not name"
        ]
    );
}

/// A repeat after a multibyte character, then a short row.
#[test]
fn rv_check_a_repeat_after_a_multibyte_cell_counts_cells() {
    let src = map("'木': empty, '#': wall", "木{#*3}\n木#\n");
    assert_eq!(
        all(&src),
        [
            "t.ldh:4:1 D-MAP-ROW-WIDTH: map level row 2 is 2 cells wide, and the map's width is 4 cells"
        ]
    );
}

/// An 18-glyph menu item ends in column 19, which the interpreter draws
/// whole (the box's window is 20 columns, 0 to 19).
#[test]
#[ignore = "red probe (issue Rty072): D-CHOICE-TOO-WIDE refuses column 19, which the window shows"]
fn rv_check_an_eighteen_glyph_menu_item_is_drawn_whole_so_checks() {
    let src = format!(
        "scene S {{\n  messages rows 4 at row 14\n  await menu [\"{}\"]\n  wait 9\n}}\nstart S\n",
        "B".repeat(18)
    );
    assert_eq!(all(&src), Vec::<String>::new());
}
