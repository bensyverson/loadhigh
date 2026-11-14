//! Codes the elaborator already gave in part, moved out of the walk once
//! the differential instrument (scripts/patches/walk_diff_instrument.patch)
//! showed it gave every one of the walk's word for word, span for span
//! (question 428 (c), leaf `n3OK3g`; owners.rs ▸ elaborator_only):
//! D-REGISTER-WRITE-ONLY. What the move newly reaches: a report beside
//! another error, which the elaborator's own were not before, and a
//! report the walk and the elaborator both gave, which must stay one.

use ldh_diag::Diagnostic;

/// A refused statement put beside each case, an error the walk still
/// gives.
const OTHER: &str = "proc other() {\n  let x: u8 = true\n}\n";

fn parses(src: &str) -> [ldh_syntax::Parse; 1] {
    let parse = ldh_syntax::check("t.ldh", src);
    assert!(parse.errors().is_empty(), "{:?}", parse.errors());
    [parse]
}

/// Each diagnostic of `code` in `src`, as the source text it spans.
fn spans(src: &str, code: &str) -> Vec<String> {
    let ps = parses(src);
    let ds: Vec<Diagnostic> = ldh_check::check(&ps).diagnostics;
    ds.iter()
        .filter(|d| d.code.name() == code)
        .map(|d| src[d.primary.start..d.primary.end].to_owned())
        .collect()
}

/// The walk alone gives no diagnostic of `code` for `src`.
fn not_the_walks(src: &str, code: &str) {
    let walk = ldh_check::core_lang::debug::walk_diagnostics(&parses(src));
    let codes: Vec<&str> = walk.iter().map(|d| d.code.name()).collect();
    assert!(!codes.contains(&code), "{src}{codes:?}");
}

#[test]
fn a_write_only_registers_read_is_not_the_walks() {
    let src = "use std.hw.gb.reg\nvar k: u8 = 0\nproc p() {\n  k = reg.nr13\n}\n";
    not_the_walks(src, "D-REGISTER-WRITE-ONLY");
    assert_eq!(spans(src, "D-REGISTER-WRITE-ONLY"), ["reg"]);
}

#[test]
fn a_write_only_registers_read_is_reported_once_beside_another_error() {
    let src = format!("use std.hw.gb.reg\nvar k: u8 = 0\n{OTHER}proc p() {{\n  k = reg.nr13\n}}\n");
    assert_eq!(spans(&src, "D-REGISTER-WRITE-ONLY"), ["reg"]);
    assert_eq!(spans(&src, "D-TYPE-MISMATCH"), ["true"]);
}

#[test]
fn a_write_only_register_compounded_is_reported_once_over_the_place() {
    let src = format!("use std.hw.gb.reg\n{OTHER}proc p() {{\n  reg.nr13 += 1\n}}\n");
    not_the_walks(&src, "D-REGISTER-WRITE-ONLY");
    assert_eq!(spans(&src, "D-REGISTER-WRITE-ONLY"), ["reg.nr13"]);
}

/// An `emit` of another count than its event's declaration is refused
/// once, by the elaborator (rulings ▸ Eighty-first round 4); before the
/// declaration, the walk, which visits an owner's handlers first, also
/// refused the script's `emit` (part 12 Revision 14), two reports of one
/// fault (review rv48's suspected item).
#[test]
fn an_emits_count_is_refused_once_at_the_later_emit() {
    let src = "var w: u8 = 0\nevent Ev(v: u8)\nactor H 8x8 {\n  on Ev(v) { w = v }\n  loop { yield }\n}\n\
actor A 8x8 {\n  emit Ev(w, w)\n  on press a { emit Ev(w) }\n  loop { yield }\n}\n";
    let ps = parses(src);
    let ds = ldh_check::check(&ps).diagnostics;
    let got: Vec<&str> = ds
        .iter()
        .filter(|d| d.code.name() == "D-EMIT-MISMATCH")
        .map(|d| d.message.as_str())
        .collect();
    assert_eq!(
        got,
        ["emit Ev passes 2 values; event Ev declares 1 value at :2"]
    );
    not_the_walks(src, "D-EMIT-MISMATCH");
}
