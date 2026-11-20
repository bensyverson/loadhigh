//! At power-on each used std module's `var`s start before the program's
//! (rulings ▸ Hundred-fifth round 1; 04 ▸ Power-on), so a program `var`'s
//! start may read a std `var`, directly or through a `fn` it calls.

use crate::support::{input, parse_clean, run};

const HEAD: &str = "game G { target: dmg, edition: 1 }\nuse std.sound\n";
const TAIL: &str = "scene Room {\n  loop { yield }\n}\nstart Room\n";

fn var_after_one_tick(decls: &str, name: &str) -> i64 {
    let files = parse_clean("t.ldh", &format!("{HEAD}{decls}{TAIL}"));
    let records = run(&files, &input(1, &[])).unwrap_or_else(|e| panic!("{e:?}"));
    records.last().expect("a record").vars[name]
}

#[test]
fn a_program_var_starts_at_a_std_vars_start() {
    assert_eq!(
        var_after_one_tick("var m: u8 = sound.mix_master\n", "m"),
        0x77
    );
}

#[test]
fn a_program_var_starts_through_a_fn_reading_a_std_var() {
    let decls = "fn mm() -> u8 {\n  return sound.mix_master\n}\nvar m: u8 = mm()\n";
    assert_eq!(var_after_one_tick(decls, "m"), 0x77);
}
