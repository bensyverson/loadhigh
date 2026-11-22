//! `ldh budget`'s WRAM contributors (question 768 (b); 06 ▸ Budgets): the
//! LIR's memory symbols, each with its bytes, from `Program::memory`, a
//! pool's slots taken together, and hUGEDriver's section in a program
//! with a song. Every WRAM byte the backend links is one of these (lib.rs
//! ▸ memory lays out nothing else), so with the scene union's bytes as
//! linked and the state's alignment gaps they sum to the `.map`'s WRAM
//! figure.

use std::collections::HashMap;

use ldh_ir::lir::{Program, Symbol};

use crate::WRAMX;

/// One WRAM contributor: a memory symbol, or a pool's slots.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WramSymbol {
    /// The symbol's label (`wVar_lives`, `wQueue`), or `pool NAME`.
    pub name: String,
    pub bytes: u32,
    /// Whether it lies in the scene union, overlaid with the other
    /// scenes' fields and slots.
    pub in_union: bool,
    /// A pool's slots; None for a single symbol.
    pub slots: Option<u32>,
}

/// A program's WRAM by memory symbol.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct WramSymbols {
    /// Every contributor, largest first, then by name.
    pub symbols: Vec<WramSymbol>,
    /// The scene union's bytes as linked: each of its sections (one on
    /// each side of WRAMX) as long as its longest arm.
    pub union: u32,
    /// The gaps between the state's symbols, which its sections hold.
    pub alignment: u32,
    /// The scene whose arm is the longest, whose fields and slots set the
    /// union's size (question 802 (c)); the first such in declaration
    /// order on a tie, and None for a union of no bytes.
    pub longest: Option<String>,
}

impl WramSymbols {
    /// The WRAM the program links: every symbol outside the union, the
    /// union and the alignment.
    pub fn total(&self) -> u32 {
        let outside: u32 = self
            .symbols
            .iter()
            .filter(|s| !s.in_union)
            .map(|s| s.bytes)
            .sum();
        outside + self.union + self.alignment
    }
}

/// Program `p`'s WRAM contributors, laid out as lib.rs ▸ memory links
/// them.
pub fn wram_symbols(p: &Program) -> WramSymbols {
    let m = &p.memory;
    let union_end = m.union_start + m.union_len;
    let in_union = |s: &Symbol| s.address >= m.union_start && s.address < union_end;
    let low = |s: &Symbol| s.address < WRAMX;
    let end = |s: &Symbol| u32::from(s.address) + u32::from(s.bytes);

    // The state's sections run from their first symbol to their last's
    // end, gaps included.
    let mut alignment = 0;
    for side in [true, false] {
        let fixed: Vec<&Symbol> = m
            .symbols
            .iter()
            .filter(|s| s.address < m.union_start && low(s) == side)
            .collect();
        if let (Some(first), Some(last)) = (fixed.first(), fixed.last()) {
            let held: u32 = fixed.iter().map(|s| u32::from(s.bytes)).sum();
            alignment += end(last) - u32::from(first.address) - held;
        }
    }
    let mut union = 0;
    for (side, start) in [(true, m.union_start), (false, m.union_start.max(WRAMX))] {
        let longest = m
            .symbols
            .iter()
            .filter(|s| in_union(s) && low(s) == side)
            .map(|s| end(s) - u32::from(start))
            .max();
        union += longest.unwrap_or(0);
    }

    let kind_names: Vec<&str> = p.kinds.iter().map(|k| k.name.as_str()).collect();
    // Each pool's slot labels, as ldh-lower's memory.rs names them.
    let mut pool_of: HashMap<String, &str> = HashMap::new();
    for g in &p.groups {
        let Some(pool) = g.pool.as_deref() else {
            continue;
        };
        for i in 0..g.slots.len() {
            let label = format!("wSlot_{}_{}", kind_names[g.kind], g.first_index + i);
            pool_of.insert(label, pool);
        }
    }
    let mut symbols: Vec<WramSymbol> = Vec::new();
    for s in &m.symbols {
        let Some(pool) = pool_of.get(&s.name) else {
            symbols.push(WramSymbol {
                name: s.name.clone(),
                bytes: u32::from(s.bytes),
                in_union: in_union(s),
                slots: None,
            });
            continue;
        };
        let name = format!("pool {pool}");
        match symbols.iter_mut().find(|w| w.name == name) {
            Some(w) => {
                w.bytes += u32::from(s.bytes);
                w.slots = w.slots.map(|n| n + 1);
            }
            None => symbols.push(WramSymbol {
                name,
                bytes: u32::from(s.bytes),
                in_union: in_union(s),
                slots: Some(1),
            }),
        }
    }
    // hUGEDriver's own section, linked beside the layout only with a song
    // (hugedriver.rs).
    if !p.songs.is_empty() {
        symbols.push(WramSymbol {
            name: "hUGEDriver".to_owned(),
            bytes: crate::hugedriver::WRAM_BYTES,
            in_union: false,
            slots: None,
        });
    }
    symbols.sort_by(|a, b| b.bytes.cmp(&a.bytes).then_with(|| a.name.cmp(&b.name)));
    // A scene's arm is the union bytes its change clears (ldh-lower
    // memory.rs ▸ arm_len), the longest the union's length.
    let longest = p
        .scenes
        .iter()
        .filter(|s| s.clear_len > 0)
        .fold(None::<&ldh_ir::lir::Scene>, |best, s| match best {
            Some(b) if b.clear_len >= s.clear_len => Some(b),
            _ => Some(s),
        })
        .map(|s| s.name.clone());
    WramSymbols {
        symbols,
        union,
        alignment,
        longest,
    }
}
