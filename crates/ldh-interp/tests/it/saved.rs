//! `saved` variables and the save record (03 ▸ scene fields and `var`s;
//! 04 ▸ Power-on; 05 ▸ Save/SRAM; leaf 5ZlUlV): `save(slot)` copies the
//! `saved` vars into the slot, `restore(slot)` copies them back and says
//! whether the slot held a save, and `has_save(slot)` reads that. At
//! power-on a `saved` var takes its initializer, not the save.

use crate::support::{input, parse_clean, run};

const GAME: &str = "game G { target: dmg, edition: 1, sram: 8192 }\n";

fn last(src: &str, ticks: u32) -> std::collections::BTreeMap<String, i64> {
    let files = parse_clean("t.ldh", src);
    let rs = run(&files, &input(ticks, &[])).unwrap();
    rs.last().unwrap().vars.clone()
}

/// A save made in one scene is restored in the next: the `saved` var
/// comes back, the plain one keeps its later value.
#[test]
fn a_saved_variable_survives_a_scene_change_through_its_slot() {
    let src = format!(
        "{GAME}var best: u8 = 1 saved\nvar plain: u8 = 1\n\
         var had: bool = true\nvar has: bool = false\nvar got: bool = false\nvar empty: bool = true\n\
         scene A {{\n  had = has_save(0)\n  best = 7\n  plain = 7\n  save(0)\n  has = has_save(0)\n  wait 1\n  goto B\n}}\n\
         scene B {{\n  best = 9\n  plain = 9\n  got = restore(0)\n  empty = restore(1)\n  wait 10\n}}\nstart A\n"
    );
    let v = last(&src, 4);
    assert_eq!(v["had"], 0, "no save at power-on");
    assert_eq!(v["has"], 1);
    assert_eq!(v["got"], 1, "slot 0 held a good save");
    assert_eq!(v["best"], 7, "restored");
    assert_eq!(v["plain"], 9, "not in the record");
    assert_eq!(v["empty"], 0, "slot 1 held none");
}

/// A test's `power_cycle` keeps the save memory and nothing else (`ldh
/// help tests`: "restart; only the save memory survives"), so a song saved
/// before it is restored after it; the plain var starts over. Found by
/// the music app's test M13 (leaf cCaLig): the harness started a fresh
/// interpreter with the slots empty.
#[test]
fn a_power_cycle_keeps_the_save_memory_and_nothing_else() {
    let src = format!(
        "{GAME}var best: u8 = 1 saved\nvar plain: u8 = 1\nvar got: bool = false\n\
         scene A {{\n  got = restore(0)\n  wait 100\n}}\nstart A\n\
         test T \"x\" {{\n  tick 1\n  expect !got\n  set best = 7\n  set plain = 7\n  save(0)\n  power_cycle\n  \
         expect best == 1 && plain == 1\n  tick 1\n  expect got && best == 7 && plain == 1\n}}\n"
    );
    let files = parse_clean("t.ldh", &src);
    let checked = crate::support::check(&files);
    let options = ldh_interp::TestOptions {
        only: None,
        step_budget: ldh_interp::STEPS_PER_TICK,
    };
    let r = ldh_interp::run_tests(&checked, &options, &mut || ldh_interp::Control::Go).unwrap();
    assert_eq!(r.reports[0].outcome, ldh_interp::TestOutcome::Passed);
}

/// A restore from an empty slot leaves the `saved` vars as they are, and
/// each slot keeps its own save.
#[test]
fn an_empty_slot_restores_nothing_and_slots_are_apart() {
    let src = format!(
        "{GAME}var a: u8 = 1 saved\nvar b: u8 = 1 saved\nvar ok: bool = false\n\
         scene A {{\n  a = 2\n  save(3)\n  a = 4\n  b = 5\n  save(0)\n  a = 6\n  b = 6\n  if !restore(9) {{ b = 8 }}\n  ok = restore(3)\n  wait 10\n}}\nstart A\n"
    );
    let v = last(&src, 1);
    assert_eq!(v["a"], 2, "slot 3's save");
    assert_eq!(v["b"], 1, "slot 3 was made before b changed");
}
