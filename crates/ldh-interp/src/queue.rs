//! The write queue's visible lane as far as the record's `display` needs it
//! (04 §7 ▸ Commit groups; 06 ▸ Trace format ▸ `display`). Each write is
//! shaped into entries by the function the ROM shares (ldh-target's
//! `WriteBudget::shape`: split at a page, charged `length + E`); a tick's
//! entries close as one group behind a header H, and one drain of B per
//! tick applies them, stopping before an item that does not fit. A stop
//! that leaves a group with an entry applied and one pending is a tear,
//! an error outside `allow tear`. A scene start's implicit cut applies
//! everything queued, unbudgeted (04 §7 ▸ Scene start).
//!
//! Not built: the `double` lane, its flips and twins (no construct of the
//! typed AST queues a flip: open question 450), so `pending`, `shown` and
//! `backlog.double` stay 0; a full queue's blocked append, which needs the
//! compiler's lane capacities; `allow tear { }` as a block.

use std::collections::VecDeque;

use ldh_target::{Write, WriteBudget};

use crate::error::DebugCheck;

/// A closed group: its items' charges still to apply, how many were
/// applied, and whether it is opted in to tearing.
#[derive(Clone, Debug)]
struct Group {
    items: VecDeque<u32>,
    applied: u32,
    allow_tear: bool,
}

/// The visible lane: the groups waiting, the open tick's entries' charges,
/// and the tears so far.
#[derive(Clone, Debug, Default)]
pub struct Queue {
    groups: VecDeque<Group>,
    open: Vec<ldh_target::Entry>,
    /// Whether a write of the open tick was opted in to tearing.
    open_tear: bool,
    pub tear: u32,
}

impl Queue {
    /// A write in this tick's group, as the entries the shared function
    /// shapes it into; `allow_tear` opts the group in (the header has one
    /// flag, so a write opted in opts in its whole group: open question
    /// 451). An entry charged more than B could never drain.
    pub fn write(&mut self, b: &WriteBudget, w: Write, allow_tear: bool) -> Result<(), DebugCheck> {
        self.open_tear |= allow_tear;
        for e in b.shape(w) {
            let charge = b.charge(e);
            if charge > b.budget {
                return Err(DebugCheck::WriteOverBudget { charge });
            }
            self.open.push(e);
        }
        Ok(())
    }

    /// Phase 6's end: the tick's group closes and one drain of B runs. A
    /// stop inside a group not opted in is a tear the ROM does not allow.
    pub fn drain(&mut self, b: &WriteBudget) -> Result<(), DebugCheck> {
        self.close(b);
        let mut budget = b.budget;
        while let Some(g) = self.groups.front_mut() {
            while let Some(&first) = g.items.front() {
                if first > budget {
                    break;
                }
                budget -= first;
                g.items.pop_front();
                g.applied += 1;
            }
            if !g.items.is_empty() {
                // The header and at least one entry applied; a group not
                // yet started, or only its header, is lag, not a tear.
                if g.applied > 1 {
                    self.tear += 1;
                    if !g.allow_tear {
                        return Err(DebugCheck::UnallowedTear);
                    }
                }
                return Ok(());
            }
            self.groups.pop_front();
        }
        Ok(())
    }

    /// The display-off drain of a scene start's implicit cut: the tick's
    /// group closes and everything queued is applied, unbudgeted, so the
    /// backlog empties and nothing tears (04 §7 ▸ Scene start; 05 ▸ Cuts).
    pub fn flush(&mut self) {
        self.open.clear();
        self.open_tear = false;
        self.groups.clear();
    }

    fn close(&mut self, b: &WriteBudget) {
        let allow_tear = std::mem::take(&mut self.open_tear);
        if self.open.is_empty() {
            return;
        }
        let items = b.group(&self.open).into();
        self.open.clear();
        self.groups.push_back(Group {
            items,
            applied: 0,
            allow_tear,
        });
    }

    /// The visible lane's backlog: the charges still queued.
    pub fn backlog(&self) -> u32 {
        self.groups.iter().flat_map(|g| &g.items).sum()
    }
}
