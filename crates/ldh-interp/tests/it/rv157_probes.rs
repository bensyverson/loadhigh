//! Review rv157's probes of commit 090f75a8's power-on order: each used
//! std module's `var`s start before the program's, a module after the
//! modules it uses.

use crate::support::{input, run};

const TAIL: &str = "scene Room {\n  loop { yield }\n}\nstart Room\n";

fn after_one_tick(files: &[(&str, &str)], name: &str) -> i64 {
    let parses: Vec<_> = files
        .iter()
        .map(|(n, s)| {
            let p = ldh_syntax::check(n, s);
            assert!(p.errors().is_empty(), "{n}: {:?}", p.errors());
            p
        })
        .collect();
    let records = run(&parses, &input(1, &[])).unwrap_or_else(|e| panic!("{e:?}"));
    records.last().expect("a record").vars[name]
}

/// std.sequencer uses std.sound; with both used, a program `var` reading
/// a std.sound `var` reads its start.
#[test]
fn a_program_var_reads_sound_beside_the_sequencer() {
    let src = format!(
        "game G {{ target: dmg, edition: 1 }}\nuse std.sequencer\nuse std.sound\nvar m: u8 = sound.mix_master\n{TAIL}"
    );
    assert_eq!(after_one_tick(&[("t.ldh", &src)], "m"), 0x77);
}

/// The `use` in a second file, a program `var` there reading the std
/// `var`, and a first file's `var` reading that one (files start in the
/// program's order).
#[test]
fn a_second_files_var_reads_a_std_var() {
    let a = format!("game G {{ target: dmg, edition: 1 }}\n{TAIL}");
    let b = "use std.sound\nvar m: u8 = sound.mix_master\nvar n: u8 = m + 1\n";
    assert_eq!(after_one_tick(&[("a.ldh", &a), ("b.ldh", b)], "n"), 0x78);
}

/// A program `var` declared before a `saved` one, both with std.sound:
/// the `saved` var keeps its start, and a save then restore round-trips.
#[test]
fn saved_vars_keep_their_values_with_std_vars_first() {
    let src = "game G { target: dmg, edition: 1, sram: 8192 }\nuse std.sound\n\
         var m: u8 = sound.mix_pan\nvar a: u8[3] = [1, 2, 3] saved\nvar b: u8 = 4 saved\nvar s: u16 = 0\n\
         scene A {\n  a[1] = 9\n  b = 6\n  save(0)\n  a[0] = 7\n  b = 7\n  if restore(0) { s = (a[0] + a[1] + a[2] + b) as u16 + (m as u16) }\n  wait 10\n}\nstart A\n";
    assert_eq!(after_one_tick(&[("t.ldh", src)], "s"), 1 + 9 + 3 + 6 + 0xFF);
}
