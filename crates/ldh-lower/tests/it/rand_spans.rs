//! Leaf WDy6qg: `rand(lo, hi)` lowers to `Op::Rand` when both bounds are
//! constants one byte's count takes (`0 <= lo <= hi <= 255`), as before,
//! and to `Op::RandSpan` with its bounds as operands otherwise: bounds read
//! at run time, signed constants, a reversed pair.

use ldh_ir::lir::{self, Op};

use crate::support::lower_text;

fn rands(p: &lir::Program) -> Vec<Op> {
    p.scripts
        .iter()
        .flat_map(|s| &s.blocks)
        .chain(p.routines.iter().flat_map(|r| &r.blocks))
        .flat_map(|b| &b.ops)
        .filter(|op| matches!(op, Op::Rand { .. } | Op::RandSpan { .. }))
        .cloned()
        .collect()
}

fn lowered(vars: &str, body: &str) -> Vec<Op> {
    let text = format!(
        "game P {{ target: dmg, edition: 1 }}\nrng bag seeded 9\n{vars}\nscene S {{\n  every frame {{ {body} }}\n  loop {{ yield }}\n}}\nstart S\n"
    );
    rands(&lower_text("p", &text).unwrap_or_else(|e| panic!("{e}")))
}

#[test]
fn constant_bounds_keep_the_one_byte_count() {
    let ops = lowered("var r: u8 = 0", "r = rand(2, 9)");
    assert!(
        matches!(
            ops.as_slice(),
            [Op::Rand {
                lo: 2,
                hi: 9,
                stream: None,
                ..
            }]
        ),
        "{ops:?}"
    );
}

#[test]
fn computed_bounds_are_operands() {
    let ops = lowered("var n: u8 = 3\nvar r: u8 = 0", "r = rand(n, n + 4)");
    assert!(
        matches!(ops.as_slice(), [Op::RandSpan { stream: None, .. }]),
        "{ops:?}"
    );
}

#[test]
fn computed_bounds_on_a_stream_name_its_word() {
    let ops = lowered("var n: u8 = 3\nvar r: u8 = 0", "r = bag.rand(0, n)");
    assert!(
        matches!(
            ops.as_slice(),
            [Op::RandSpan {
                stream: Some(_),
                ..
            }]
        ),
        "{ops:?}"
    );
}

/// Constants a one-byte unsigned count cannot take, refused before, now
/// take the span: signed, and reversed.
#[test]
fn signed_or_reversed_constants_take_the_span() {
    let ops = lowered("var r: i8 = 0", "r = rand(-3, 2)");
    assert!(matches!(ops.as_slice(), [Op::RandSpan { .. }]), "{ops:?}");
    let ops = lowered("var r: u8 = 0", "r = rand(9, 2)");
    assert!(matches!(ops.as_slice(), [Op::RandSpan { .. }]), "{ops:?}");
}

#[test]
fn a_rand_wider_than_a_byte_is_still_refused() {
    let text = "game P { target: dmg, edition: 1 }\nvar n: u16 = 3\nvar r: u16 = 0\nscene S {\n  every frame { r = rand(0, n) }\n  loop { yield }\n}\nstart S\n";
    match lower_text("p", text) {
        Err(ldh_lower::LowerError::Unsupported { what, .. }) => {
            assert!(what.contains("a `rand` wider than a byte"), "{what}");
        }
        other => panic!("not refused: {other:?}"),
    }
}
