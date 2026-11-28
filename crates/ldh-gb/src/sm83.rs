//! The SM83 instruction as data (project/2026-11-27-typed-backend-design.md
//! ▸ The end state): a mnemonic and typed operands, parsed from the emitted
//! text and printed back to it unchanged.
//!
//! Three layers. This file holds the types and their text form; `parse`
//! reads a line into them; `table` is the instruction set written once,
//! each mnemonic and operand form with its reads, writes and cost, which
//! `effects` looks up. A line that does not read back to itself (an
//! unknown mnemonic, odd spacing, a macro) stays [`Item::Opaque`], so no
//! text is ever lost or changed by a round trip.

use std::fmt;

mod blocks;
mod dataflow;
mod effects;
mod live;
mod parse;
mod table;
mod temps;

pub use blocks::{Block, Code, Edge, Entry, Kind, ends_line, kind};
pub use dataflow::{Analysis, Direction, NoFixpoint, Solution, order, solve};
pub use effects::{Effects, FlagEffect, Flags, Flow, MemClass, RegSet, Use};
pub use live::{Liveness, live};
pub use parse::{parse_line, parse_text, print_text};
pub use table::{Cost, Divergence, FLOW_DIVERGENCES, Which};
pub use temps::{
    ALL_TEMPS, Exits as TempExits, TempLiveness, deletable_dead_stores, temp_byte, temp_store,
    without_dead_stores,
};

/// An 8-bit register.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum R8 {
    A,
    B,
    C,
    D,
    E,
    H,
    L,
}

impl R8 {
    pub const ALL: [R8; 7] = [R8::A, R8::B, R8::C, R8::D, R8::E, R8::H, R8::L];

    pub fn name(self) -> &'static str {
        ["a", "b", "c", "d", "e", "h", "l"][self as usize]
    }
}

/// A 16-bit register or pair.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum R16 {
    Bc,
    De,
    Hl,
    Sp,
    Af,
}

impl R16 {
    pub fn name(self) -> &'static str {
        ["bc", "de", "hl", "sp", "af"][self as usize]
    }
}

/// A branch condition.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Cond {
    Nz,
    Z,
    Nc,
    C,
}

impl Cond {
    pub fn name(self) -> &'static str {
        ["nz", "z", "nc", "c"][self as usize]
    }
}

/// An address held in registers: `[hl]`, `[hl+]`, `[hl-]`, `[bc]`, `[de]`
/// and `[c]` (the high page, in `ldh`).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Ind {
    Hl,
    HlInc,
    HlDec,
    Bc,
    De,
    C,
}

impl Ind {
    pub fn name(self) -> &'static str {
        ["[hl]", "[hl+]", "[hl-]", "[bc]", "[de]", "[c]"][self as usize]
    }
}

/// An expression as the source wrote it: a number, a symbol, `LOW(x)`,
/// `HIGH(x)`, `BANK(x)`, `x + 3`.
#[derive(Clone, PartialEq, Eq, Debug, Hash)]
pub struct Expr(pub String);

impl Expr {
    /// The value, when it is a plain decimal or `$hex` number.
    pub fn literal(&self) -> Option<i64> {
        let s = self.0.as_str();
        match s.strip_prefix('$') {
            Some(h) => i64::from_str_radix(h, 16).ok(),
            None => s.parse().ok(),
        }
    }
}

/// A place a pass may remember the contents of: no interrupt handler
/// writes it and reading it has no effect.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Plain<'a> {
    /// A temporary or the wide scratch (`hT0 + n`, `hWide + n`), by its
    /// name as written.
    Hram(&'a str),
    /// Work RAM at a constant address.
    Abs(u16),
}

impl Expr {
    /// The plain place this names, if it names one.
    pub fn plain(&self) -> Option<Plain<'_>> {
        let s = self.0.as_str();
        if let Some(n) = s
            .strip_prefix("hT0 + ")
            .or_else(|| s.strip_prefix("hWide + "))
        {
            return n
                .bytes()
                .all(|b| b.is_ascii_digit())
                .then_some(Plain::Hram(s));
        }
        let h = s.strip_prefix('$').filter(|h| h.len() == 4)?;
        let a = u16::from_str_radix(h, 16).ok()?;
        (0xC000..0xE000).contains(&a).then_some(Plain::Abs(a))
    }
}

/// An operand.
#[derive(Clone, PartialEq, Eq, Debug, Hash)]
pub enum Operand {
    R8(R8),
    R16(R16),
    Cond(Cond),
    /// An immediate, or a jump's or call's target, as written.
    Imm(Expr),
    /// A target relative to the instruction's own address: `@`, `@+3`,
    /// `@-2`, the offset as written.
    Here(i32),
    Ind(Ind),
    /// `[expr]`: a byte at an address.
    Mem(Expr),
    /// `sp + expr`, the offset of `ld hl, sp + e`.
    SpPlus(Expr),
}

impl fmt::Display for Operand {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Operand::R8(r) => f.write_str(r.name()),
            Operand::R16(r) => f.write_str(r.name()),
            Operand::Cond(c) => f.write_str(c.name()),
            Operand::Imm(e) => f.write_str(&e.0),
            Operand::Here(0) => f.write_str("@"),
            Operand::Here(n) => write!(f, "@{n:+}"),
            Operand::Ind(i) => f.write_str(i.name()),
            Operand::Mem(e) => write!(f, "[{}]", e.0),
            Operand::SpPlus(e) => write!(f, "sp + {}", e.0),
        }
    }
}

macro_rules! mnemonics {
    ($($v:ident = $s:literal),* $(,)?) => {
        /// An SM83 mnemonic.
        #[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
        pub enum Mnemonic { $($v),* }

        impl Mnemonic {
            pub const ALL: &'static [Mnemonic] = &[$(Mnemonic::$v),*];

            pub fn name(self) -> &'static str {
                match self { $(Mnemonic::$v => $s),* }
            }

            pub fn from_name(s: &str) -> Option<Mnemonic> {
                match s { $($s => Some(Mnemonic::$v),)* _ => None }
            }
        }
    };
}

mnemonics! {
    Ld = "ld", Ldh = "ldh", Push = "push", Pop = "pop",
    Add = "add", Adc = "adc", Sub = "sub", Sbc = "sbc",
    And = "and", Or = "or", Xor = "xor", Cp = "cp",
    Inc = "inc", Dec = "dec",
    Rlca = "rlca", Rrca = "rrca", Rla = "rla", Rra = "rra",
    Rlc = "rlc", Rrc = "rrc", Rl = "rl", Rr = "rr",
    Sla = "sla", Sra = "sra", Swap = "swap", Srl = "srl",
    Bit = "bit", Res = "res", Set = "set",
    Jp = "jp", Jr = "jr", Call = "call", Ret = "ret", Reti = "reti", Rst = "rst",
    Nop = "nop", Halt = "halt", Stop = "stop", Di = "di", Ei = "ei",
    Daa = "daa", Cpl = "cpl", Scf = "scf", Ccf = "ccf",
}

/// An instruction: its mnemonic and up to two operands, as written (so
/// `add 5` and `add a, 5` are two spellings, each kept).
#[derive(Clone, PartialEq, Eq, Debug, Hash)]
pub struct Insn {
    pub op: Mnemonic,
    pub x: Option<Operand>,
    pub y: Option<Operand>,
}

impl Insn {
    pub fn op0(op: Mnemonic) -> Insn {
        Insn {
            op,
            x: None,
            y: None,
        }
    }

    pub fn op1(op: Mnemonic, x: Operand) -> Insn {
        Insn {
            op,
            x: Some(x),
            y: None,
        }
    }

    pub fn op2(op: Mnemonic, x: Operand, y: Operand) -> Insn {
        Insn {
            op,
            x: Some(x),
            y: Some(y),
        }
    }

    /// `ld dst, src` of registers.
    pub fn ld_r(dst: R8, src: R8) -> Insn {
        Insn::op2(Mnemonic::Ld, Operand::R8(dst), Operand::R8(src))
    }

    /// `op k`, an ALU operation on `A` with a number.
    pub fn alu_n(op: Mnemonic, k: impl fmt::Display) -> Insn {
        Insn::op1(op, Operand::Imm(Expr(k.to_string())))
    }
}

impl fmt::Display for Insn {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.op.name())?;
        match (&self.x, &self.y) {
            (Some(x), Some(y)) => write!(f, " {x}, {y}"),
            (Some(x), None) => write!(f, " {x}"),
            _ => Ok(()),
        }
    }
}

/// A data directive inside code: `db`, `dw` or `ds` and its values.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum DataKind {
    Db,
    Dw,
    Ds,
}

/// One line of emitted code.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Item {
    /// `name:` (local `.name:` too), or `name::` when exported.
    Label {
        name: String,
        exported: bool,
    },
    Insn(Insn),
    /// `db`/`dw`/`ds` and their values (none, for a bare `db`).
    Data(DataKind, Vec<Expr>),
    /// `ASSERT` and its condition and message, as written.
    Assert(String),
    /// A `SECTION` header, as written.
    Section(String),
    /// A `DEF` constant, as written.
    Define(String),
    /// A comment line, whole, with its indentation.
    Comment(String),
    Blank,
    /// Anything else, or a line that would not print back as it was
    /// written: kept verbatim.
    Opaque(String),
}

impl fmt::Display for Item {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Item::Label { name, exported } => {
                write!(f, "{name}:{}", if *exported { ":" } else { "" })
            }
            Item::Insn(i) => write!(f, "\t{i}"),
            Item::Data(kind, values) => {
                f.write_str(match kind {
                    DataKind::Db => "\tdb",
                    DataKind::Dw => "\tdw",
                    DataKind::Ds => "\tds",
                })?;
                for (n, v) in values.iter().enumerate() {
                    f.write_str(if n == 0 { " " } else { ", " })?;
                    f.write_str(&v.0)?;
                }
                Ok(())
            }
            Item::Assert(s) => write!(f, "\tASSERT {s}"),
            Item::Section(s) | Item::Define(s) | Item::Comment(s) | Item::Opaque(s) => {
                f.write_str(s)
            }
            Item::Blank => Ok(()),
        }
    }
}

impl Insn {
    /// The label a `jp`/`jr`/`call` names, when it names one (not `jp hl`,
    /// not an `@` target).
    pub fn target(&self) -> Option<&Expr> {
        if !matches!(self.op, Mnemonic::Jp | Mnemonic::Jr | Mnemonic::Call) {
            return None;
        }
        match (&self.x, &self.y) {
            (Some(Operand::Imm(e)), None) | (_, Some(Operand::Imm(e))) => Some(e),
            _ => None,
        }
    }
}
