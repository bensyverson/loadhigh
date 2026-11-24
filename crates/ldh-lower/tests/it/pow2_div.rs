//! Leaf lower109: an unsigned integer `/` or `%` by a constant power of two
//! lowers as a right shift or a mask, with no `Div` or `Rem` op for the
//! backend's software division; signed, fixed-point, non-power-of-two and
//! computed divisors keep theirs. ldh-oracle's lang_pow2_div.rs compares
//! the results with the interpreter on the ROM.

use ldh_ir::lir::{Arith, Op, Program};

use crate::support::lower_text;

fn program(ty: &str, line: &str) -> Program {
    let text = format!(
        "game G {{ target: dmg, edition: 1 }}\n\
         var x: {ty} = 100\n\
         var y: {ty} = 3\n\
         var k: {ty} = 4\n\
         scene S {{\n  every frame {{ {line} }}\n}}\n\
         start S\n"
    );
    lower_text("pow2", &text).unwrap_or_else(|e| panic!("{ty} {line}: {e}"))
}

fn ops(p: &Program) -> impl Iterator<Item = &Op> {
    p.scripts
        .iter()
        .flat_map(|s| &s.blocks)
        .chain(p.routines.iter().flat_map(|r| &r.blocks))
        .flat_map(|b| &b.ops)
}

fn bins(p: &Program, op: Arith) -> usize {
    ops(p)
        .filter(|o| matches!(o, Op::Bin { op: x, .. } if *x == op))
        .count()
}

fn shifts(p: &Program) -> usize {
    ops(p)
        .filter(|o| matches!(o, Op::Shift { left: false, .. }))
        .count()
}

#[test]
fn an_unsigned_power_of_two_quotient_and_remainder_lower_without_division() {
    for ty in ["u8", "u16", "u32"] {
        for line in [
            "y = x / 8",
            "y = x % 8",
            "y = x / 1",
            "y = x % 1",
            "y = x / 2 + x % 4",
            "x /= 4",
            "x %= 4",
            "y = (x + 1) / 128",
            "y = k / 2",
        ] {
            let p = program(ty, line);
            assert_eq!(bins(&p, Arith::Div), 0, "{ty} {line}");
            assert_eq!(bins(&p, Arith::Rem), 0, "{ty} {line}");
        }
    }
}

#[test]
fn a_quotient_by_two_to_the_k_is_a_right_shift_of_k_bits() {
    let p = program("u16", "y = x / 256");
    assert_eq!(shifts(&p), 1);
    let p = program("u8", "x /= 8");
    let n: Vec<u8> = ops(&p)
        .filter_map(|o| match o {
            Op::Shift { n, left: false, .. } => Some(*n),
            _ => None,
        })
        .collect();
    assert_eq!(n, [3]);
}

#[test]
fn a_remainder_by_two_to_the_k_is_a_mask_of_k_bits() {
    let p = program("u16", "y = x % 256");
    assert_eq!(bins(&p, Arith::And), 1);
    assert_eq!(shifts(&p), 0);
}

#[test]
fn what_is_not_an_unsigned_power_of_two_keeps_its_division() {
    for (ty, line, div, rem) in [
        ("i8", "y = x / 8", 1, 0),
        ("i16", "y = x % 8", 0, 1),
        ("u8", "y = x / 10", 1, 0),
        ("u16", "y = x % 12", 0, 1),
        ("u8", "y = x / k", 1, 0),
        ("u32", "y = x % k", 0, 1),
        ("u8", "y = x / 0x81", 1, 0),
    ] {
        let p = program(ty, line);
        assert_eq!(bins(&p, Arith::Div), div, "{ty} {line}");
        assert_eq!(bins(&p, Arith::Rem), rem, "{ty} {line}");
    }
}

#[test]
fn a_fixed_point_division_by_two_keeps_its_division() {
    for line in ["f = f / 2", "f /= 2"] {
        let text = format!(
            "game G {{ target: dmg, edition: 1 }}\n\
             var f: fx = 1.5\n\
             scene S {{\n  every frame {{ {line} }}\n}}\n\
             start S\n"
        );
        let p = lower_text("fixed", &text).unwrap_or_else(|e| panic!("{line}: {e}"));
        assert_eq!(bins(&p, Arith::Div), 1, "{line}");
    }
}
