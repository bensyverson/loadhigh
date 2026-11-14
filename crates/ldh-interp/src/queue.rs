//! The write queue's visible lane as far as the record's `display` needs it
//! (04 §7 ▸ Commit groups; 06 ▸ Trace format ▸ `display`): each tick's
//! entries close as one group behind a header H, and one drain of B per
//! tick applies them, stopping before an item that does not fit; a stop
//! that leaves a group with an entry applied and one pending is a tear.
//! An entry is charged `length + E`: a `text` its glyphs, a `settile` one
//! byte. The `double` lane, flips, page splits and the shaping function
//! 04 §7 shares with the ROM are not built: no frozen trace has a `double`
//! map, and every frozen trace's queue drains within its tick.

use ldh_target::WriteBudget;

/// The visible lane: the groups waiting, the open tick's entries, and the
/// tears so far.
#[derive(Clone, Debug, Default)]
pub struct Queue {
    /// Closed groups, oldest first: each one's items still to apply, and
    /// how many of its items were applied.
    groups: Vec<(Vec<u32>, u32)>,
    /// This tick's entries' lengths.
    open: Vec<u32>,
    pub tear: u32,
}

impl Queue {
    /// An entry of `length` bytes in this tick's group.
    pub fn entry(&mut self, length: u32) {
        self.open.push(length);
    }

    /// Phase 6's end: the tick's group closes and one drain runs.
    pub fn drain(&mut self, b: &WriteBudget) {
        if !self.open.is_empty() {
            let mut items = vec![b.group_header];
            items.extend(self.open.drain(..).map(|l| l + b.entry));
            self.groups.push((items, 0));
        }
        let mut budget = b.budget;
        while let Some((items, applied)) = self.groups.first_mut() {
            while let Some(&first) = items.first() {
                if first > budget {
                    break;
                }
                budget -= first;
                items.remove(0);
                *applied += 1;
            }
            if !items.is_empty() {
                // The header and at least one entry applied.
                if *applied > 1 {
                    self.tear += 1;
                }
                return;
            }
            self.groups.remove(0);
        }
    }

    /// The visible lane's backlog: the charges still queued.
    pub fn backlog(&self) -> u32 {
        self.groups.iter().flat_map(|(items, _)| items).sum()
    }
}
