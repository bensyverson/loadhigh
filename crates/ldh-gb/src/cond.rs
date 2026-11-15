//! Branch conditions by patterns.md's rows: §5's comparisons (C1–C7),
//! K14's button tests, and T2 and T3's jumps on their flags.

use ldh_ir::lir::{Compare, Cond, Operand};
use ldh_tables::Scalar;

use crate::EmitError;
use crate::asm::Asm;
use crate::code::{button_mask, byte_of, latch, load_byte, width};

/// Emits a jump to `target` taken when `c` is `when` (§5, K14, T2, T3).
pub fn cond_jump(a: &mut Asm, c: &Cond, when: bool, target: &str) -> Result<(), EmitError> {
    let jump = |a: &mut Asm, true_flag: &str, false_flag: &str| {
        a.op(format!(
            "jp {}, {target}",
            if when { true_flag } else { false_flag }
        ));
    };
    match c {
        Cond::Not(inner) => cond_jump(a, inner, !when, target)?,
        Cond::Truthy(o) => {
            load_byte(a, o, 0);
            for i in 1..width(o) {
                a.op("ld b, a");
                load_byte(a, o, i);
                a.op("or b");
            }
            a.op("and a");
            jump(a, "nz", "z");
        }
        Cond::Button { set, button } => {
            a.op(format!("ldh a, [{}]", latch(*set)));
            a.op(format!("and {}", button_mask(*button)));
            jump(a, "nz", "z");
        }
        Cond::Compare { op, a: x, b } => compare(a, *op, x, b, when, target)?,
    }
    Ok(())
}

/// C1–C7 on one-byte operands; wider ones by [`crate::wide::compare`].
fn compare(
    a: &mut Asm,
    op: Compare,
    x: &Operand,
    b: &Operand,
    when: bool,
    target: &str,
) -> Result<(), EmitError> {
    let ty = x.ty();
    if width(x) != width(b) {
        return Err(EmitError::Lir(format!(
            "a comparison of {} with {}",
            ty.name(),
            b.ty().name()
        )));
    }
    if width(x) > 1 {
        return crate::wide::compare(a, op, x, b, when, target);
    }
    let signed = ty == Scalar::I8;
    let bias = if signed { 0x80 } else { 0 };
    // (true flag, false flag) after `cp`.
    let flags = |o: Compare| match o {
        Compare::Eq => ("z", "nz"),
        Compare::Ne => ("nz", "z"),
        Compare::Lt | Compare::Le => ("c", "nc"),
        Compare::Gt | Compare::Ge => ("nc", "c"),
    };
    let take = |a: &mut Asm, (t, f): (&str, &str)| {
        a.op(format!("jp {}, {target}", if when { t } else { f }));
    };
    if let Operand::Imm { value, .. } = b {
        let n = (byte_of(*value, 0) ^ bias) as u16;
        load_byte(a, x, 0);
        if signed {
            a.op("xor $80");
        }
        match op {
            Compare::Le | Compare::Gt if n == 255 => {
                // `x <= 255` is always true, `x > 255` never (C4).
                if when == (op == Compare::Le) {
                    a.op(format!("jp {target}"));
                }
            }
            Compare::Le | Compare::Gt => {
                a.op(format!("cp {}", n + 1));
                take(a, flags(op));
            }
            _ => {
                a.op(format!("cp {n}"));
                take(a, flags(op));
            }
        }
        return Ok(());
    }
    // C7: `cp c` sets the flags of A − C. `<=` and `>` swap the operands.
    let (first, second, op) = match op {
        Compare::Le => (b, x, Compare::Ge),
        Compare::Gt => (b, x, Compare::Lt),
        o => (x, b, o),
    };
    load_byte(a, first, 0);
    if signed {
        a.op("xor $80");
    }
    a.op("ld b, a");
    load_byte(a, second, 0);
    if signed {
        a.op("xor $80");
    }
    a.op("ld c, a");
    a.op("ld a, b");
    a.op("cp c");
    take(a, flags(op));
    Ok(())
}
