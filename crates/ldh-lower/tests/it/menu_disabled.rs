//! Leaf khJXue: a menu's `disabled` items computed when it opens are laid
//! out as a site per value each can take (an item's index, or one for any
//! value naming none), as a run-time `start` is (picked_waits.rs); a menu
//! whose `disabled` items are all constants stays one site.

use ldh_ir::lir::{TextWait, TextWaitRun};
use ldh_lower::LowerError;

use crate::support::lower_text;

fn menu(options: &str) -> String {
    format!(
        "game P {{ target: dmg, edition: 1 }}\nvar n: u8 = 0\nvar m: u8 = 0\nscene S {{\n  messages rows 4 at row 14\n  loop {{\n    let c = await menu [\"A\", \"B\", \"C\"] {options}\n    match c {{\n      .Pick(i) => {{ n = i }}\n      .Back => {{}}\n    }}\n  }}\n}}\nstart S\n"
    )
}

/// Each menu site's enabled items, in site order.
fn sites(options: &str) -> Vec<Vec<bool>> {
    let p = lower_text("p", &menu(options)).unwrap_or_else(|e| panic!("{e}"));
    p.text_waits
        .iter()
        .filter_map(|w: &TextWait| match &w.run {
            TextWaitRun::Menu(m) => Some(m.enabled.clone()),
            _ => None,
        })
        .collect()
}

#[test]
fn constant_disabled_items_are_one_site() {
    assert_eq!(sites("disabled [1]"), vec![vec![true, false, true]]);
}

#[test]
fn a_computed_disabled_item_is_a_site_per_item_and_one_for_none() {
    assert_eq!(
        sites("disabled [if n == 0 { 2 } else { 3 }]"),
        vec![
            vec![false, true, true],
            vec![true, false, true],
            vec![true, true, false],
            vec![true, true, true],
        ]
    );
}

#[test]
fn computed_and_constant_disabled_items_combine() {
    let s = sites("disabled [n, 0, m]");
    assert_eq!(s.len(), 16);
    assert_eq!(s[0], vec![false, true, true]);
    assert_eq!(s[15], vec![false, true, true]);
    assert_eq!(s[6], vec![false, false, false]);
}

#[test]
fn more_than_sixteen_sites_is_refused_by_name() {
    match lower_text("p", &menu("start m disabled [n]")) {
        Ok(_) => {}
        other => panic!("twelve sites refused: {other:?}"),
    }
    match lower_text("p", &menu("start m disabled [n, n]")) {
        Err(LowerError::Unsupported { what, .. }) => {
            assert!(what.contains("more than 16 sites"), "{what}");
        }
        other => panic!("not refused: {other:?}"),
    }
}
