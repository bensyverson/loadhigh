//! The suggestions of the diagnostics audit ▸ Part 1 §6, Names and
//! declarations, and ruling 1's nearest name for D-UNKNOWN-NAME (rulings
//! ▸ Hundred-twenty-first round 1 and 3: a nearest name and a rename that
//! invents a name are suggestions): each is left by plain `ldh fix`,
//! applied by `--all`, and the game then checks without its code.

use ldh_diag::Code;

use crate::support::{fixed_clean, suggested, suggestions_of};

#[test]
fn an_unknown_name_takes_its_one_nearest() {
    let src = "var score: u8 = 0\nscene Main {\n  scroe = 1\n  wait 1\n}\n";
    assert_eq!(
        suggested(Code::UnknownName, src),
        "var score: u8 = 0\nscene Main {\n  score = 1\n  wait 1\n}\n"
    );
}

#[test]
fn an_unknown_member_takes_its_one_nearest() {
    let src = "record Stats { hp: u8 }\nvar s: Stats = Stats(hp: 1)\nvar n: u8 = 0\nscene Main {\n  n = s.hpp\n  wait 1\n}\n";
    assert_eq!(
        suggested(Code::UnknownName, src),
        "record Stats { hp: u8 }\nvar s: Stats = Stats(hp: 1)\nvar n: u8 = 0\nscene Main {\n  n = s.hp\n  wait 1\n}\n"
    );
}

#[test]
fn an_unknown_name_with_two_nearest_takes_no_edit() {
    let src = "var hurt_a: u8 = 0\nvar hurt_b: u8 = 0\nscene Main {\n  hurt = 1\n  wait 1\n}\n";
    assert_eq!(suggestions_of(Code::UnknownName, src), 0);
}

#[test]
fn a_slip_keeps_its_default_fix() {
    let src = "actor Ball 8x8 { wait 1 }\nvar b: Ball? = null\nscene Main { wait 1 }\n";
    assert_eq!(
        fixed_clean(Code::UnknownName, src),
        "actor Ball 8x8 { wait 1 }\nvar b: Ball? = none\nscene Main { wait 1 }\n"
    );
}

fn hero(body: &str) -> String {
    format!(
        "actor Hero 8x8 {{\n  cpu: u8 = 0\n  n: u8 = 0\n  loop {{\n{body}    wait 1\n  }}\n}}\nscene Main {{\n  spawn Hero()\n  loop {{ wait 1 }}\n}}\n"
    )
}

#[test]
fn a_local_shadowing_a_field_is_renamed_with_its_uses() {
    let src = hero("    let cpu = 3\n    n = cpu + cpu\n");
    assert_eq!(
        suggested(Code::ShadowsField, &src),
        hero("    let cpu2 = 3\n    n = cpu2 + cpu2\n")
    );
}

#[test]
fn a_local_shadowing_a_field_leaves_the_fields_own_reads() {
    let src = hero("    let cpu = 3\n    n = cpu + self.cpu\n");
    assert_eq!(
        suggested(Code::ShadowsField, &src),
        hero("    let cpu2 = 3\n    n = cpu2 + self.cpu\n")
    );
}

#[test]
fn a_local_written_through_its_fields_is_renamed_at_the_writes_too() {
    let head = "record P { x: u8 }\n";
    let src = format!(
        "{head}{}",
        hero("    var cpu = P(x: 1)\n    cpu.x = 2\n    n = cpu.x\n")
    );
    assert_eq!(
        suggested(Code::ShadowsField, &src),
        format!(
            "{head}{}",
            hero("    var cpu2 = P(x: 1)\n    cpu2.x = 2\n    n = cpu2.x\n")
        )
    );
}

#[test]
fn a_rename_skips_a_name_already_taken() {
    let src = hero("    let cpu2 = 1\n    let cpu = cpu2\n    n = cpu\n");
    assert_eq!(
        suggested(Code::ShadowsField, &src),
        hero("    let cpu2 = 1\n    let cpu3 = cpu2\n    n = cpu3\n")
    );
}

#[test]
fn a_loop_binder_hiding_a_local_is_renamed_in_its_loop_alone() {
    let src = "var t: u8 = 0\nscene Main {\n  let n: u8 = 1\n  for n in 0..3 {\n    t = t + n\n  }\n  t = t + n\n  wait 1\n}\n";
    assert_eq!(
        suggested(Code::ShadowsLocal, src),
        "var t: u8 = 0\nscene Main {\n  let n: u8 = 1\n  for n2 in 0..3 {\n    t = t + n2\n  }\n  t = t + n\n  wait 1\n}\n"
    );
}

#[test]
fn a_local_hiding_a_parameter_is_renamed() {
    let src = "var t: u8 = 0\nproc p(n: u8) {\n  let n = 2\n  t = n\n}\nscene Main {\n  p(1)\n  wait 1\n}\n";
    assert_eq!(
        suggested(Code::ShadowsLocal, src),
        "var t: u8 = 0\nproc p(n: u8) {\n  let n2 = 2\n  t = n2\n}\nscene Main {\n  p(1)\n  wait 1\n}\n"
    );
}

#[test]
fn a_local_shadowing_a_built_in_is_renamed() {
    let src = "scene Main {\n  let ticks: u8 = 2\n  wait ticks\n}\n";
    assert_eq!(
        suggested(Code::ShadowsBuiltin, src),
        "scene Main {\n  let ticks2: u8 = 2\n  wait ticks2\n}\n"
    );
}

#[test]
fn a_top_level_var_shadowing_a_built_in_takes_no_rename() {
    // Every file may name it, and a saved var's name is its save slot's.
    let src = "var ticks: u8 = 0\nscene Main { wait 1 }\n";
    assert_eq!(suggestions_of(Code::ShadowsBuiltin, src), 0);
}

#[test]
fn a_reserved_word_as_a_name_is_renamed_everywhere() {
    let src = "var song: u8 = 0\nproc p() {\n  song = 1\n}\nscene Main {\n  p()\n  wait 1\n}\n";
    assert_eq!(
        suggested(Code::ReservedName, src),
        "var song2: u8 = 0\nproc p() {\n  song2 = 1\n}\nscene Main {\n  p()\n  wait 1\n}\n"
    );
}

fn stage(lines: &str) -> String {
    format!("scene Stage {{\n{lines}  wait 1\n}}\nstart Stage\n")
}

#[test]
fn a_second_voices_line_is_merged_into_the_first() {
    let src = stage("  voices pulse1\n  voices wave, pulse1\n");
    assert_eq!(
        suggested(Code::SettingTwice, &src),
        stage("  voices pulse1, wave\n")
    );
}

#[test]
fn a_second_voices_line_beside_voices_all_takes_no_merge() {
    let src = stage("  voices all\n  voices wave\n");
    assert_eq!(suggestions_of(Code::SettingTwice, &src), 0);
}

#[test]
fn bare_map_in_the_one_scenes_actor_names_that_scene() {
    let src = "tiles cells (wall, floor)\nmap level1 cell 16 legend {\n  '#': wall, ' ': floor, '@': floor spawn Crate,\n} \"\"\"\n###\n#@#\n###\n\"\"\"\nactor Crate 16x16 {\n  n: u8 = 0\n  if tile_at(map, 0, 0) == cells.wall { n = 1 }\n  wait 1\n}\nscene Level {\n  map level1\n  loop { wait 1 }\n}\n";
    assert_eq!(
        suggested(Code::MapOutsideScene, src),
        src.replace("tile_at(map,", "tile_at(Level.map,")
    );
}

#[test]
fn bare_map_with_two_scenes_takes_no_edit() {
    let src = "actor Crate 16x16 {\n  let m = map\n  wait 1\n}\nscene Level {\n  loop { wait 1 }\n}\nscene Other {\n  loop { wait 1 }\n}\n";
    assert_eq!(suggestions_of(Code::MapOutsideScene, src), 0);
}
