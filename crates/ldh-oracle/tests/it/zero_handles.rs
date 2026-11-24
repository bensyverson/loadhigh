//! Each handle kind's zero agrees on both executors (04 Revision 1370,
//! corrected by review rv245 F4, leaf `dLvb8C`): a place no initializer
//! reaches holds what the ROM's zero byte names. An `sfx` is numbered from
//! 1 on the ROM (ldh-lower sfx_handles.rs ▸ number), so its zero names no
//! sound; a `picture` (rv243_probes.rs) and a `map` (ldh-interp
//! map_equality.rs) are numbered from 0. The other kinds cannot be held in
//! a place the ROM leaves at zero yet, which the last test pins, so their
//! zero is the interpreter's alone until the lowering holds them.

use crate::rv114_probes::{must_agree, ticks};

/// A zero `sfx` equals no sound on either executor.
#[test]
fn a_zero_sfx_equals_no_sound_on_both() {
    must_agree(
        "zero-sfx-eq",
        r#"game ZeroSfxEq { target: dmg, edition: 1 }
sfx blip: tone E6 to A6 for 4
sfx bloop: tone G5 for 3
var ss: sfx[2]
var same: u8 = 9
scene S {
  wait 1
  let s = ss[1]
  same = if s == blip { 1 } else if s == bloop { 2 } else { 0 }
  loop { yield }
}
start S
"#,
        &ticks(6),
    );
}

/// A zero `sfx` beside a set one: the set one plays alike.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_set_sfx_beside_a_zero_plays_alike() {
    must_agree(
        "zero-sfx-set",
        r#"game ZeroSfxSet { target: dmg, edition: 1 }
sfx blip: tone E6 to A6 for 4
sfx bloop: tone G5 for 3
var set: sfx[2] = [bloop, blip]
var zs: sfx[2]
scene S {
  wait 1
  let a = set[0]
  play a
  wait 6
  let b = zs[1]
  play b
  loop { yield }
}
start S
"#,
        &ticks(12),
    );
}

/// The kinds the lowering holds in no place yet: a ROM that held one at
/// zero would have to name what the interpreter's zero names, so a
/// lowering that starts holding one fails here first.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_the_other_kinds_are_held_in_no_rom_place_yet() {
    for (kind, decls) in [
        ("song", "song tune\n"),
        (
            "palette",
            "palette p1 (white, lightgray, darkgray, black)\n",
        ),
        ("font", ""),
        ("sprite", "sprite dot 8x8 (dot)\n"),
        ("tiles", "tiles t (a)\n"),
    ] {
        let src = format!(
            "game G {{ target: dmg, edition: 1 }}\n{decls}var hs: {kind}[2]\n\
             scene S {{\n  wait 1\n}}\nstart S\n"
        );
        let parses = vec![ldh_syntax::check("g.ldh", &src)];
        let checked = ldh_check::check(&parses);
        let errs: Vec<_> = checked
            .diagnostics
            .iter()
            .filter(|d| d.severity == ldh_diag::Severity::Error)
            .map(|d| d.message.clone())
            .collect();
        assert!(errs.is_empty(), "{kind}: {errs:?}");
        let e = ldh_lower::lower(&checked).expect_err(kind).to_string();
        assert!(
            e.contains(&format!("array of `{kind}` handles")),
            "{kind}: {e}"
        );
    }
}
