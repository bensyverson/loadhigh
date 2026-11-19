//! Rulings ▸ Sixty-seventh round 4 (decision sh8Cjg) and 6: `std.hw.gb.reg`'s
//! registers, `sin`'s one signature, the save slot, the root `pal`, no
//! protocol-to-protocol conversion, `any`/`all` over an array, and the
//! dialog choice's `Choice`, in today's checker and the elaborator.

use ldh_check::core_lang::debug::{ProgramProbe, elaborated};

fn parse(src: &str) -> [ldh_syntax::Parse; 1] {
    let p = ldh_syntax::check("t.ldh", src);
    assert!(p.errors().is_empty(), "{:?}\n{src}", p.errors());
    [p]
}

fn probe(src: &str) -> ProgramProbe {
    elaborated(&parse(src))
}

/// The typed AST, printed, of a program both checkers accept.
#[track_caller]
fn typed(src: &str) -> String {
    let p = probe(src);
    assert!(
        p.old_clean,
        "today's checker refused:\n{src}\n{:?}",
        diags(src)
    );
    assert!(p.defects.is_empty(), "defects: {:?}\n{src}", p.defects);
    assert!(p.diags.is_empty(), "diags: {:?}\n{src}", p.diags);
    p.program
        .unwrap_or_else(|| panic!("no typed AST: {:?}\n{src}", p.earlier))
}

/// Today's checker's errors (with the elaborator's judges under shadow
/// mode), as `CODE message`.
fn diags(src: &str) -> Vec<String> {
    let parses = parse(src);
    ldh_check::check(&parses)
        .diagnostics
        .iter()
        .filter(|d| d.code.name().starts_with("D-"))
        .map(|d| format!("{} {}", d.code.name(), d.message))
        .collect()
}

/// The core pipeline's errors: the elaborator's, as `CODE [text] message |
/// remedy`, then the desugarer's and resolver's (an argument count is the
/// desugarer's), as `CODE message`.
fn elab_diags(src: &str) -> Vec<String> {
    let p = probe(src);
    p.diags.into_iter().chain(p.earlier).collect()
}

#[track_caller]
fn has(t: &str, want: &str) {
    assert!(t.contains(want), "wanted {want} in:\n{t}");
}

#[track_caller]
fn one_code(d: &[String], code: &str) {
    assert!(
        !d.is_empty() && d.iter().all(|x| x.starts_with(code)),
        "wanted {code}: {d:?}"
    );
}

// ---- (1) std.hw.gb.reg -------------------------------------------------------

#[test]
fn a_register_is_a_u8_place_after_the_use() {
    let t = typed("use std.hw.gb.reg\nproc p() {\n  reg.scx = reg.ly +% 1\n}\n");
    has(&t, "reg.scx = (reg.ly +% 1u8 : u8)");
}

#[test]
fn a_register_the_module_lacks_is_unknown() {
    // D-UNKNOWN-NAME is today's checker's, as for any std member the
    // module lacks; the elaborator gives no typed AST.
    let src = "use std.hw.gb.reg\nproc p() {\n  reg.nosuch = 1\n}\n";
    one_code(&diags(src), "D-UNKNOWN-NAME");
    assert!(probe(src).program.is_none());
}

#[test]
fn a_register_holds_a_u8() {
    let src = "use std.hw.gb.reg\nproc p() {\n  reg.lcdc = true\n}\n";
    one_code(&diags(src), "D-TYPE-MISMATCH");
    one_code(&elab_diags(src), "D-TYPE-MISMATCH");
}

#[test]
fn a_std_modules_let_is_no_place() {
    let src = "use std.sound\nproc p() {\n  sound.P1 = 1\n}\n";
    one_code(&diags(src), "D-LET-REASSIGNED");
}

#[test]
fn the_sound_and_window_registers_are_declared() {
    let src = "use std.hw.gb.reg\nproc p() {\n  reg.nr52 = 0x80\n  reg.wx = 7\n  reg.wy = reg.lyc\n  reg.ie = reg.iflag\n  reg.bgp = 0xE4\n}\n";
    typed(src);
}

// ---- (2) sin and cos ------------------------------------------------------------

#[test]
fn sin_takes_one_byte_angle() {
    // Green before the build: the one-argument form was typed already.
    let t = typed("fn f(a: u8) -> fx {\n  return sin(a) + cos(a)\n}\n");
    has(&t, "sin(a)");
}

#[test]
fn sin_with_a_period_is_an_argument_count_error() {
    let src = "fn f(i: u16) -> fx {\n  return sin(i as u8, 32)\n}\n";
    one_code(&diags(src), "D-ARG-COUNT");
    one_code(&elab_diags(src), "D-ARG-COUNT");
}

#[test]
fn sins_angle_is_a_u8() {
    let src = "fn f() -> fx {\n  return sin(true)\n}\n";
    one_code(&diags(src), "D-TYPE-MISMATCH");
}

#[test]
fn a_period_of_32_is_written_as_a_shift() {
    // 05-kernel-racer ▸ wave_at, rewritten.
    let t = typed(
        "fn wave_at(i: u16, amp: i8) -> i8 {\n  return floor((amp as fx) * sin((i << 3) as! u8)) as i8\n}\n",
    );
    has(&t, "sin(");
}

// ---- (3) the save slot ----------------------------------------------------------

#[test]
fn save_restore_and_has_save_take_a_u8_slot() {
    let t = typed(
        "var hp: u8 = 0 saved\nproc p() {\n  save(0)\n  if has_save(1) {\n    let ok = restore(1)\n    if ok { hp = 1 }\n  }\n}\ngame G { target: dmg, edition: 1, sram: 8192 }\n",
    );
    has(&t, "save(0u8)");
    has(&t, "has_save(1u8)");
    has(&t, "restore(1u8)");
}

#[test]
fn a_save_slot_is_no_bool() {
    let src = "var hp: u8 = 0 saved\nproc p() {\n  save(true)\n}\ngame G { target: dmg, edition: 1, sram: 8192 }\n";
    one_code(&diags(src), "D-TYPE-MISMATCH");
    one_code(&elab_diags(src), "D-TYPE-MISMATCH");
}

#[test]
fn save_takes_one_slot() {
    let src = "var hp: u8 = 0 saved\nproc p() {\n  save(0, 1)\n}\ngame G { target: dmg, edition: 1, sram: 8192 }\n";
    one_code(&diags(src), "D-ARG-COUNT");
    one_code(&elab_diags(src), "D-ARG-COUNT");
}

// ---- (4) the root pal -------------------------------------------------------------

const SPRITED: &str = "sprite s 8x8 (a)\npalette fp (black, darkgray, lightgray, white)\n";

#[test]
fn pal_none_is_the_sprites_own_palette() {
    let t = typed(&format!(
        "{SPRITED}actor A 8x8 sprite s {{\n  f: u8 = 0\n  every frame {{\n    pal = if f > 0 {{ fp }} else {{ none }}\n    pal = none\n  }}\n}}\n"
    ));
    has(&t, "pal = none");
}

#[test]
fn pal_takes_a_palette() {
    let t = typed(&format!(
        "{SPRITED}actor A 8x8 sprite s {{\n  every frame {{\n    pal = fp\n  }}\n}}\n"
    ));
    has(&t, "@pal = some<palette?>(fp)");
}

#[test]
fn pal_read_is_an_optional() {
    let src = format!(
        "{SPRITED}actor A 8x8 sprite s {{\n  every frame {{\n    let p: palette = pal\n  }}\n}}\n"
    );
    assert!(!elab_diags(&src).is_empty());
}

// ---- (5) no protocol-to-protocol conversion ------------------------------------

#[test]
fn a_protocol_does_not_convert_to_another() {
    // Green before the build: both checkers refused it already.
    let src = "protocol P { a: u8 }\nprotocol Q { a: u8 }\nactor K: P, Q 8x8 {\n  a: u8 = 0\n}\nproc takes(q: Q) {}\nproc gives(p: P) {\n  takes(p)\n}\n";
    one_code(&diags(src), "D-TYPE-MISMATCH");
    one_code(&elab_diags(src), "D-TYPE-MISMATCH");
}

// ---- (6) any and all over an array ---------------------------------------------

#[test]
fn any_and_all_walk_an_array_of_records() {
    let t = typed(
        "record F { hp: u8 }\nvar foes: F[3]\nfn won() -> bool {\n  return !any(foes, it.hp > 0) && all(foes, it.hp == 0)\n}\n",
    );
    has(&t, "any(foes, (it.hp > 0u8 : u8))");
}

#[test]
fn any_over_an_array_of_integers() {
    let t = typed("var xs: u8[4]\nfn f() -> bool {\n  return any(xs, it > 3)\n}\n");
    has(&t, "any(xs, (it > 3u8 : u8))");
}

#[test]
fn it_is_the_arrays_element() {
    let src = "var xs: u8[4]\nfn f() -> bool {\n  return any(xs, it == true)\n}\n";
    assert!(!diags(src).is_empty(), "{src}");
    assert!(!elab_diags(src).is_empty(), "{src}");
}
