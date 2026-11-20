//! The interpreter's save memory under `game { save_slots: N }` (rulings ▸
//! Hundred-ninth round 1) and with a saved map handle (review rv165 F2):
//! both the bytes ldh-ir's format gives, the ones the ROM writes.

use ldh_interp::RunOptions;
use ldh_ir::ast::AssetId;
use ldh_ir::sav::{self, Image, Layout};

use crate::sav_image::{GAME, battery_after, same_bytes, tag_of, typed, vars_after};
use crate::support::{check, parse_clean};

fn slots_game(n: u8) -> String {
    format!("game G {{ target: dmg, edition: 1, sram: 8192, save_slots: {n} }}\n")
}

/// Slot k lies k strides past the header, each stride the bank past the
/// header divided by N, as ldh-ir lays it.
#[test]
fn save_slots_lays_slot_k_at_k_strides() {
    let src = format!(
        "{}var a: u8 = 7 saved\nvar b: u16 = 513 saved\nscene S {{\n  save(2)\n  wait 10\n}}\nstart S\n",
        slots_game(4)
    );
    let files = parse_clean("t.ldh", &src);
    let checked = check(&files);
    let p = typed(&checked);
    let records = vec![(tag_of(p, "a"), vec![7]), (tag_of(p, "b"), vec![1, 2])];
    let layout = Layout::of(8192, Some(4), &[1, 2]).unwrap();
    assert_eq!(layout.slots, 4);
    let mut want = Image::blank(8192);
    assert!(want.save(layout, 2, &records));
    let got = battery_after(&src, &RunOptions::default(), 1).expect("a battery");
    same_bytes(&got, want.bytes());
}

/// A rebuild that keeps N and grows the saved set keeps slot 1's save:
/// the new build saves slot 0 without starting the header over, and
/// slot 1 still restores, its known record copied.
#[test]
fn a_rebuild_with_a_grown_saved_set_keeps_slot_1() {
    let old = format!(
        "{}var a: u8 = 7 saved\nscene S {{\n  save(1)\n  wait 10\n}}\nstart S\n",
        slots_game(3)
    );
    let battery = battery_after(&old, &RunOptions::default(), 1).unwrap();
    let new = format!(
        "{}var a: u8 = 0 saved\nvar more: u8[20] saved\nvar ok: bool = false\nvar had: bool = false\n\
         scene S {{\n  save(0)\n  had = has_save(0)\n  a = 0\n  ok = restore(1)\n  wait 10\n}}\nstart S\n",
        slots_game(3)
    );
    let options = RunOptions {
        battery: Some(battery),
        ..RunOptions::default()
    };
    let v = vars_after(&new, &options, 1);
    assert_eq!(v["had"], 1);
    assert_eq!(v["ok"], 1, "slot 1 kept its save");
    assert_eq!(v["a"], 7);
}

const MAPS: &str = "tiles tt (empty, wall)\n\
     map m cell 8 legend { '.': empty, '#': wall } \"\"\"\n#.\n\"\"\"\n\
     map k cell 8 legend { '.': empty, '#': wall } \"\"\"\n.#\n\"\"\"\n";

/// A saved map handle's record is its map's place among the maps, one
/// byte, in the image (the ROM's handle; review rv165 F2), not a value
/// kept beside it. The typed AST lists assets (and globals) by name, so
/// `k` is the first map and `m` the second.
#[test]
fn a_saved_map_handle_is_its_maps_place_in_the_image() {
    let src = format!(
        "{GAME}{MAPS}var cur: map = k saved\nvar best: u8 = 9 saved\n\
         scene S {{\n  cur = m\n  save(0)\n  wait 10\n}}\nstart S\n"
    );
    let files = parse_clean("t.ldh", &src);
    let checked = check(&files);
    let p = typed(&checked);
    let m = p.assets.iter().position(|a| a.name == "m").unwrap();
    assert_eq!(sav::map_handle(p, AssetId(m as u32)), Some(1));
    let image = |name: &str| if name == "cur" { vec![1] } else { vec![9] };
    // In the typed AST's order, which both executors follow.
    let records: Vec<(u16, Vec<u8>)> = (p.globals.iter())
        .filter(|g| g.saved)
        .map(|g| (tag_of(p, &g.name), image(&g.name)))
        .collect();
    let mut want = Image::blank(8192);
    assert!(want.save(Layout::new(8192, &[1, 1]).unwrap(), 0, &records));
    let got = battery_after(&src, &RunOptions::default(), 1).expect("a battery");
    same_bytes(&got, want.bytes());
}

/// The handle comes back from a `.sav` given at power-on.
#[test]
fn a_saved_map_handle_restores_from_a_given_battery() {
    let saver = format!(
        "{GAME}{MAPS}var cur: map = k saved\nscene S {{\n  cur = m\n  save(0)\n  wait 10\n}}\nstart S\n"
    );
    let battery = battery_after(&saver, &RunOptions::default(), 1).unwrap();
    let src = format!(
        "{GAME}{MAPS}var cur: map = k saved\nvar is_m: bool = false\n\
         scene S {{\n  restore(0)\n  is_m = cur == m\n  wait 10\n}}\nstart S\n"
    );
    let options = RunOptions {
        battery: Some(battery),
        ..RunOptions::default()
    };
    assert_eq!(vars_after(&src, &options, 1)["is_m"], 1);
}
