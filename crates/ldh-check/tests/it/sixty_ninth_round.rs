//! Rulings ▸ Sixty-ninth round 1 (decision 9pENRk): std.hw.gb.reg's
//! registers take their addresses and access from ldh-std's table
//! (`ldh_std::reg`), with no new syntax. In the typed AST a register is
//! `Name::Register`, never a global in RAM; a write to a read-only one (LY)
//! is D-BUILTIN-READONLY in both checkers, whether assigned, compound
//! assigned or lent `inout`; reads stay legal, and `div`, which a write
//! clears, stays writable.

use ldh_check::core_lang::debug::{ProgramProbe, elaborated};

fn parse(src: &str) -> [ldh_syntax::Parse; 1] {
    let p = ldh_syntax::check("t.ldh", src);
    assert!(p.errors().is_empty(), "{:?}\n{src}", p.errors());
    [p]
}

fn probe(src: &str) -> ProgramProbe {
    elaborated(&parse(src))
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

const LY_WRITTEN: &str = "D-BUILTIN-READONLY reg.ly is read-only; the runtime sets it";

/// Both checkers refuse `src` with D-BUILTIN-READONLY at `reg.ly`, and
/// nothing else.
#[track_caller]
fn ly_refused(src: &str) {
    assert_eq!(diags(src), [LY_WRITTEN], "{src}");
    let p = probe(src);
    assert!(p.defects.is_empty(), "defects: {:?}\n{src}", p.defects);
    assert_eq!(p.diags.len(), 1, "{:?}\n{src}", p.diags);
    assert!(
        p.diags[0].starts_with("D-BUILTIN-READONLY [reg.ly] reg.ly is read-only"),
        "{:?}",
        p.diags
    );
}

// ---- Name::Register ----------------------------------------------------------

#[test]
fn a_register_is_no_global_of_the_program() {
    let t = typed("use std.hw.gb.reg\nproc p() {\n  reg.scx = reg.ly +% 1\n}\n");
    assert!(t.contains("reg.scx = (reg.ly +% 1u8 : u8)"), "{t}");
    assert!(
        !t.contains("var reg."),
        "a register declared as a global:\n{t}"
    );
}

#[test]
fn a_register_brought_by_name_reads_as_the_register() {
    let t = typed("use std.hw.gb.reg { ly }\nvar n: u8 = 0\nproc p() {\n  n = ly\n}\n");
    assert!(t.contains("n = reg.ly"), "{t}");
    assert!(!t.contains("var reg."), "{t}");
}

// ---- D-BUILTIN-READONLY ------------------------------------------------------

#[test]
fn assigning_ly_is_refused() {
    ly_refused("use std.hw.gb.reg\nproc p() {\n  reg.ly = 0\n}\n");
}

#[test]
fn compound_assigning_ly_is_refused() {
    ly_refused("use std.hw.gb.reg\nproc p() {\n  reg.ly += 1\n}\n");
}

#[test]
fn lending_ly_inout_is_refused() {
    ly_refused(
        "use std.hw.gb.reg\nproc bump(inout x: u8) {\n  x += 1\n}\nproc p() {\n  bump(&reg.ly)\n}\n",
    );
}

#[test]
fn writing_ly_brought_by_name_is_refused() {
    let src = "use std.hw.gb.reg { ly }\nproc p() {\n  ly = 0\n}\n";
    assert_eq!(diags(src), [LY_WRITTEN], "{src}");
    let p = probe(src);
    assert!(p.defects.is_empty(), "defects: {:?}", p.defects);
    assert_eq!(p.diags.len(), 1, "{:?}", p.diags);
    assert!(
        p.diags[0].starts_with("D-BUILTIN-READONLY [ly] reg.ly is read-only"),
        "{:?}",
        p.diags
    );
}

#[test]
fn a_register_brought_by_name_is_a_place() {
    let t = typed("use std.hw.gb.reg { scx }\nproc p() {\n  scx = 4\n}\n");
    assert!(t.contains("reg.scx = 4u8"), "{t}");
}

#[test]
fn reading_ly_is_legal() {
    typed(
        "use std.hw.gb.reg\nvar seen: u8 = 0\nproc p() {\n  seen = reg.ly\n  if reg.ly == 144 {\n    reg.lyc = reg.ly\n  }\n}\n",
    );
}

#[test]
fn writing_div_clears_it_and_is_legal() {
    typed("use std.hw.gb.reg\nproc p() {\n  reg.div = 0\n  reg.tima = reg.div\n}\n");
}

#[test]
fn a_register_with_only_some_read_only_bits_is_writable() {
    // STAT's low three bits and NR52's low four are read-only (Pan Docs);
    // the rest are written, so each stays read-write.
    typed("use std.hw.gb.reg\nproc p() {\n  reg.stat = 0x40\n  reg.nr52 = 0x80\n}\n");
}
