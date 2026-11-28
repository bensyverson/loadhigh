//! The lints on a file's text: L-LONG-FILE.

use crate::support::{GAME, one, silent};

fn padded(lines: usize) -> String {
    let mut src = format!("{GAME}scene S {{\n  wait 1\n}}\nstart S\n");
    while src.lines().count() < lines {
        src.push_str("// padding\n");
    }
    src
}

#[test]
fn a_file_of_400_lines_or_more_is_long() {
    let d = one(&padded(400), "L-LONG-FILE");
    assert_eq!(d.message, "t.ldh is 400 lines; a module stays under 400");
    assert_eq!(
        d.remedy.as_deref(),
        Some(
            "move part of it into another .ldh in the same folder: a folder is one program, with no use line"
        )
    );
    assert_eq!((d.primary.line, d.primary.col), (1, 1));
}

#[test]
fn a_file_under_400_lines_is_not_long() {
    silent(&padded(399), "L-LONG-FILE");
}
