//! The refusal of a placement that runs past WRAM, with the figures that
//! say why ([`LowerError::Overrun`]): the region that did not fit and its
//! bytes, what is left where it would go, each half's use and the largest
//! symbols placed before it. Placement is one bump pointer that keeps a
//! section on one side of $D000 (06 ▸ Memory layout), so a region is
//! refused when the bytes from where it would start to the stack's are
//! too few, whatever the other half holds.

use ldh_ir::lir::Symbol;
use ldh_target::Profile;

use crate::LowerError;
use crate::error::{WramHalf, WramOverrun};

/// How many of the largest symbols the refusal lists.
const LARGEST: usize = 4;

/// A placement that did not fit.
pub(crate) struct Failed<'a> {
    /// The refusal's subject: "a program whose state and write queue
    /// overrun WRAM".
    pub what: &'a str,
    /// The region that did not fit: "write queue".
    pub region: &'a str,
    pub need: u32,
    /// Where the region would start, after its half's alignment.
    pub start: u32,
    /// Where the placements before it end.
    pub end: u32,
    /// What has been placed so far.
    pub symbols: &'a [Symbol],
    /// The `.ldh` place it is for, or empty.
    pub at: String,
}

/// The refusal for `f` on `profile`'s WRAM.
pub(crate) fn error(f: Failed<'_>, profile: &Profile) -> LowerError {
    let wram = profile.wram;
    let from = u32::from(wram.start());
    let half = from + u32::from(wram.len()) / 2;
    let stack = u32::from(profile.stack_bytes);
    let top = u32::from(wram.end()) + 1;
    let limit = top.saturating_sub(stack);
    let halves = vec![
        WramHalf {
            name: "WRAM0",
            from,
            size: half - from,
            used: used_in(f.symbols, from, half),
        },
        WramHalf {
            name: "WRAMX",
            from: half,
            size: limit.saturating_sub(half),
            used: used_in(f.symbols, half, limit),
        },
    ];
    let mut largest: Vec<(String, u32)> = f
        .symbols
        .iter()
        .map(|s| (s.name.clone(), u32::from(s.bytes)))
        .collect();
    largest.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    largest.truncate(LARGEST);
    LowerError::Overrun(Box::new(WramOverrun {
        what: f.what.to_owned(),
        at: f.at,
        region: f.region.to_owned(),
        need: f.need,
        start: f.start,
        end: f.end,
        available: limit.saturating_sub(f.start),
        capacity: limit - from,
        stack,
        halves,
        largest,
    }))
}

/// The bytes of `from..to` that `symbols` cover, a byte once where two
/// overlap (the scene union's arms lie on one another).
fn used_in(symbols: &[Symbol], from: u32, to: u32) -> u32 {
    let mut spans: Vec<(u32, u32)> = symbols
        .iter()
        .map(|s| {
            (
                u32::from(s.address),
                u32::from(s.address) + u32::from(s.bytes),
            )
        })
        .filter(|&(a, b)| b > from && a < to)
        .map(|(a, b)| (a.max(from), b.min(to)))
        .collect();
    spans.sort_unstable();
    let (mut total, mut reach) = (0, from);
    for (a, b) in spans {
        total += b.saturating_sub(a.max(reach));
        reach = reach.max(b);
    }
    total
}

/// `n` with a comma between thousands.
fn thousands(n: u32) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

impl WramOverrun {
    /// The refusal in words: what overran, the figures, and the way out.
    pub fn message(&self) -> String {
        let place = if self.at.is_empty() {
            String::new()
        } else {
            format!("{}: ", self.at)
        };
        let halves: Vec<String> = self
            .halves
            .iter()
            .map(|h| {
                format!(
                    "{} ${:04X}: {} of {} bytes used",
                    h.name,
                    h.from,
                    thousands(h.used),
                    thousands(h.size)
                )
            })
            .collect();
        let largest: Vec<String> = self
            .largest
            .iter()
            .map(|(name, bytes)| format!("{name} {}", thousands(*bytes)))
            .collect();
        format!(
            "{place}{}: the {} needs {} bytes in one piece, kept on one side of $D000, after the \
             placements that end at ${:04X}, and {} are left there (WRAM's {} bytes less the \
             stack's {} leave {}); {}; the largest are {}; free room by shrinking the largest \
             (a `ram` map is a byte a cell, a pool a slot a member, a `var` array a byte an \
             item); `ldh budget --wram` lists them",
            self.what,
            self.region,
            thousands(self.need),
            self.end,
            thousands(self.available),
            thousands(self.capacity + self.stack),
            thousands(self.stack),
            thousands(self.capacity),
            halves.join("; "),
            largest.join(", "),
        )
    }
}
