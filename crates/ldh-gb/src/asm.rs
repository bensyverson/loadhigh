//! The assembly text being written: lines, unique local labels, and
//! sections named for their source (06 ▸ Stages 5), each name unique.

use std::collections::HashSet;
use std::fmt::Write as _;

#[derive(Default)]
pub struct Asm {
    pub text: String,
    names: HashSet<String>,
    /// F1's loop counts: one static byte each, placed in HRAM at the end.
    pub counters: Vec<String>,
    /// K2's constant records, each kept once, placed in one ROM page at
    /// the end (lib.rs ▸ code).
    pub data: Vec<Vec<u8>>,
    /// Each pool's slot-address table (slots.rs), kept once, in a ROM
    /// section of its own: it is read with a 16-bit add, so it needs
    /// neither the page alignment nor the one-page limit of `data`.
    pub slot_tables: Vec<Vec<u8>>,
    /// Whether, and how, the program is banked (banks.rs).
    pub bank: crate::banks::Mode,
    /// The banked layout's movable sections, by name.
    pub units: Vec<(String, crate::banks::Unit)>,
    /// The pointers an `Ind` through which may cross a page
    /// ([`ldh_ir::lir::Program::crossing`]).
    pub crossing: std::collections::BTreeSet<u16>,
    /// Whether each script op and terminator is preceded by an `; @op` or
    /// `; @term` comment naming it ([`crate::emit_marked`]).
    pub marks: bool,
    next_label: usize,
}

impl Asm {
    /// One instruction or directive, indented.
    pub fn op(&mut self, s: impl AsRef<str>) {
        let _ = writeln!(self.text, "\t{}", s.as_ref());
    }

    /// A label at column 0.
    pub fn label(&mut self, l: impl AsRef<str>) {
        let _ = writeln!(self.text, "{}:", l.as_ref());
    }

    pub fn comment(&mut self, s: impl AsRef<str>) {
        let _ = writeln!(self.text, "; {}", s.as_ref());
    }

    /// A fresh global label, unique in the file: `.L_<n>` names would
    /// scope to the nearest global label, which a block's label resets.
    pub fn fresh(&mut self) -> String {
        self.next_label += 1;
        format!("L_{}", self.next_label)
    }

    /// A section named `file:line:owner`, with `#n` added where the name
    /// was taken (two owners on one line). `kind` is what follows the name:
    /// `ROM0`, `WRAM0[$C000]`.
    pub fn section(&mut self, file: &str, line: u32, owner: &str, kind: &str) -> String {
        let base = format!("{file}:{line}:{owner}");
        let mut name = base.clone();
        let mut n = 1;
        while !self.names.insert(name.clone()) {
            n += 1;
            name = format!("{base}#{n}");
        }
        let _ = writeln!(self.text, "\nSECTION \"{name}\", {kind}");
        name
    }

    /// A section holding movable unit `unit`, which a banked layout
    /// places (banks.rs); in an unbanked one, just a section.
    pub fn unit_section(
        &mut self,
        (file, line, owner): (&str, u32, &str),
        kind: &str,
        unit: crate::banks::Unit,
    ) {
        let name = self.section(file, line, owner, kind);
        if self.bank.banked() {
            self.units.push((name, unit));
        }
    }

    /// A section of a `SECTION UNION`, whose name is shared by design.
    pub fn union_section(&mut self, file: &str, line: u32, owner: &str, kind: &str) {
        let _ = writeln!(
            self.text,
            "\nSECTION UNION \"{file}:{line}:{owner}\", {kind}"
        );
    }
}

/// `$XXXX`.
pub fn hex(v: u16) -> String {
    format!("${v:04X}")
}
