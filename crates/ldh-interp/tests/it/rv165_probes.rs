//! Review rv165's probes of the interpreter's save memory (save.rs).

use ldh_interp::{Interp, RunOptions};

use crate::support::{check, parse_clean};

/// `v328: u8` and `v401: u8` fold to the same 16-bit tag (FNV-1a of
/// "v328:u8" and "v401:u8", both 0xEA70). The ROM refuses the build by
/// name (ldh-lower saves.rs); the interpreter neither refuses it nor
/// keeps them apart: its restore takes, for each var, the last record of
/// its tag and length (save.rs ▸ restore_slot's `rfind`), so `v328`
/// silently takes `v401`'s value.
#[test]
#[ignore = "rv165 red probe: colliding saved-var tags restore the wrong value on the interpreter, unrefused"]
fn rv165_colliding_tags_restore_each_var_its_own_value() {
    let src = "game G { target: dmg, edition: 1, sram: 8192 }\n\
               var v328: u8 = 1 saved\nvar v401: u8 = 2 saved\n\
               scene S {\n  save(0)\n  v328 = 0\n  v401 = 0\n  restore(0)\n  wait 10\n}\nstart S\n";
    let files = parse_clean("t.ldh", src);
    let checked = check(&files);
    let Ok(mut i) = Interp::start(&checked, &RunOptions::default()) else {
        return; // refused at power-on: acceptable
    };
    let ran = i.tick(&[]);
    if ran.is_err() {
        return; // refused at the save: acceptable
    }
    let v = i.record().vars;
    assert_eq!((v["v328"], v["v401"]), (1, 2), "each var its own saved value");
}
