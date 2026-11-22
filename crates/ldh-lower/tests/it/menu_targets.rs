//! Leaf FNLNGa: `await menu targets arr` lowers to a menu site whose
//! descriptor the ROM builds when it opens (text_targets.rs): where the
//! entries lie and where item k goes, a saved array's wide text fields
//! included; the forms it does not build are refused by name.

use ldh_ir::lir::{Targets, TextWaitRun};
use ldh_lower::LowerError;

use crate::support::lower_text;

fn program(decl: &str, menu: &str) -> String {
    format!(
        "game P {{ target: dmg, edition: 1, sram: 8192 }}\nrecord M {{ level: u8, name: text, hp: u8 }}\n{decl}\nvar n: u8 = 0\nscene S {{\n  messages rows 4 at row 14\n  loop {{\n    let c = await {menu}\n    match c {{\n      .Pick(i) => {{ n = i }}\n      .Back => {{}}\n    }}\n  }}\n}}\nstart S\n"
    )
}

fn targets(decl: &str, menu: &str) -> Vec<Targets> {
    let p = lower_text("p", &program(decl, menu)).unwrap_or_else(|e| panic!("{e}"));
    p.text_waits
        .iter()
        .filter_map(|w| match &w.run {
            TextWaitRun::Menu(m) => m.targets.clone(),
            _ => None,
        })
        .collect()
}

fn refused(decl: &str, menu: &str, why: &str) {
    match lower_text("p", &program(decl, menu)) {
        Err(LowerError::Unsupported { what, .. }) => assert!(what.contains(why), "{what}"),
        other => panic!("not refused for {why}: {other:?}"),
    }
}

#[test]
fn a_targets_menu_names_its_entries_and_its_rows() {
    let t = targets("var party: M[3]", "menu targets party");
    let [t] = t.as_slice() else { panic!("{t:?}") };
    assert_eq!(t.count, 3);
    assert!(t.whole, "the box rows are written whole");
    assert_eq!(t.col, 1);
    assert_eq!(t.places.len(), 3);
    assert_eq!(
        t.hp,
        t.name + (t.stride - t.name - 1),
        "hp is the entry's last byte"
    );
    assert!(t.block != 0, "the block is placed");
    let (w0, c0) = t.places[0];
    assert_eq!(c0, w0 + 1);
    assert_eq!(t.places[1].0, w0 + 32);
}

#[test]
fn an_across_targets_menu_has_one_place() {
    let t = targets("var foes: M[2]", "menu targets foes axis horizontal");
    assert_eq!(t[0].places.len(), 1);
}

#[test]
fn a_saved_arrays_entries_hold_wide_names() {
    let narrow = targets("var party: M[2]", "menu targets party")[0].stride;
    let wide = targets("var party: M[2] saved", "menu targets party")[0].stride;
    assert!(wide > narrow, "{wide} vs {narrow}");
}

#[test]
fn a_menu_of_items_has_no_targets() {
    let p = lower_text("p", &program("var party: M[2]", "menu [\"A\", \"B\"]")).unwrap();
    assert!(p.text_waits.iter().all(|w| match &w.run {
        TextWaitRun::Menu(m) => m.targets.is_none(),
        _ => true,
    }));
}

#[test]
fn a_targets_menu_with_a_start_or_disabled_is_refused_by_name() {
    let why = "a `menu targets` with a `start` or `disabled`";
    refused("var party: M[2]", "menu targets party start 1", why);
    refused("var party: M[2]", "menu targets party disabled [0]", why);
}

#[test]
fn a_targets_menu_down_rows_partly_in_its_box_is_refused_by_name() {
    refused(
        "var party: M[3]",
        "menu targets party at (1, 12)",
        "a `menu targets` down rows partly in its message box",
    );
}
