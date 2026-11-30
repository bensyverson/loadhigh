//! Leaf eG1xAn (patterns.md Errata 465): a record, vector or array read
//! below a computed index into a place of its own (a `let`, a `return`, a
//! payload, a ring's item, a local kept across a wait) is copied where it
//! lies, as the assignment after a declaration is, not staged through
//! temporaries first, which spill into WRAM past the eight in HRAM.

use ldh_ir::lir;

use crate::support::lower_text;

/// The bytes of every spill area, which a program's temporaries past eight
/// take (spills.rs).
fn spill(p: &lir::Program) -> u16 {
    p.memory
        .symbols
        .iter()
        .filter(|s| s.name.starts_with("wSpill"))
        .map(|s| s.bytes)
        .sum()
}

const HEAD: &str = r"game ComputedDecl { target: dmg, edition: 1 }
record Step { note: u8 = 0, len: u8 = 1 }
record Part { resting: bool = false, trick: u8 = 0, steps: Step[8] }
record Pattern { parts: Part[2] }
var patterns: Pattern[2]
var grid: u8[3][16]
var seen: u16 = 0
var s: u8 = 1
var i: u8 = 1
";

/// `HEAD` and `body`, lowered.
fn lowered(body: &str) -> lir::Program {
    let text = format!("{HEAD}{body}");
    lower_text("computed", &text).unwrap_or_else(|e| panic!("{e}\n{text}"))
}

/// A proc declaring from a computed index, called from the scene.
fn in_a_proc(decl: &str) -> lir::Program {
    lowered(&format!(
        "proc f(k: u8) {{\n  {decl}\n}}\nscene S {{\n  loop {{\n    f(i)\n    yield\n  }}\n}}\nstart S\n"
    ))
}

#[test]
fn declaring_a_record_from_a_computed_index_spills_nothing() {
    let one = in_a_proc(
        "var pt = patterns[s].parts[k]\n  seen = pt.trick as u16 + pt.steps[7].len as u16",
    );
    let two = in_a_proc(
        "var pt = patterns[0].parts[0]\n  pt = patterns[s].parts[k]\n  seen = pt.trick as u16 + pt.steps[7].len as u16",
    );
    assert_eq!(spill(&two), 0, "the two-step form spills nothing");
    assert_eq!(spill(&one), 0);
}

#[test]
fn declaring_a_field_or_a_row_of_a_computed_element_spills_nothing() {
    // A composite field of a computed element, and a row of a 2D array.
    let field = in_a_proc("let steps = patterns[s].parts[k].steps\n  seen = steps[k].note as u16");
    assert_eq!(spill(&field), 0, "a field");
    let row = in_a_proc("let row = grid[k]\n  seen = row[k] as u16");
    assert_eq!(spill(&row), 0, "a row");
}

#[test]
fn returning_a_computed_element_spills_nothing() {
    // The call's value is read field by field, so the scene spills nothing
    // either.
    let returned = lowered(
        "fn pick(k: u8) -> Part {\n  return patterns[s].parts[k]\n}\nscene S {\n  loop {\n    seen = pick(i).trick as u16\n    yield\n  }\n}\nstart S\n",
    );
    assert_eq!(spill(&returned), 0);
}

#[test]
fn pushing_a_computed_element_onto_a_ring_spills_nothing() {
    let pushed = lowered(
        "var q: ring<Part, 3>\nproc f(k: u8) {\n  q.push(patterns[s].parts[k])\n}\nscene S {\n  loop {\n    f(i)\n    yield\n  }\n}\nstart S\n",
    );
    assert_eq!(spill(&pushed), 0);
}

#[test]
fn emitting_a_computed_element_spills_no_more_than_a_constant_one() {
    // The handler's binder is temporaries of its own, which spill in both.
    let emitting = |element: &str| {
        spill(&lowered(&format!(
            "event told(what: Part)\nproc f(k: u8) {{\n  emit told({element})\n}}\nscene S {{\n  loop {{\n    f(i)\n    yield\n  }}\n  on told(p) {{ seen = p.trick as u16 }}\n}}\nstart S\n"
        )))
    };
    assert_eq!(
        emitting("patterns[s].parts[k]"),
        emitting("patterns[0].parts[0]")
    );
}

#[test]
fn a_local_kept_across_a_wait_takes_a_computed_element_with_no_spill() {
    let p = lowered(
        "scene S {\n  loop {\n    let pt = patterns[s].parts[i]\n    wait 1\n    seen = pt.trick as u16 + pt.steps[3].note as u16\n  }\n}\nstart S\n",
    );
    assert_eq!(spill(&p), 0);
}
