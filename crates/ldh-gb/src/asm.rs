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
    pub fn section(&mut self, file: &str, line: u32, owner: &str, kind: &str) {
        let base = format!("{file}:{line}:{owner}");
        let mut name = base.clone();
        let mut n = 1;
        while !self.names.insert(name.clone()) {
            n += 1;
            name = format!("{base}#{n}");
        }
        let _ = writeln!(self.text, "\nSECTION \"{name}\", {kind}");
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
