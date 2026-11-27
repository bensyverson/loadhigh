//! The SM83's instruction set, written once: each mnemonic and operand
//! form with what it reads, writes and costs. Bytes, M-cycles and flag
//! effects are checked against `gbcli opcode` (gbdev's table, itself
//! checked against rgbasm) over every form, by ldh's tests/it/sm83_table.rs;
//! the reads and writes of registers and memory are this table's own.
//!
//! A row's registers are written as [`Loc`]s: a fixed register, or the
//! registers an operand names, resolved against the instruction.

use std::sync::OnceLock;

use super::effects::{FlagEffect, Flags, Flow};
use super::{Insn, Mnemonic, Operand, R8, R16};

/// A form's operand, as a pattern.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Pat {
    None,
    A,
    /// Any 8-bit register (`A` too: rows for `A` come first).
    R8,
    /// `bc`, `de`, `hl` or `sp`.
    R16,
    Hl,
    Sp,
    Af,
    /// An immediate, or a jump target, `@`-relative or not.
    Imm,
    IndHl,
    /// `[hl+]` or `[hl-]`.
    IndStep,
    /// `[bc]` or `[de]`.
    IndBcDe,
    IndC,
    Mem,
    SpPlus,
    Cond,
}

impl Pat {
    fn matches(self, o: Option<&Operand>) -> bool {
        use super::Ind;
        let Some(o) = o else {
            return self == Pat::None;
        };
        matches!(
            (self, o),
            (Pat::A, Operand::R8(R8::A))
                | (Pat::R8, Operand::R8(_))
                | (
                    Pat::R16,
                    Operand::R16(R16::Bc | R16::De | R16::Hl | R16::Sp)
                )
                | (Pat::Hl, Operand::R16(R16::Hl))
                | (Pat::Sp, Operand::R16(R16::Sp))
                | (Pat::Af, Operand::R16(R16::Af))
                | (Pat::Imm, Operand::Imm(_) | Operand::Here(_))
                | (Pat::IndHl, Operand::Ind(Ind::Hl))
                | (Pat::IndStep, Operand::Ind(Ind::HlInc | Ind::HlDec))
                | (Pat::IndBcDe, Operand::Ind(Ind::Bc | Ind::De))
                | (Pat::IndC, Operand::Ind(Ind::C))
                | (Pat::Mem, Operand::Mem(_))
                | (Pat::SpPlus, Operand::SpPlus(_))
                | (Pat::Cond, Operand::Cond(_))
        )
    }
}

/// A register or registers a row reads or writes.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Loc {
    A,
    Sp,
    Hl,
    /// The registers operand 0 or 1 names as a value.
    Op0,
    Op1,
    /// The registers operand 0 or 1 holds its address in.
    Addr0,
    Addr1,
}

/// The memory a row reads or writes.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum MemRef {
    None,
    /// What operand 0 or 1 names.
    Op0,
    Op1,
    Stack,
}

/// What an instruction occupies: its bytes, and its M-cycles when a
/// conditional branch is taken and when it is not (equal otherwise).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Cost {
    pub bytes: u8,
    pub taken: u8,
    pub not_taken: u8,
}

#[derive(Clone, Debug)]
pub(super) struct Row {
    pub op: Mnemonic,
    pub pats: [Pat; 2],
    pub reads: &'static [Loc],
    pub writes: &'static [Loc],
    pub flags_read: Flags,
    pub flags: [FlagEffect; 4],
    pub mem_read: MemRef,
    pub mem_write: MemRef,
    pub flow: Flow,
    pub cost: Cost,
}

fn fx(s: &str) -> [FlagEffect; 4] {
    let b = s.as_bytes();
    let one = |c: u8, letter: u8| match c {
        c if c == letter => FlagEffect::Result,
        b'0' => FlagEffect::Zero,
        b'1' => FlagEffect::One,
        _ => FlagEffect::Keep,
    };
    [
        one(b[0], b'Z'),
        one(b[1], b'N'),
        one(b[2], b'H'),
        one(b[3], b'C'),
    ]
}

/// A row with nothing read or written yet; the builders add to it.
fn row(op: Mnemonic, pats: [Pat; 2], bytes: u8, cycles: u8) -> Row {
    Row {
        op,
        pats,
        reads: &[],
        writes: &[],
        flags_read: Flags::NONE,
        flags: fx("----"),
        mem_read: MemRef::None,
        mem_write: MemRef::None,
        flow: Flow::Next,
        cost: Cost {
            bytes,
            taken: cycles,
            not_taken: cycles,
        },
    }
}

impl Row {
    fn r(mut self, l: &'static [Loc]) -> Row {
        self.reads = l;
        self
    }

    fn w(mut self, l: &'static [Loc]) -> Row {
        self.writes = l;
        self
    }

    fn f(mut self, s: &str) -> Row {
        self.flags = fx(s);
        self
    }

    fn rf(mut self, f: Flags) -> Row {
        self.flags_read = f;
        self
    }

    fn mr(mut self, m: MemRef) -> Row {
        self.mem_read = m;
        self
    }

    fn mw(mut self, m: MemRef) -> Row {
        self.mem_write = m;
        self
    }

    fn flow(mut self, f: Flow) -> Row {
        self.flow = f;
        self
    }

    /// The M-cycles of a conditional branch that is not taken.
    fn not_taken(mut self, m: u8) -> Row {
        self.cost.not_taken = m;
        self
    }
}

use Loc::{A as LA, Addr0, Addr1, Hl as LHl, Op0, Op1, Sp as LSp};
use MemRef::{Op0 as M0, Op1 as M1, Stack};
use Pat::{
    A, Af, Cond, Hl, Imm, IndBcDe, IndC, IndHl, IndStep, Mem, R8 as PR8, R16 as PR16, Sp, SpPlus,
};

/// Every form's row. Where two rows could match, the earlier wins.
fn build() -> Vec<Row> {
    use Mnemonic::*;
    let none = Pat::None;
    let mut t = vec![
        // Loads.
        row(Ld, [PR8, PR8], 1, 1).r(&[Op1]).w(&[Op0]),
        row(Ld, [PR8, Imm], 2, 2).w(&[Op0]),
        row(Ld, [PR8, IndHl], 1, 2).r(&[Addr1]).w(&[Op0]).mr(M1),
        row(Ld, [A, IndStep], 1, 2)
            .r(&[Addr1])
            .w(&[LA, Addr1])
            .mr(M1),
        row(Ld, [A, IndBcDe], 1, 2).r(&[Addr1]).w(&[LA]).mr(M1),
        row(Ld, [IndHl, PR8], 1, 2).r(&[Op1, Addr0]).mw(M0),
        row(Ld, [IndStep, A], 1, 2)
            .r(&[LA, Addr0])
            .w(&[Addr0])
            .mw(M0),
        row(Ld, [IndBcDe, A], 1, 2).r(&[LA, Addr0]).mw(M0),
        row(Ld, [IndHl, Imm], 2, 3).r(&[Addr0]).mw(M0),
        row(Ld, [A, Mem], 3, 4).w(&[LA]).mr(M1),
        row(Ld, [Mem, A], 3, 4).r(&[LA]).mw(M0),
        row(Ld, [Sp, Hl], 1, 2).r(&[LHl]).w(&[LSp]),
        row(Ld, [PR16, Imm], 3, 3).w(&[Op0]),
        row(Ld, [Mem, Sp], 3, 5).r(&[LSp]).mw(M0),
        row(Ld, [Hl, SpPlus], 2, 3).r(&[LSp]).w(&[LHl]).f("00HC"),
        row(Ldh, [A, Mem], 2, 3).w(&[LA]).mr(M1),
        row(Ldh, [Mem, A], 2, 3).r(&[LA]).mw(M0),
        row(Ldh, [A, IndC], 1, 2).r(&[Addr1]).w(&[LA]).mr(M1),
        row(Ldh, [IndC, A], 1, 2).r(&[LA, Addr0]).mw(M0),
        // The stack.
        row(Push, [Af, none], 1, 4)
            .r(&[LA, LSp])
            .w(&[LSp])
            .rf(Flags::ALL)
            .mw(Stack),
        row(Push, [PR16, none], 1, 4)
            .r(&[Op0, LSp])
            .w(&[LSp])
            .mw(Stack),
        row(Pop, [Af, none], 1, 3)
            .r(&[LSp])
            .w(&[LA, LSp])
            .f("ZNHC")
            .mr(Stack),
        row(Pop, [PR16, none], 1, 3)
            .r(&[LSp])
            .w(&[Op0, LSp])
            .mr(Stack),
        // 16-bit arithmetic.
        row(Add, [Hl, PR16], 1, 2)
            .r(&[LHl, Op1])
            .w(&[LHl])
            .f("-0HC"),
        row(Add, [Sp, Imm], 2, 4).r(&[LSp]).w(&[LSp]).f("00HC"),
        row(Inc, [PR16, none], 1, 2).r(&[Op0]).w(&[Op0]),
        row(Dec, [PR16, none], 1, 2).r(&[Op0]).w(&[Op0]),
        // 8-bit inc and dec.
        row(Inc, [PR8, none], 1, 1).r(&[Op0]).w(&[Op0]).f("Z0H-"),
        row(Dec, [PR8, none], 1, 1).r(&[Op0]).w(&[Op0]).f("Z1H-"),
        row(Inc, [IndHl, none], 1, 3)
            .r(&[Addr0])
            .f("Z0H-")
            .mr(M0)
            .mw(M0),
        row(Dec, [IndHl, none], 1, 3)
            .r(&[Addr0])
            .f("Z1H-")
            .mr(M0)
            .mw(M0),
        // The accumulator's rotates.
        row(Rlca, [none, none], 1, 1).r(&[LA]).w(&[LA]).f("000C"),
        row(Rrca, [none, none], 1, 1).r(&[LA]).w(&[LA]).f("000C"),
        row(Rla, [none, none], 1, 1)
            .r(&[LA])
            .w(&[LA])
            .f("000C")
            .rf(Flags::C),
        row(Rra, [none, none], 1, 1)
            .r(&[LA])
            .w(&[LA])
            .f("000C")
            .rf(Flags::C),
        // Single-operand and no-operand instructions.
        row(Daa, [none, none], 1, 1)
            .r(&[LA])
            .w(&[LA])
            .f("Z-0C")
            .rf(Flags::N.union(Flags::H).union(Flags::C)),
        row(Cpl, [none, none], 1, 1).r(&[LA]).w(&[LA]).f("-11-"),
        row(Scf, [none, none], 1, 1).f("-001"),
        row(Ccf, [none, none], 1, 1).f("-00C").rf(Flags::C),
        row(Nop, [none, none], 1, 1),
        row(Halt, [none, none], 1, 1),
        row(Stop, [none, none], 2, 1),
        row(Di, [none, none], 1, 1),
        row(Ei, [none, none], 1, 1),
        // Control flow.
        row(Jp, [Imm, none], 3, 4).flow(Flow::Jump),
        row(Jp, [Cond, Imm], 3, 4).flow(Flow::CondJump).not_taken(3),
        row(Jp, [Hl, none], 1, 1).r(&[LHl]).flow(Flow::JumpHl),
        row(Jr, [Imm, none], 2, 3).flow(Flow::Jump),
        row(Jr, [Cond, Imm], 2, 3).flow(Flow::CondJump).not_taken(2),
        row(Call, [Imm, none], 3, 6)
            .r(&[LSp])
            .w(&[LSp])
            .flow(Flow::Call)
            .mw(Stack),
        row(Call, [Cond, Imm], 3, 6)
            .r(&[LSp])
            .w(&[LSp])
            .flow(Flow::CondCall)
            .mw(Stack)
            .not_taken(3),
        row(Ret, [none, none], 1, 4)
            .r(&[LSp])
            .w(&[LSp])
            .flow(Flow::Return)
            .mr(Stack),
        row(Ret, [Cond, none], 1, 5)
            .r(&[LSp])
            .w(&[LSp])
            .flow(Flow::CondReturn)
            .mr(Stack)
            .not_taken(2),
        row(Reti, [none, none], 1, 4)
            .r(&[LSp])
            .w(&[LSp])
            .flow(Flow::Return)
            .mr(Stack),
        row(Rst, [Imm, none], 1, 4)
            .r(&[LSp])
            .w(&[LSp])
            .flow(Flow::Reset)
            .mw(Stack),
    ];
    // The ALU operations: `xor a` and `sub a` do not read `A`.
    for (op, flags, carry) in [
        (Add, "Z0HC", false),
        (Adc, "Z0HC", true),
        (Sub, "Z1HC", false),
        (Sbc, "Z1HC", true),
        (And, "Z010", false),
        (Xor, "Z000", false),
        (Or, "Z000", false),
        (Cp, "Z1HC", false),
    ] {
        let rf = if carry { Flags::C } else { Flags::NONE };
        let dst: &'static [Loc] = if op == Cp { &[] } else { &[LA] };
        match op {
            Xor => t.push(row(op, [A, none], 1, 1).w(&[LA]).f("1000")),
            Sub => t.push(row(op, [A, none], 1, 1).w(&[LA]).f("1100")),
            // `A - A - carry` is `-carry` whatever `A` was, and the carry
            // out is the carry in.
            Sbc => t.push(row(op, [A, none], 1, 1).w(&[LA]).f("Z1H-").rf(Flags::C)),
            Cp => t.push(row(op, [A, none], 1, 1).f("1100")),
            _ => {}
        }
        t.push(
            row(op, [PR8, none], 1, 1)
                .r(&[LA, Op0])
                .w(dst)
                .f(flags)
                .rf(rf),
        );
        t.push(
            row(op, [IndHl, none], 1, 2)
                .r(&[LA, Addr0])
                .w(dst)
                .f(flags)
                .rf(rf)
                .mr(M0),
        );
        t.push(row(op, [Imm, none], 2, 2).r(&[LA]).w(dst).f(flags).rf(rf));
    }
    // The CB-prefixed rotates and shifts.
    for (op, flags, carry) in [
        (Rlc, "Z00C", false),
        (Rrc, "Z00C", false),
        (Rl, "Z00C", true),
        (Rr, "Z00C", true),
        (Sla, "Z00C", false),
        (Sra, "Z00C", false),
        (Swap, "Z000", false),
        (Srl, "Z00C", false),
    ] {
        let rf = if carry { Flags::C } else { Flags::NONE };
        t.push(
            row(op, [PR8, none], 2, 2)
                .r(&[Op0])
                .w(&[Op0])
                .f(flags)
                .rf(rf),
        );
        t.push(
            row(op, [IndHl, none], 2, 4)
                .r(&[Addr0])
                .f(flags)
                .rf(rf)
                .mr(M0)
                .mw(M0),
        );
    }
    // Bit tests and changes: operand 0 is the bit number.
    t.push(row(Bit, [Imm, PR8], 2, 2).r(&[Op1]).f("Z01-"));
    t.push(row(Bit, [Imm, IndHl], 2, 3).r(&[Addr1]).f("Z01-").mr(M1));
    for op in [Res, Set] {
        t.push(row(op, [Imm, PR8], 2, 2).r(&[Op1]).w(&[Op1]));
        t.push(row(op, [Imm, IndHl], 2, 4).r(&[Addr1]).mr(M1).mw(M1));
    }
    t
}

/// The table, built once and grouped by mnemonic.
fn rows() -> &'static [Vec<Row>] {
    static ROWS: OnceLock<Vec<Vec<Row>>> = OnceLock::new();
    ROWS.get_or_init(|| {
        let mut by = vec![Vec::new(); Mnemonic::ALL.len()];
        for r in build() {
            by[r.op as usize].push(r);
        }
        by
    })
}

/// The row of `insn`'s form, and its operands with an explicit `A` before
/// an ALU operation's operand dropped (`add a, 5` is `add 5`).
pub(super) fn lookup(insn: &Insn) -> Option<(&'static Row, [Option<&Operand>; 2])> {
    let mut ops = [insn.x.as_ref(), insn.y.as_ref()];
    let alu = matches!(
        insn.op,
        Mnemonic::Add
            | Mnemonic::Adc
            | Mnemonic::Sub
            | Mnemonic::Sbc
            | Mnemonic::And
            | Mnemonic::Or
            | Mnemonic::Xor
            | Mnemonic::Cp
    );
    if alu && ops[0] == Some(&Operand::R8(R8::A)) && ops[1].is_some() {
        ops = [ops[1], None];
    }
    let row = rows()[insn.op as usize]
        .iter()
        .find(|r| r.pats[0].matches(ops[0]) && r.pats[1].matches(ops[1]))?;
    Some((row, ops))
}

/// Which of flow.rs's answers a divergence concerns.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Which {
    AUse,
    FUse,
}

/// One form where the table and flow.rs answer differently, and why.
#[derive(Clone, Copy)]
pub struct Divergence {
    pub which: Which,
    /// Whether an instruction is of the form.
    pub applies: fn(&Insn) -> bool,
    pub why: &'static str,
}

/// Where this table and flow.rs's hand-written `a_use` and `f_use` differ
/// on an instruction form, and why. flow.rs answers `Reads` for anything it
/// does not recognize, which is the safe side; the table knows these forms.
/// The test in ldh's tests/it/sm83_table.rs allows exactly these.
pub const FLOW_DIVERGENCES: &[Divergence] = &[
    Divergence {
        which: Which::AUse,
        applies: |i| matches!(i.op, Mnemonic::Halt | Mnemonic::Stop),
        why: "flow.rs reads A at an instruction it does not model; halt and stop touch no register",
    },
    Divergence {
        which: Which::AUse,
        applies: |i| {
            matches!(i.op, Mnemonic::Xor | Mnemonic::Sub)
                && i.x == Some(Operand::R8(R8::A))
                && i.y == Some(Operand::R8(R8::A))
        },
        why: "flow.rs kills A at `xor a` and `sub a` but reads it at the spelling `xor a, a`; the emitter writes the short one",
    },
    Divergence {
        which: Which::AUse,
        applies: |i| {
            matches!(i.op, Mnemonic::Sbc | Mnemonic::Cp)
                && i.x == Some(Operand::R8(R8::A))
                && matches!(i.y, None | Some(Operand::R8(R8::A)))
        },
        why: "`sbc a` leaves -carry and `cp a` compares A with itself, whatever A held; flow.rs reads A at every ALU operation on a register",
    },
    Divergence {
        which: Which::FUse,
        applies: |i| matches!(i.op, Mnemonic::Halt | Mnemonic::Stop),
        why: "flow.rs reads the flags at an instruction it does not model; halt and stop touch no flag",
    },
    Divergence {
        which: Which::FUse,
        applies: |i| i.op == Mnemonic::Add && i.x == Some(Operand::R16(R16::Sp)),
        why: "add sp, e sets every flag (00HC); flow.rs has no arm for it and reads the flags",
    },
    Divergence {
        which: Which::FUse,
        applies: |i| i.op == Mnemonic::Ld && matches!(i.y, Some(Operand::SpPlus(_))),
        why: "ld hl, sp + e sets every flag (00HC); flow.rs has no arm for it and reads the flags",
    },
];
