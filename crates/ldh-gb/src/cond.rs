//! Branch conditions by patterns.md's rows: §5's comparisons (C1–C7),
//! K14's button tests, and T2 and T3's jumps on their flags. Three of
//! step 4.2's selection rules are made here, each behind its switch
//! (project/2026-11-27-typed-backend-design.md ▸ Step 4.2): a constant on
//! the left is swapped to the right, a compare of two places goes through
//! `C` alone, and `cp 0` is `and a`.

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
    let sw = crate::track::switches();
    // A constant on the left goes to the right (Switches::compare_swap):
    // `n < x` is `x > n`, `n <= x` is `x >= n`; equality reads the same
    // either way, and the flip keeps whether an operand equal to the other
    // passes, so the strictness of each comparison holds.
    if sw.compare_swap && matches!(x, Operand::Imm { .. }) && !matches!(b, Operand::Imm { .. }) {
        return compare(a, swapped(op), b, x, when, target);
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
            // `and a` sets Z and C as `cp 0` does (Z when A is 0, C never)
            // and differs in H and N, which the jump does not read; no row
            // reads a flag it has not set (sm83/live.rs ▸ lir_block), so
            // nothing after the jump reads them either
            // (Switches::cp_zero).
            _ if n == 0 && sw.cp_zero => {
                a.op("and a");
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
    if sw.compare_in_c {
        // The right operand into `C` first: a load kills `A` and `HL` only
        // (code.rs ▸ load_byte), so `C` holds while the left loads into
        // `A`, and no copy through `B` is needed (Switches::compare_in_c).
        load_byte(a, second, 0);
        if signed {
            a.op("xor $80");
        }
        a.op("ld c, a");
        load_byte(a, first, 0);
        if signed {
            a.op("xor $80");
        }
    } else {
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
    }
    a.op("cp c");
    take(a, flags(op));
    Ok(())
}

/// The comparison with its operands swapped: `x op y` is `y (swapped op) x`.
fn swapped(op: Compare) -> Compare {
    match op {
        Compare::Lt => Compare::Gt,
        Compare::Le => Compare::Ge,
        Compare::Gt => Compare::Lt,
        Compare::Ge => Compare::Le,
        Compare::Eq | Compare::Ne => op,
    }
}
