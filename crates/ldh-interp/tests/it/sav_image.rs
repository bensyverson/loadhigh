//! The interpreter's save memory is the `.sav` image (05 ▸ Save/SRAM,
//! Revision 690; leaf YIZDr7): `save(slot)` writes the slot's records in
//! ldh-ir's format, each `saved` var's value as its layout image (the
//! bytes its WRAM copy holds on the ROM), so the interpreter's slot bytes
//! can be compared with the ROM's SRAM. A battery given at power-on is
//! what `restore` reads.

use ldh_interp::{Interp, RunOptions};
use ldh_ir::ast::Program;
use ldh_ir::sav::{self, Image, Layout};

use crate::support::{check, parse_clean};

const GAME: &str = "game G { target: dmg, edition: 1, sram: 8192 }\n";

fn typed<'c>(c: &'c ldh_check::Checked<'_>) -> &'c Program {
    c.runnable().expect("a typed AST")
}

fn tag_of(p: &Program, name: &str) -> u16 {
    let g = p.globals.iter().find(|g| g.name == name).unwrap();
    sav::tag(name, &sav::type_form(p, &g.ty))
}

/// The battery after `ticks` ticks from `options`.
fn battery_after(src: &str, options: &RunOptions, ticks: u32) -> Option<Vec<u8>> {
    let files = parse_clean("t.ldh", src);
    let checked = check(&files);
    let mut i = Interp::start(&checked, options).unwrap();
    for _ in 0..ticks {
        i.tick(&[]).unwrap();
    }
    i.battery().map(<[u8]>::to_vec)
}

fn vars_after(
    src: &str,
    options: &RunOptions,
    ticks: u32,
) -> std::collections::BTreeMap<String, i64> {
    let files = parse_clean("t.ldh", src);
    let checked = check(&files);
    let mut i = Interp::start(&checked, options).unwrap();
    for _ in 0..ticks {
        i.tick(&[]).unwrap();
    }
    i.record().vars
}

const SAVER: &str = "var a: u8 = 7 saved\nvar b: i16 = -2 saved\nvar plain: u8 = 1\n\
     record P { x: u8 = 1, y: fx = 1.5 }\nvar p: P = P() saved\nvar v: v2 = (3, 4) saved\n\
     var xs: u8[3] = [1, 2, 3] saved\n\
     scene S {\n  save(2)\n  wait 10\n}\nstart S\n";

#[test]
fn a_save_writes_each_saved_var_as_its_layout_image_in_the_format() {
    let src = format!("{GAME}{SAVER}");
    let files = parse_clean("t.ldh", &src);
    let checked = check(&files);
    let p = typed(&checked);
    let records = vec![
        (tag_of(p, "a"), vec![7]),
        (tag_of(p, "b"), vec![0xFE, 0xFF]),
        (tag_of(p, "p"), vec![1, 0x80, 0x01]),
        (tag_of(p, "v"), vec![0, 3, 0, 0, 4, 0]),
        (tag_of(p, "xs"), vec![1, 2, 3]),
    ];
    let lens: Vec<u16> = records.iter().map(|(_, b)| b.len() as u16).collect();
    let mut want = Image::blank(8192);
    assert!(want.save(Layout::new(8192, &lens).unwrap(), 2, &records));
    let got = battery_after(&src, &RunOptions::default(), 1).expect("a battery after a save");
    same_bytes(&got, want.bytes());
}

/// `got` and `want` equal, else the first byte where they part.
fn same_bytes(got: &[u8], want: &[u8]) {
    assert_eq!(got.len(), want.len());
    if let Some(i) = (0..got.len()).find(|&i| got[i] != want[i]) {
        let to = (i + 24).min(got.len());
        panic!(
            "byte {i} differs:\n got {:?}\nwant {:?}",
            &got[i..to],
            &want[i..to]
        );
    }
}

#[test]
fn no_battery_before_any_save() {
    let src = format!("{GAME}var a: u8 = 7 saved\nscene S {{\n  wait 10\n}}\nstart S\n");
    assert_eq!(battery_after(&src, &RunOptions::default(), 1), None);
}

#[test]
fn a_battery_given_at_power_on_is_what_restore_reads() {
    let saver = format!("{GAME}{SAVER}");
    let battery = battery_after(&saver, &RunOptions::default(), 1).unwrap();
    let src = format!(
        "{GAME}var a: u8 = 0 saved\nvar b: i16 = 0 saved\nrecord P {{ x: u8 = 0, y: fx = 0 }}\n\
         var p: P = P() saved\nvar v: v2 = (0, 0) saved\nvar xs: u8[3] = [0, 0, 0] saved\n\
         var ok: bool = false\nvar had: bool = false\nvar other: bool = true\n\
         scene S {{\n  had = has_save(2)\n  other = has_save(0)\n  ok = restore(2)\n  wait 10\n}}\nstart S\n"
    );
    let options = RunOptions {
        battery: Some(battery),
        ..RunOptions::default()
    };
    let v = vars_after(&src, &options, 1);
    assert_eq!(v["had"], 1);
    assert_eq!(v["other"], 0);
    assert_eq!(v["ok"], 1);
    assert_eq!(v["a"], 7);
    assert_eq!(v["b"], -2);
    assert_eq!(v["p.x"], 1);
    assert_eq!(v["p.y"], 384, "1.5 in 256ths");
    assert_eq!(v["v.x"], 3 << 8, "px in 256ths");
    assert_eq!(v["v.y"], 4 << 8);
}

/// A rebuild that adds a saved var, drops one and changes another's type
/// keeps the save of the rest: the new var keeps its initializer, the
/// retyped one is skipped.
#[test]
fn restore_copies_known_tags_and_skips_the_rest() {
    let saver = format!(
        "{GAME}var a: u8 = 7 saved\nvar gone: u8 = 5 saved\nvar t: u8 = 9 saved\n\
         scene S {{\n  save(0)\n  wait 10\n}}\nstart S\n"
    );
    let battery = battery_after(&saver, &RunOptions::default(), 1).unwrap();
    let src = format!(
        "{GAME}var new: u8 = 3 saved\nvar a: u8 = 0 saved\nvar t: u16 = 1 saved\nvar ok: bool = false\n\
         scene S {{\n  ok = restore(0)\n  wait 10\n}}\nstart S\n"
    );
    let options = RunOptions {
        battery: Some(battery),
        ..RunOptions::default()
    };
    let v = vars_after(&src, &options, 1);
    assert_eq!(v["ok"], 1);
    assert_eq!(v["a"], 7);
    assert_eq!(v["new"], 3);
    assert_eq!(v["t"], 1, "a var whose type changed is skipped");
}

/// A slot past the layout's count is never saved, as on the ROM.
#[test]
fn a_slot_past_the_count_saves_nothing() {
    let src = format!(
        "{GAME}var big: u8[4000] saved\nvar ok: bool = true\nvar has: bool = true\n\
         scene S {{\n  save(2)\n  has = has_save(2)\n  ok = restore(2)\n  wait 10\n}}\nstart S\n"
    );
    let v = vars_after(&src, &RunOptions::default(), 1);
    assert_eq!(v["has"], 0);
    assert_eq!(v["ok"], 0);
}
