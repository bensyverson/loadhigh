//! What an instruction reads, writes and costs, looked up in the table
//! (table.rs), and the two summaries the register tracker asks of it.

use super::table::{Cost, Loc, MemRef, lookup};
use super::{Cond, Ind, Insn, Mnemonic, Operand, R8, R16};

/// A set of registers: `A`, `B`, `C`, `D`, `E`, `H`, `L` and `SP`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Default, Debug)]
pub struct RegSet(u16);

impl RegSet {
    pub const NONE: RegSet = RegSet(0);
    pub const SP: RegSet = RegSet(1 << 7);

    pub fn of(r: R8) -> RegSet {
        RegSet(1 << r as u16)
    }

    pub fn contains(self, r: R8) -> bool {
        self.0 & (1 << r as u16) != 0
    }

    pub fn has_sp(self) -> bool {
        self.0 & Self::SP.0 != 0
    }

    pub fn union(self, o: RegSet) -> RegSet {
        RegSet(self.0 | o.0)
    }

    pub fn is_empty(self) -> bool {
        self.0 == 0
    }

    /// The registers of `self` not in `o`.
    pub fn minus(self, o: RegSet) -> RegSet {
        RegSet(self.0 & !o.0)
    }

    /// Whether `self` and `o` share a register.
    pub fn meets(self, o: RegSet) -> bool {
        self.0 & o.0 != 0
    }
}

/// A set of flags: `Z`, `N`, `H`, `C`.
#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub struct Flags(pub u8);

impl Flags {
    pub const NONE: Flags = Flags(0);
    pub const Z: Flags = Flags(1);
    pub const N: Flags = Flags(2);
    pub const H: Flags = Flags(4);
    pub const C: Flags = Flags(8);
    pub const ALL: Flags = Flags(15);

    pub fn union(self, o: Flags) -> Flags {
        Flags(self.0 | o.0)
    }

    pub fn is_empty(self) -> bool {
        self.0 == 0
    }
}

/// What an instruction does to one flag.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum FlagEffect {
    /// Untouched.
    Keep,
    /// Set from the result.
    Result,
    /// Cleared.
    Zero,
    /// Set.
    One,
}

/// The kind of place a load or store reaches. Where it is in that place is
/// in the instruction's operand.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum MemClass {
    /// Through `HL` (`[hl]`, `[hl+]`, `[hl-]`).
    Hl,
    Bc,
    De,
    /// `$FF00 + c`.
    IoC,
    /// A 16-bit address.
    Abs,
    /// `ldh`'s 8-bit offset into `$FF00`.
    High,
    Stack,
}

/// Where control may go after an instruction.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Flow {
    /// To the next instruction only.
    Next,
    /// `jp`/`jr`, always.
    Jump,
    /// `jp cc`/`jr cc`: the target or the next instruction.
    CondJump,
    Call,
    CondCall,
    Return,
    CondReturn,
    /// `rst`.
    Reset,
    /// `jp hl`.
    JumpHl,
}

impl Flow {
    /// Whether control may go elsewhere than the next line: what
    /// flow.rs's `branches` calls a branch.
    pub fn branches(self) -> bool {
        self != Flow::Next
    }

    /// Whether the next instruction can never follow this one directly.
    pub fn ends_line(self) -> bool {
        matches!(self, Flow::Jump | Flow::Return | Flow::JumpHl)
    }
}

/// How an instruction meets a register or the flags further on.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Use {
    /// Reads it (or may: control leaves the line here).
    Reads,
    /// Overwrites it whole without reading it.
    Kills,
    /// Neither.
    Passes,
}

/// What one instruction does, from the table.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Effects {
    pub reads: RegSet,
    pub writes: RegSet,
    /// The flags it reads (a condition's flag included).
    pub flags_read: Flags,
    /// What it does to `Z`, `N`, `H`, `C`, in that order.
    pub flags: [FlagEffect; 4],
    pub mem_read: Option<MemClass>,
    pub mem_write: Option<MemClass>,
    pub flow: Flow,
    pub cost: Cost,
}

impl Effects {
    /// The effects of `insn`; None when no row of the table has its
    /// operand form.
    pub fn of(insn: &Insn) -> Option<Effects> {
        let (row, ops) = lookup(insn)?;
        Some(Effects {
            reads: regs(row.reads, &ops),
            writes: regs(row.writes, &ops),
            flags_read: row.flags_read.union(cond_flag(&ops)),
            flags: row.flags,
            mem_read: mem(row.mem_read, insn, &ops),
            mem_write: mem(row.mem_write, insn, &ops),
            flow: row.flow,
            cost: row.cost,
        })
    }

    /// The flags it sets, clears or computes.
    pub fn flags_written(&self) -> Flags {
        self.flags
            .iter()
            .zip([Flags::Z, Flags::N, Flags::H, Flags::C])
            .filter(|(e, _)| **e != FlagEffect::Keep)
            .fold(Flags::NONE, |a, (_, f)| a.union(f))
    }

    /// How the instruction meets `A`: a branch reads it (control leaves);
    /// otherwise reading decides before writing.
    pub fn a_use(&self) -> Use {
        if self.flow.branches() || self.reads.contains(R8::A) {
            Use::Reads
        } else if self.writes.contains(R8::A) {
            Use::Kills
        } else {
            Use::Passes
        }
    }

    /// How the instruction meets the flags, taken whole: only one that
    /// sets every flag without reading any kills them.
    pub fn f_use(&self) -> Use {
        if self.flow.branches() || !self.flags_read.is_empty() {
            Use::Reads
        } else if self.flags_written() == Flags::ALL {
            Use::Kills
        } else {
            Use::Passes
        }
    }
}

impl Insn {
    /// What it does, from the table; None for a form the table lacks.
    pub fn effects(&self) -> Option<Effects> {
        Effects::of(self)
    }
}

/// The operand `n` of a canonical operand list.
fn operand<'a>(ops: &[Option<&'a Operand>; 2], n: usize) -> Option<&'a Operand> {
    ops[n]
}

fn pair(a: R8, b: R8) -> RegSet {
    RegSet::of(a).union(RegSet::of(b))
}

/// The registers a value operand names.
fn value(o: Option<&Operand>) -> RegSet {
    match o {
        Some(Operand::R8(r)) => RegSet::of(*r),
        Some(Operand::R16(R16::Bc)) => pair(R8::B, R8::C),
        Some(Operand::R16(R16::De)) => pair(R8::D, R8::E),
        Some(Operand::R16(R16::Hl)) => pair(R8::H, R8::L),
        Some(Operand::R16(R16::Sp)) | Some(Operand::SpPlus(_)) => RegSet::SP,
        // `push af` and `pop af` move `A`; the flags are the table's.
        Some(Operand::R16(R16::Af)) => RegSet::of(R8::A),
        _ => RegSet::NONE,
    }
}

/// The registers an indirect operand holds its address in.
fn address(o: Option<&Operand>) -> RegSet {
    match o {
        Some(Operand::Ind(Ind::Hl | Ind::HlInc | Ind::HlDec)) => pair(R8::H, R8::L),
        Some(Operand::Ind(Ind::Bc)) => pair(R8::B, R8::C),
        Some(Operand::Ind(Ind::De)) => pair(R8::D, R8::E),
        Some(Operand::Ind(Ind::C)) => RegSet::of(R8::C),
        _ => RegSet::NONE,
    }
}

fn regs(locs: &[Loc], ops: &[Option<&Operand>; 2]) -> RegSet {
    locs.iter().fold(RegSet::NONE, |s, l| {
        s.union(match l {
            Loc::A => RegSet::of(R8::A),
            Loc::Sp => RegSet::SP,
            Loc::Hl => pair(R8::H, R8::L),
            Loc::Op0 => value(operand(ops, 0)),
            Loc::Op1 => value(operand(ops, 1)),
            Loc::Addr0 => address(operand(ops, 0)),
            Loc::Addr1 => address(operand(ops, 1)),
        })
    })
}

/// The flag a condition operand reads.
fn cond_flag(ops: &[Option<&Operand>; 2]) -> Flags {
    match ops[0] {
        Some(Operand::Cond(Cond::Z | Cond::Nz)) => Flags::Z,
        Some(Operand::Cond(Cond::C | Cond::Nc)) => Flags::C,
        _ => Flags::NONE,
    }
}

fn mem(r: MemRef, insn: &Insn, ops: &[Option<&Operand>; 2]) -> Option<MemClass> {
    let named = |o: Option<&Operand>| match o {
        Some(Operand::Ind(Ind::Hl | Ind::HlInc | Ind::HlDec)) => Some(MemClass::Hl),
        Some(Operand::Ind(Ind::Bc)) => Some(MemClass::Bc),
        Some(Operand::Ind(Ind::De)) => Some(MemClass::De),
        Some(Operand::Ind(Ind::C)) => Some(MemClass::IoC),
        Some(Operand::Mem(_)) if insn.op == Mnemonic::Ldh => Some(MemClass::High),
        Some(Operand::Mem(_)) => Some(MemClass::Abs),
        _ => None,
    };
    match r {
        MemRef::None => None,
        MemRef::Op0 => named(ops[0]),
        MemRef::Op1 => named(ops[1]),
        MemRef::Stack => Some(MemClass::Stack),
    }
}
