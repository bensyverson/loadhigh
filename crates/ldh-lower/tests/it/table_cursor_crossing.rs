//! A cursor pointed at a constant table (`TableAddr`) is a `crossing`
//! pointer (review rv188 F1): the linker does not align a table, so a
//! record of it may lie across a 256-byte page.

use ldh_ir::lir::Op;

use crate::support::lower_text;

fn cursor_words(src: &str) -> (Vec<u16>, Vec<u16>) {
    let p = lower_text("p", src).unwrap_or_else(|e| panic!("{e}"));
    let dsts = p
        .scripts
        .iter()
        .flat_map(|s| &s.blocks)
        .chain(p.routines.iter().flat_map(|r| &r.blocks))
        .flat_map(|b| &b.ops)
        .filter_map(|op| match op {
            Op::TableAddr { dst, .. } => Some(*dst),
            _ => None,
        })
        .collect();
    (dsts, p.crossing)
}

#[test]
fn a_constant_arrays_cursor_crosses() {
    let (dsts, crossing) = cursor_words(
        "game P { target: dmg, edition: 1 }\nrecord Pair { a: u8 = 0, b: u16 = 0 }\nlet T: Pair[3] = [Pair(a: 1, b: 2), Pair(a: 3, b: 4), Pair(a: 5, b: 6)]\nvar t: u8 = 0\nvar b: u16 = 0\nscene S {\n  every frame {\n    b = T[t % 3].b\n    t += 1\n  }\n  loop { yield }\n}\nstart S\n",
    );
    assert!(!dsts.is_empty(), "no cursor was read");
    for d in dsts {
        assert!(crossing.contains(&d), "cursor {d:#x} not in {crossing:?}");
    }
}

#[test]
fn a_table_rows_cursor_crosses() {
    let (dsts, crossing) = cursor_words(
        "game P { target: dmg, edition: 1 }\nrecord Pair { a: u8 = 0, b: u16 = 0 }\ntable tb: Pair (a, b) {\n  R0: 1 2\n  R1: 3 4\n}\nvar t: u8 = 0\nvar r: tb.Row = tb.R0\nvar b: u16 = 0\nscene S {\n  every frame {\n    r = (t % 2) as tb.Row\n    b = tb[r].b\n    t += 1\n  }\n  loop { yield }\n}\nstart S\n",
    );
    assert!(!dsts.is_empty(), "no cursor was read");
    for d in dsts {
        assert!(crossing.contains(&d), "cursor {d:#x} not in {crossing:?}");
    }
}

#[test]
fn a_program_without_tables_has_no_crossing() {
    let (dsts, crossing) = cursor_words(
        "game P { target: dmg, edition: 1 }\nvar n: u8 = 0\nscene S {\n  every frame { n += 1 }\n  loop { yield }\n}\nstart S\n",
    );
    assert!(dsts.is_empty() && crossing.is_empty());
}
