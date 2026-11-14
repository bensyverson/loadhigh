//! `core_lang::debug::literal_locals`, the read-only hook
//! scripts/strict_types_survey.py reads (rulings ▸ Eighty-first round 2):
//! each literal-only local once, with its initializer's own type, the type
//! the elaborator gave it, and what moved it.

use ldh_check::core_lang::debug::{LiteralLocal, literal_locals};
use ldh_tables::Scalar;

const SRC: &str = "game T { target: dmg, edition: 1 }
scene Main {
  on press a {
    var k = 0
    k = 300
    var j = 1
    j = j - 2
    var w: u16 = 5
    var m = 0
    m = w
    let n = 10
    var b = false
    b = true
  }
  loop { yield }
}
start Main
";

fn rows() -> Vec<LiteralLocal> {
    let parses = [ldh_syntax::check("t.ldh", SRC)];
    let (checked, rows) = literal_locals(&parses);
    assert!(checked.runnable().is_some(), "{:?}", checked.diagnostics);
    rows
}

fn row<'r>(rows: &'r [LiteralLocal], text: &str, line: &str) -> &'r LiteralLocal {
    let at = SRC.find(line).expect("the line");
    rows.iter()
        .find(|r| r.text == text && r.start as usize >= at && (r.start as usize) < at + line.len())
        .unwrap_or_else(|| panic!("no row for {line}: {rows:?}"))
}

#[test]
fn a_literal_write_widens_past_the_initializers_own_type() {
    let rows = rows();
    let k = row(&rows, "0", "var k = 0");
    assert_eq!(
        (k.init, k.own, k.ty),
        (Some(Scalar::U8), Some(Scalar::U16), Some(Scalar::U16))
    );
    assert!(k.literal_writes && !k.steps && !k.typed_writes);
}

#[test]
fn a_typed_write_widens_only_the_type() {
    let rows = rows();
    let m = row(&rows, "0", "var m = 0");
    assert_eq!(
        (m.init, m.own, m.ty),
        (Some(Scalar::U8), Some(Scalar::U8), Some(Scalar::U16))
    );
    assert!(m.typed_writes && !m.literal_writes);
}

#[test]
fn a_step_and_an_unwritten_local_are_recorded_unchanged() {
    let rows = rows();
    let j = row(&rows, "1", "var j = 1");
    assert!(j.steps);
    assert_eq!(j.ty, Some(Scalar::U8));
    let n = row(&rows, "10", "let n = 10");
    assert_eq!((n.init, n.ty), (Some(Scalar::U8), Some(Scalar::U8)));
    assert_eq!(n.file_name, "t.ldh");
}

#[test]
fn each_local_is_recorded_once_and_the_hook_is_off_after() {
    let rows = rows();
    let mut keys: Vec<_> = rows.iter().map(|r| (r.file, r.start, r.end)).collect();
    keys.dedup();
    assert_eq!(keys.len(), rows.len());
    // A bool literal's local is literal-only to the elaborator, with no scalar.
    let b = row(&rows, "false", "var b = false");
    assert_eq!(b.init, None);
    let parses = [ldh_syntax::check("t.ldh", SRC)];
    let _ = ldh_check::check(&parses);
    assert_eq!(literal_locals(&parses).1.len(), rows.len());
}
