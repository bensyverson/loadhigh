//! `std.hw.gb.reg`'s registers as the toolchain knows them: each one's name,
//! address and access (rulings ▸ Sixty-ninth round 1; 05 ▸ The services,
//! hardware layer and `std` side by side). `std/reg.ldh` stays the
//! declaration people read; this table is what the checkers and the
//! backend read, and tests/it/registers.rs holds the two to the same names,
//! order and addresses.
//!
//! Access follows Pan Docs. LY alone is read-only. A register with only
//! some read-only bits (STAT's mode and coincidence bits, NR52's voice
//! flags) is read-write, since a program writes its other bits. The
//! write-only sound registers (NR13, NR23, NR33, NR31, NR41, which read
//! back $FF) and the write-only bits of NR11, NR14, NR21, NR24, NR34 and
//! NR44 are read-write too: the ruling gives no write-only access, and a
//! write to them is what a program does.

/// What a program may do with a register.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Access {
    /// Read and written as a byte.
    ReadWrite,
    /// Set by the hardware; a write is D-BUILTIN-READONLY.
    ReadOnly,
    /// Read as a byte; any write sets it to 0, whatever is written (DIV).
    WriteClears,
}

impl Access {
    /// Whether a program may write a register with this access.
    pub const fn writable(self) -> bool {
        !matches!(self, Access::ReadOnly)
    }
}

/// One I/O register: `reg.<name>` at `address`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Register {
    /// Its name in `std/reg.ldh`, as a program writes it after `reg.`.
    pub name: &'static str,
    /// Its address in the DMG's memory map.
    pub address: u16,
    pub access: Access,
}

const fn rw(name: &'static str, address: u16) -> Register {
    Register {
        name,
        address,
        access: Access::ReadWrite,
    }
}

/// Every register `std/reg.ldh` declares, in its order; an index here is
/// ldh-ir's `RegisterIx`.
pub const REGISTERS: [Register; 38] = [
    Register {
        name: "div",
        address: 0xFF04,
        access: Access::WriteClears,
    },
    rw("tima", 0xFF05),
    rw("tma", 0xFF06),
    rw("tac", 0xFF07),
    rw("iflag", 0xFF0F),
    rw("nr10", 0xFF10),
    rw("nr11", 0xFF11),
    rw("nr12", 0xFF12),
    rw("nr13", 0xFF13),
    rw("nr14", 0xFF14),
    rw("nr21", 0xFF16),
    rw("nr22", 0xFF17),
    rw("nr23", 0xFF18),
    rw("nr24", 0xFF19),
    rw("nr30", 0xFF1A),
    rw("nr31", 0xFF1B),
    rw("nr32", 0xFF1C),
    rw("nr33", 0xFF1D),
    rw("nr34", 0xFF1E),
    rw("nr41", 0xFF20),
    rw("nr42", 0xFF21),
    rw("nr43", 0xFF22),
    rw("nr44", 0xFF23),
    rw("nr50", 0xFF24),
    rw("nr51", 0xFF25),
    rw("nr52", 0xFF26),
    rw("lcdc", 0xFF40),
    rw("stat", 0xFF41),
    rw("scy", 0xFF42),
    rw("scx", 0xFF43),
    Register {
        name: "ly",
        address: 0xFF44,
        access: Access::ReadOnly,
    },
    rw("lyc", 0xFF45),
    rw("bgp", 0xFF47),
    rw("obp0", 0xFF48),
    rw("obp1", 0xFF49),
    rw("wy", 0xFF4A),
    rw("wx", 0xFF4B),
    rw("ie", 0xFFFF),
];

/// The index in [`REGISTERS`] of the register named `name` (`ly`, not
/// `reg.ly`), if `std/reg.ldh` declares one.
pub fn find(name: &str) -> Option<usize> {
    REGISTERS.iter().position(|r| r.name == name)
}

/// The index in [`REGISTERS`] of the register a std member's qualified
/// name (`reg.ly`) names, if it is one.
pub fn qualified(name: &str) -> Option<usize> {
    let member = name
        .strip_prefix(crate::Module::Reg.name())?
        .strip_prefix('.')?;
    find(member)
}
