//! §4's arithmetic rows: B1–B7 for one byte, W1, W2 and W7 in place,
//! and W3 generalized for the rest ([`crate::wide::bin`]).

use ldh_ir::lir::{Arith, Operand};

use crate::EmitError;
use crate::asm::{Asm, hex};
use crate::code::{a1, byte_of, load_byte, store_byte, width};

fn arith_mnemonic(op: Arith, first: bool) -> Option<&'static str> {
    Some(match (op, first) {
        (Arith::Add, true) => "add",
        (Arith::Add, false) => "adc",
        (Arith::Sub, true) => "sub",
        (Arith::Sub, false) => "sbc",
        (Arith::And, _) => "and",
        (Arith::Or, _) => "or",
        (Arith::Xor, _) => "xor",
        _ => return None,
    })
}
/// The division words (`hDivN`, `hDivD`, `hDivR`), embedded where any
/// division routine is.
pub(crate) const DIV_WORDS: &str = include_str!("div_words.asm");
/// `DivU16`, embedded where a word is divided or a signed division runs.
pub(crate) const DIV_U16: &str = include_str!("div_u16.asm");
/// `DivU8`, embedded where a byte is divided.
pub(crate) const DIV_U8: &str = include_str!("div_u8.asm");
/// `DivS16`, embedded where a signed integer is divided.
pub(crate) const DIV_S16: &str = include_str!("div_s16.asm");

/// The routine a `Bin` `op` into `dst` by `b` calls: None for anything
/// that is not a division, a wide one (math32.asm) and B7's power of two.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Division {
    U8,
    U16,
    S16,
}

impl Division {
    pub(crate) fn of(op: Arith, dst: &Operand, b: &Operand) -> Option<Division> {
        if !matches!(op, Arith::Div | Arith::Rem) || crate::math32::is_wide(op, dst) {
            return None;
        }
        if op == Arith::Rem
            && width(dst) == 1
            && !dst.ty().signed()
            && let Operand::Imm { value, .. } = b
            && *value > 0
            && (*value & (*value - 1)) == 0
        {
            return None;
        }
        if !dst.ty().signed() && width(dst) <= 2 {
            return Some(if width(dst) == 1 {
                Division::U8
            } else {
                Division::U16
            });
        }
        (dst.ty().integer() && width(dst) <= 2).then_some(Division::S16)
    }
}

/// Unsigned `x / b` or `x % b` of one or two bytes through div_u16.asm's
/// `DivU16` (or div_u8.asm's `DivU8` for one byte) (patterns.md Errata 43): both into its words, the high byte 0
/// for one byte, then the quotient or the remainder into `dst`.
fn div(
    a: &mut Asm,
    quotient: bool,
    dst: &Operand,
    x: &Operand,
    b: &Operand,
) -> Result<(), EmitError> {
    let n = width(dst);
    // A byte's quotient and remainder are `DivU8`'s eight steps; its words'
    // high bytes are neither read nor written.
    let words = if n == 1 { 1 } else { 2 };
    for (o, word) in [(x, "hDivN"), (b, "hDivD")] {
        for i in 0..words {
            if i < n {
                load_byte(a, o, i);
            } else {
                a.op("xor a");
            }
            a.op(format!("ldh [{word} + {i}], a"));
        }
    }
    a.op(if n == 1 { "call DivU8" } else { "call DivU16" });
    div_result(a, quotient, dst)
}

/// Errata 55: a signed integer `Div` or `Rem` of one or two bytes, both
/// operands sign-extended to two bytes, then `DivS16` (div_s16.asm: the
/// quotient truncated toward zero, the remainder of the dividend's sign,
/// as ldh-tables arith.rs ▸ trunc_div).
fn div_signed(
    a: &mut Asm,
    quotient: bool,
    dst: &Operand,
    x: &Operand,
    b: &Operand,
) -> Result<(), EmitError> {
    let n = width(dst);
    for (o, word) in [(x, "hDivN"), (b, "hDivD")] {
        load_byte(a, o, 0);
        a.op(format!("ldh [{word}], a"));
        if n > 1 {
            load_byte(a, o, 1);
        } else {
            // The sign bit into carry, then 0 or $FF.
            a.op("add a");
            a.op("sbc a");
        }
        a.op(format!("ldh [{word} + 1], a"));
    }
    a.op("call DivS16");
    div_result(a, quotient, dst)
}

/// The quotient (`hDivN`) or the remainder (`hDivR`) into `dst`.
fn div_result(a: &mut Asm, quotient: bool, dst: &Operand) -> Result<(), EmitError> {
    let n = width(dst);
    let from = if quotient { "hDivN" } else { "hDivR" };
    for i in 0..n {
        a.op(format!("ldh a, [{from} + {i}]"));
        store_byte(a, dst, i)?;
    }
    Ok(())
}

/// The multiplication routine's assembly, embedded where a `Mul` is.
pub(crate) const MUL: &str = include_str!("mul.asm");

/// `x * b` of one or two integer bytes through mul.asm's `MulU16`
/// (patterns.md Errata 47): the product's low bytes, which are the
/// wrapped product of signed and unsigned values alike.
fn mul(a: &mut Asm, dst: &Operand, x: &Operand, b: &Operand) -> Result<(), EmitError> {
    let n = width(dst);
    for (o, word) in [(x, "hMulA"), (b, "hMulB")] {
        for i in 0..2 {
            if i < n {
                load_byte(a, o, i);
            } else {
                a.op("xor a");
            }
            a.op(format!("ldh [{word} + {i}], a"));
        }
    }
    a.op("call MulU16");
    for i in 0..n {
        a.op(format!("ldh a, [hMulA + {i}]"));
        store_byte(a, dst, i)?;
    }
    Ok(())
}

/// A product's constant side as the multiplier `k` and the other operand:
/// `x * k` or `k * x`, where the constant folds to a plain number (a
/// negative one wraps, the low bytes of a product being the same for
/// signed and unsigned values).
fn factor<'a>(x: &'a Operand, b: &'a Operand) -> Option<(&'a Operand, u16)> {
    let imm = |o: &Operand| match o {
        Operand::Imm { value, .. } => Some(*value as u16),
        _ => None,
    };
    imm(b).map(|k| (x, k)).or_else(|| imm(x).map(|k| (b, k)))
}

/// `value * k` of one or two bytes, in the registers, by shifts and sums
/// of the multiplier's bits from its top: a doubling and, for a set bit,
/// an add of the multiplicand, 1 M each on `A` or 2 M on `HL`, where
/// `MulU16` takes about 250 M whatever the factor. The product's low
/// bytes, as `mul`'s are. A byte's chain stays in `A` with the
/// multiplicand in `C`; a word's runs in `HL` with it in `BC`.
fn scale(a: &mut Asm, dst: &Operand, value: &Operand, k: u16) -> Result<(), EmitError> {
    let word = width(dst) == 2;
    let bits = if word { k } else { k & 0xFF };
    if bits == 0 {
        for i in 0..width(dst) {
            a.op("xor a");
            store_byte(a, dst, i)?;
        }
        return Ok(());
    }
    let top = 15 - bits.leading_zeros();
    if !word {
        load_byte(a, value, 0);
        if bits.count_ones() > 1 {
            a.op("ld c, a");
        }
        for bit in (0..top).rev() {
            a.op("add a");
            if bits & (1 << bit) != 0 {
                a.op("add c");
            }
        }
        return store_byte(a, dst, 0);
    }
    load_byte(a, value, 0);
    a.op("ld c, a");
    load_byte(a, value, 1);
    a.op("ld b, a");
    a.op("ld h, b");
    a.op("ld l, c");
    for bit in (0..top).rev() {
        a.op("add hl, hl");
        if bits & (1 << bit) != 0 {
            a.op("add hl, bc");
        }
    }
    // `store_byte` kills `C` and `HL`: the high byte waits in `B`.
    a.op("ld b, h");
    a.op("ld a, l");
    store_byte(a, dst, 0)?;
    a.op("ld a, b");
    store_byte(a, dst, 1)
}

/// Whether loading a byte, shifting it in `A` and storing it back costs
/// less than [`shift`]'s walk through `[hl]`: from two bits on for a
/// place `A` loads and stores in one instruction, from four for one that
/// takes `HL` to reach both ways (a field of the owner, a slot, a
/// pointer).
fn in_a_is_cheaper(dst: &Operand, n: u8) -> bool {
    n >= if crate::chain::flat(dst) { 2 } else { 4 }
}

/// `A` shifted `n` bits, 1 to 7. A logical shift by a large count rotates
/// the nibble or the end bits round and masks off what fell in.
fn shift_a(a: &mut Asm, left: bool, signed: bool, n: u8) {
    if !left && signed {
        for _ in 0..n {
            a.op("sra a");
        }
        return;
    }
    match n {
        1..=3 if left => {
            for _ in 0..n {
                a.op("add a");
            }
            return;
        }
        1 | 2 => {
            for _ in 0..n {
                a.op("srl a");
            }
            return;
        }
        3 => {
            for _ in 0..3 {
                a.op("rrca");
            }
        }
        4 => a.op("swap a"),
        5 => {
            a.op("swap a");
            a.op(if left { "add a" } else { "rrca" });
        }
        _ => {
            for _ in n..8 {
                a.op(if left { "rrca" } else { "rlca" });
            }
        }
    }
    // The bits the shift keeps.
    let keep: u8 = if left { 0xFF << n } else { 0xFF >> n };
    a.op(format!("and {keep}"));
}

/// §4: B1–B6 for one byte; W1, W2 and W7 for a wider value in place, and a
/// byte shifted far enough in `A` ([`in_a_is_cheaper`]).
/// Errata 18 (S7's X13 in memory): `dst` shifted `n` bits in place, each
/// bit across its bytes through `HL` (`sla`/`rl` up from the low byte,
/// `sra` or `srl`/`rr` down from the high one).
pub(crate) fn shift(a: &mut Asm, dst: &Operand, left: bool, n: u8) -> Result<(), EmitError> {
    let w = width(dst);
    if n == 0 {
        return Ok(());
    }
    if w == 1 && n < 8 && in_a_is_cheaper(dst, n) {
        load_byte(a, dst, 0);
        shift_a(a, left, dst.ty().signed(), n);
        return store_byte(a, dst, 0);
    }
    let m = |i: u16| match (left, i, dst.ty().signed()) {
        (true, 0, _) => "sla",
        (true, _, _) => "rl",
        (false, 0, true) => "sra",
        (false, 0, false) => "srl",
        (false, _, _) => "rr",
    };
    if w == 2
        && (n > 3 || (n == 3 && crate::track::switches().shift_regs))
        && crate::chain::flat(dst)
    {
        // Errata 71: both bytes in `B` (high) and `C`, shifted there,
        // 4 M a bit against the memory loop's 14. At three bits it ties
        // with memory and wins only where the tracker serves the loads
        // (Switches::shift_regs); at one and two it costs more.
        load_byte(a, dst, 0);
        a.op("ld c, a");
        load_byte(a, dst, 1);
        a.op("ld b, a");
        for _ in 0..n {
            if left {
                a.op(format!("{} c", m(0)));
                a.op("rl b");
            } else {
                a.op(format!("{} b", m(0)));
                a.op("rr c");
            }
        }
        a.op("ld a, c");
        store_byte(a, dst, 0)?;
        a.op("ld a, b");
        return store_byte(a, dst, 1);
    }
    let first = if left { 0 } else { w - 1 };
    crate::code::hl_at(a, dst, first)?;
    // Errata 71: up to three bits unrolled, each walking the bytes and
    // back, with no counter.
    let unrolled = n <= 3;
    let count = a.fresh();
    if !unrolled {
        a.op(format!("ld b, {n}"));
        a.label(&count);
    }
    let bits = if unrolled { n } else { 1 };
    for bit in 0..bits {
        for i in 0..w {
            if i > 0 {
                a.op(crate::code::step_hl(a, dst, left));
            }
            a.op(format!("{} [hl]", m(i)));
        }
        // Back to the first byte for the next bit.
        if !unrolled || bit + 1 < bits {
            for _ in 1..w {
                a.op(crate::code::step_hl(a, dst, !left));
            }
        }
    }
    if !unrolled {
        a.op("dec b");
        a.op(format!("jr nz, {count}"));
    }
    Ok(())
}

/// `dst` shifted in place by the count in `count`, a byte the lowering has
/// held to the width: `B` counts the passes, one bit each (a loop that
/// runs `count` times, none for 0). A byte shifts in `A` and a word in
/// `HL` (`add hl, hl`, or `sra`/`srl` and `rr` from the top), 5 M and
/// 7 M a bit; a wider value goes through memory a bit at a time, as
/// [`shift`] does, with the count's loop round it.
pub(crate) fn shift_by(
    a: &mut Asm,
    dst: &Operand,
    left: bool,
    count: &Operand,
) -> Result<(), EmitError> {
    let w = width(dst);
    let signed = dst.ty().signed();
    let (again, test) = (a.fresh(), a.fresh());
    load_byte(a, count, 0);
    a.op("ld b, a");
    match w {
        1 => {
            load_byte(a, dst, 0);
            a.op("inc b");
            a.op(format!("jr {test}"));
            a.label(&again);
            a.op(match (left, signed) {
                (true, _) => "add a",
                (false, true) => "sra a",
                (false, false) => "srl a",
            });
            a.label(&test);
            a.op("dec b");
            a.op(format!("jr nz, {again}"));
            store_byte(a, dst, 0)
        }
        2 => {
            load_byte(a, dst, 0);
            a.op("ld c, a");
            load_byte(a, dst, 1);
            a.op("ld h, a");
            a.op("ld l, c");
            a.op("inc b");
            a.op(format!("jr {test}"));
            a.label(&again);
            if left {
                a.op("add hl, hl");
            } else {
                a.op(if signed { "sra h" } else { "srl h" });
                a.op("rr l");
            }
            a.label(&test);
            a.op("dec b");
            a.op(format!("jr nz, {again}"));
            // `store_byte` kills `C` and `HL`: the high byte waits in `B`.
            a.op("ld b, h");
            a.op("ld a, l");
            store_byte(a, dst, 0)?;
            a.op("ld a, b");
            store_byte(a, dst, 1)
        }
        _ => {
            let first = if left { 0 } else { w - 1 };
            crate::code::hl_at(a, dst, first)?;
            a.op("inc b");
            a.op(format!("jr {test}"));
            a.label(&again);
            for i in 0..w {
                if i > 0 {
                    a.op(crate::code::step_hl(a, dst, left));
                }
                a.op(match (left, i, signed) {
                    (true, 0, _) => "sla [hl]",
                    (true, _, _) => "rl [hl]",
                    (false, 0, true) => "sra [hl]",
                    (false, 0, false) => "srl [hl]",
                    (false, _, _) => "rr [hl]",
                });
            }
            for _ in 1..w {
                a.op(crate::code::step_hl(a, dst, !left));
            }
            a.label(&test);
            a.op("dec b");
            a.op(format!("jr nz, {again}"));
            Ok(())
        }
    }
}

/// §4: B1–B6 for one byte; W1, W2 and W7 for a wider value in place.
pub(crate) fn bin(
    a: &mut Asm,
    op: Arith,
    dst: &Operand,
    x: &Operand,
    b: &Operand,
) -> Result<(), EmitError> {
    let no_row = || EmitError::NoRow(format!("Bin {op:?} {dst:?} = {x:?}, {b:?}"));
    if crate::math32::is_wide(op, dst) {
        return crate::math32::bin(a, op, dst, x, b);
    }
    if op == Arith::Rem
        && width(dst) == 1
        && !dst.ty().signed()
        && let Operand::Imm { value, .. } = b
        && *value > 0
        && (*value & (*value - 1)) == 0
    {
        // B7: `x % 2^k` unsigned is `and 2^k - 1`.
        load_byte(a, x, 0);
        a.op(format!("and {}", value - 1));
        return store_byte(a, dst, 0);
    }
    if Division::of(op, dst, b).is_some_and(|d| d != Division::S16) {
        return div(a, op == Arith::Div, dst, x, b);
    }
    if op == Arith::Mul && !dst.ty().fixed() && width(dst) <= 2 {
        if let Some((value, k)) = factor(x, b) {
            return scale(a, dst, value, k);
        }
        return mul(a, dst, x, b);
    }
    if matches!(op, Arith::SatAdd | Arith::SatSub) {
        return crate::wide::bin(a, op, dst, x, b);
    }
    if matches!(op, Arith::Div | Arith::Rem) && dst.ty().integer() && width(dst) <= 2 {
        return div_signed(a, op == Arith::Div, dst, x, b);
    }
    let m = arith_mnemonic(op, true).ok_or_else(no_row)?;
    let in_place = dst == x;
    if width(dst) > 1 {
        let in_place_imm = in_place && matches!(op, Arith::Add | Arith::Sub);
        let (Operand::Imm { value, .. }, true) = (b, in_place_imm) else {
            return crate::wide::bin(a, op, dst, x, b).map_err(|_| no_row());
        };
        match dst {
            Operand::Base { offset, .. } => a1(a, *offset),
            Operand::Abs { address, .. } => a.op(format!("ld hl, {}", hex(*address))),
            _ => return crate::wide::bin(a, op, dst, x, b).map_err(|_| no_row()),
        }
        let n = width(dst);
        for i in 0..n {
            let m = arith_mnemonic(op, i == 0).ok_or_else(no_row)?;
            a.op("ld a, [hl]");
            a.op(format!("{m} {}", byte_of(*value, i)));
            a.op(if i + 1 < n {
                "ld [hl+], a"
            } else {
                "ld [hl], a"
            });
        }
        return Ok(());
    }
    match (b, dst) {
        (Operand::Imm { value: 1, .. }, Operand::Abs { address, .. })
            if in_place && op == Arith::Add =>
        {
            a.op(format!("ld hl, {}", hex(*address)));
            a.op("inc [hl]");
        }
        (Operand::Imm { value: 1, .. }, Operand::Base { offset, .. })
            if in_place && op == Arith::Add =>
        {
            a1(a, *offset);
            a.op("inc [hl]");
        }
        (Operand::Imm { value, .. }, Operand::Base { offset, .. }) if in_place => {
            a1(a, *offset);
            a.op("ld a, [hl]");
            a.op(format!("{m} {}", byte_of(*value, 0)));
            a.op("ld [hl], a");
        }
        (Operand::Imm { value, .. }, _) => {
            load_byte(a, x, 0);
            a.op(format!("{m} {}", byte_of(*value, 0)));
            store_byte(a, dst, 0)?;
        }
        (Operand::Abs { address, .. }, _) => {
            load_byte(a, x, 0);
            a.op("ld b, a");
            a.op(format!("ld a, [{}]", hex(*address)));
            a.op("ld c, a");
            a.op("ld a, b");
            a.op(format!("{m} c"));
            store_byte(a, dst, 0)?;
        }
        // The right operand waits in `C`, which a load leaves alone (it
        // kills only `A` and `HL`); every `hT` byte may be a live `Tmp`.
        (
            Operand::Base { .. }
            | Operand::Saved { .. }
            | Operand::Tmp { .. }
            | Operand::Other { .. }
            | Operand::Ind { .. }
            | Operand::Single { .. },
            _,
        ) => {
            load_byte(a, b, 0);
            a.op("ld c, a");
            load_byte(a, x, 0);
            a.op(format!("{m} c"));
            store_byte(a, dst, 0)?;
        }
    }
    Ok(())
}

/// The division routines the program calls, `DivS16` taking `DivU16` with it.
pub(crate) fn divisions(p: &ldh_ir::lir::Program) -> Vec<Division> {
    let mut found = Vec::new();
    for op in p
        .scripts
        .iter()
        .flat_map(|s| &s.blocks)
        .chain(p.routines.iter().flat_map(|r| &r.blocks))
        .flat_map(|b| &b.ops)
    {
        if let ldh_ir::lir::Op::Bin { op, dst, b, .. } = op
            && let Some(d) = Division::of(*op, dst, b)
            && !found.contains(&d)
        {
            found.push(d);
        }
    }
    if found.contains(&Division::S16) && !found.contains(&Division::U16) {
        found.push(Division::U16);
    }
    found
}

/// Whether the program multiplies one or two integer bytes (a `Mul`), so
/// needs mul.asm.
pub(crate) fn multiplies(p: &ldh_ir::lir::Program) -> bool {
    p.scripts
        .iter()
        .flat_map(|s| &s.blocks)
        .chain(p.routines.iter().flat_map(|r| &r.blocks))
        .flat_map(|b| &b.ops)
        .any(|op| {
            matches!(
                op,
                ldh_ir::lir::Op::Bin {
                    op: ldh_ir::lir::Arith::Mul,
                    dst,
                    a,
                    b,
                } if !crate::math32::is_wide(ldh_ir::lir::Arith::Mul, dst)
                    && factor(a, b).is_none()
            )
        })
}
