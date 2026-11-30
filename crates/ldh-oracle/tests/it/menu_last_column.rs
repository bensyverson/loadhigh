//! A menu or choice row has no ▼, so it draws into the box's last column,
//! 19, which the checker allows (issue Rty072): the ROM's cells there agree
//! with the interpreter's, for a `dialog`'s choice, a menu item, the menu
//! that follows it, and a horizontal menu whose cursor stands in column 19.

use crate::text_waits::box_series;

const LAST_COLUMN: &str = r#"game TwLastCol { target: dmg, edition: 1 }
var k: u8 = 0
scene S {
  messages rows 4 at row 14
  wait 1
  let a = await dialog "GO" choice ["BCDEFGHI", "JKLMNOPQ"]
  await menu ["BCDEFGHIJKLMNOPQRS", "X"]
  await menu ["SHORT"]
  let b = await menu ["BCDEFGHIJKLMNOPQ", ""] axis horizontal
  loop {
    k += 1
    yield
  }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rows_ending_in_column_19_agree() {
    let presses: [(u32, &[&str]); 4] = [(10, &["right"]), (14, &["a"]), (22, &["a"]), (30, &["a"])];
    let Some(d) = box_series("mlc-rows", LAST_COLUMN, &presses, &[8, 12, 20, 28, 36], 14) else {
        return;
    };
    assert!(d.is_empty(), "{}", d.join("\n"));
}
