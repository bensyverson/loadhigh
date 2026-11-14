//! The write queue's visible lane as far as the record's `display` needs it
//! (04 §7 ▸ Commit groups; 06 ▸ Trace format ▸ `display`). Each write is
//! shaped into entries by the function the ROM shares (ldh-target's
//! `WriteBudget::shape`: split at a page, charged `length + E`); a tick's
//! entries close as one group behind a header H, and one drain of B per
//! tick applies them, stopping before an item that does not fit. A stop
//! that leaves a group with an entry applied and one pending is a tear,
//! an error outside `allow tear`. A scene start's implicit cut applies
//! everything queued, unbudgeted (04 §7 ▸ Scene start); a `seamless`
//! scene's first tick is one group behind its map draw, which drains over
//! as many ticks as it takes and never tears (04 §7 ▸ Tile data under
//! `seamless` ▸ The order).
//!
//! Not built: the `double` lane, its flips and twins (no construct of the
//! typed AST queues a flip: open question 450), so `pending`, `shown` and
//! `backlog.double` stay 0; a full queue's blocked append, which needs the
//! compiler's lane capacities; `allow tear { }` as a block.

use std::collections::VecDeque;

use ldh_target::{Write, WriteBudget};

use crate::error::DebugCheck;

/// A closed group: its items' charges still to apply, how many were
/// applied, and what a drain that stops inside it counts.
#[derive(Clone, Debug)]
struct Group {
    items: VecDeque<u32>,
    applied: u32,
    tearing: Tearing,
}

/// What a drain stopping inside a group, with its header and an entry
/// applied, counts.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Tearing {
    /// A tear, a debug error (04 §7 ▸ A group over B).
    #[default]
    Refused,
    /// A tear, counted: the group is opted in by `allow tear`.
    Allowed,
    /// Nothing: a `seamless` scene's first tick, map draw and all, drains
    /// over as many ticks as it takes, counting no tear, allowed or not.
    Exempt,
}

/// The visible lane: the groups waiting, the open tick's entries' charges,
/// and the tears so far.
#[derive(Clone, Debug, Default)]
pub struct Queue {
    groups: VecDeque<Group>,
    open: Vec<ldh_target::Entry>,
    /// What the open tick's group will count when a drain stops in it.
    open_tearing: Tearing,
    pub tear: u32,
}

impl Queue {
    /// A write in this tick's group, as the entries the shared function
    /// shapes it into; `allow_tear` opts the group in (the header has one
    /// flag, so a write opted in opts in its whole group: open question
    /// 451).
    pub fn write(&mut self, b: &WriteBudget, w: Write, allow_tear: bool) {
        if allow_tear && self.open_tearing == Tearing::Refused {
            self.open_tearing = Tearing::Allowed;
        }
        self.open.extend(b.shape(w));
    }

    /// A `seamless` scene's map draw, queued whole as the start of its
    /// first tick's group, ahead of that tick's own writes, and that group
    /// exempt from tearing (04 §7 ▸ Tile data under `seamless` ▸ The
    /// order). Called between the `goto`'s tick's drain and the new
    /// scene's first tick, so the open group is empty.
    pub fn seamless_draw(&mut self, b: &WriteBudget, draw: &[Write]) {
        self.open_tearing = Tearing::Exempt;
        for &w in draw {
            self.open.extend(b.shape(w));
        }
    }

    /// Phase 6's end: the tick's group closes and one drain of B runs. A
    /// stop inside a group not opted in is a tear the ROM does not allow,
    /// and an entry charged more than B, which no drain could apply, is an
    /// error here, where the tick is drained against B, and not in a tick
    /// a scene start flushes (question 453 (b)).
    pub fn drain(&mut self, b: &WriteBudget) -> Result<(), DebugCheck> {
        self.close(b)?;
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
                    match g.tearing {
                        Tearing::Refused => {
                            self.tear += 1;
                            return Err(DebugCheck::UnallowedTear);
                        }
                        Tearing::Allowed => self.tear += 1,
                        Tearing::Exempt => {}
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
        self.open_tearing = Tearing::Refused;
        self.groups.clear();
    }

    fn close(&mut self, b: &WriteBudget) -> Result<(), DebugCheck> {
        let tearing = std::mem::take(&mut self.open_tearing);
        if let Some(charge) = self
            .open
            .iter()
            .map(|&e| b.charge(e))
            .find(|&c| c > b.budget)
        {
            return Err(DebugCheck::WriteOverBudget { charge });
        }
        if self.open.is_empty() {
            return Ok(());
        }
        let items = b.group(&self.open).into();
        self.open.clear();
        self.groups.push_back(Group {
            items,
            applied: 0,
            tearing,
        });
        Ok(())
    }

    /// What the queue is charged now: the closed groups' items still
    /// waiting and the open tick's entries, its header not counted.
    pub fn charged(&self, b: &WriteBudget) -> u32 {
        self.backlog() + self.open.iter().map(|&e| b.charge(e)).sum::<u32>()
    }

    /// Whether a `seamless` scene's map draw has not all landed: its
    /// group, exempt from tearing, is still open or waiting.
    pub fn drawing(&self) -> bool {
        self.open_tearing == Tearing::Exempt
            || self.groups.iter().any(|g| g.tearing == Tearing::Exempt)
    }

    /// The visible lane's backlog: the charges still queued.
    pub fn backlog(&self) -> u32 {
        self.groups.iter().flat_map(|g| &g.items).sum()
    }
}
