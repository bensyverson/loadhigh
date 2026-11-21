//! The share of the write budget a `say`, a `dialog` or a `menu` in the
//! box queues within in one tick (04 §7 ▸ Fonts in text ▸ Speed; question
//! 495), split from say.rs.

use ldh_ir::ast::{AssetId, Layer};
use ldh_target::{Write, WriteBudget};

use crate::error::{R, Unsupported};
use crate::exec::Exec;

/// A box row past the hardware map; the checker keeps a box's rows on it.
const VARIABLE_OUTSIDE: &str = "a message box row past the hardware map";

/// What a say may queue in one tick: B less the group header H and less
/// what the tick's group already holds, each entry charged `length + E`
/// as ldh-target's `shape` makes the entries, so a write crossing a page
/// of the map is two (04 §7: `max` draws "as fast as the write budget
/// allows"; question 495; leaf sxXUCw), so it never starves the tick's
/// writes queued before its step (04 §7 ▸ Speed). It tears no group that
/// starts on an empty queue; a backlog an earlier tick left (an
/// `allow tear { }` block's, which drains first) is not part of the open
/// group, so it is not subtracted, and the group can then tear, which
/// question 453 (a) counts (review rv120; rv120_probes.rs ▸
/// rv120_a_say_behind_a_backlog_does_not_tear). The scene's static W for writes queued after it is not
/// computed anywhere yet, so it is 0 here (question 517). A tick flushed
/// with the display off has no budget (04 §7 ▸ Scene start), so there the
/// share is unbounded (review rv97). A menu in the box draws within the
/// same share (question 546 (a), menu.rs).
pub(crate) struct Share {
    left: u32,
    /// Whether nothing bounds the share: the display-off flush lands this
    /// tick.
    free: bool,
    budget: WriteBudget,
    /// Whether nothing is queued in the tick's group yet, by this share
    /// or before it.
    whole: bool,
}

impl Share {
    pub(crate) fn new(x: &Exec<'_, '_>) -> Self {
        let b = x.model.profile().write_budget;
        if x.world.flushed() {
            return Share {
                left: u32::MAX,
                free: true,
                budget: b,
                whole: true,
            };
        }
        let queued = x.world.queue.open_charge();
        Share {
            left: b
                .budget
                .saturating_sub(b.group_header)
                .saturating_sub(queued),
            free: false,
            budget: b,
            whole: queued == 0,
        }
    }

    /// How many of `n` glyphs one write on `layer` from cell (`col`,
    /// `row`) may hold now: the most whose entries' charges fit.
    pub(crate) fn fits(
        &self,
        x: &Exec<'_, '_>,
        layer: Layer,
        (col, row): (i64, i64),
        n: usize,
    ) -> usize {
        let mut k = (self.left.saturating_sub(self.budget.entry) as usize).min(n);
        let Some(address) = x.cell_address(layer, col, row) else {
            // Outside the map: queue_text stops the write itself.
            return k;
        };
        // A page split adds an E, so k shrinks by at most E a split.
        while k > 0 && self.charge(address, k) > self.left {
            k -= 1;
        }
        k
    }

    /// What `n` glyphs from `address` are charged: each entry `shape`
    /// makes, `length + E`.
    fn charge(&self, address: u16, n: usize) -> u32 {
        let length = u16::try_from(n).unwrap_or(u16::MAX);
        let b = &self.budget;
        b.shape(Write { address, length })
            .into_iter()
            .map(|e| b.charge(e))
            .sum()
    }

    /// Whether nothing bounds the share, the display-off flush landing this
    /// tick, and with it nothing bounds the tick's work.
    pub(crate) fn free(&self) -> bool {
        self.free
    }

    /// What the share has left.
    pub(crate) fn left(&self) -> u32 {
        self.left
    }

    /// `n` of the share spent on writes queued apart (vartype.rs).
    pub(crate) fn spend(&mut self, n: u32) {
        if n > 0 {
            self.left = self.left.saturating_sub(n);
            self.whole = false;
        }
    }

    /// A box row of a variable font blanked: `n` cells of the blank tile,
    /// which no cell keeps (screen.rs).
    pub(crate) fn blank(
        &mut self,
        x: &mut Exec<'_, '_>,
        (col, row): (i64, i64),
        n: usize,
        at: &str,
    ) -> R<()> {
        let Some(address) = x.cell_address(Layer::Fixed, col, row) else {
            return Err(Unsupported::new(VARIABLE_OUTSIDE, at).into());
        };
        self.spend(self.charge(address, n));
        let length = u16::try_from(n).unwrap_or(u16::MAX);
        x.queue_write(Write { address, length }, None)
    }

    /// Whether nothing is queued in the tick's group yet: a write that
    /// does not fit even then never will.
    pub(crate) fn whole(&self) -> bool {
        self.whole
    }

    /// One write of `n` glyphs in the box's `font`, through the queue.
    pub(crate) fn write(
        &mut self,
        x: &mut Exec<'_, '_>,
        (col, row): (i64, i64),
        glyphs: &[char],
        font: Option<AssetId>,
        at: &str,
    ) -> R<()> {
        self.write_on(x, Layer::Fixed, (col, row), glyphs, font, at)
    }

    /// One write of `n` glyphs in `font` on `layer`, through the queue.
    pub(crate) fn write_on(
        &mut self,
        x: &mut Exec<'_, '_>,
        layer: Layer,
        (col, row): (i64, i64),
        glyphs: &[char],
        font: Option<AssetId>,
        at: &str,
    ) -> R<()> {
        let charge = match x.cell_address(layer, col, row) {
            Some(address) => self.charge(address, glyphs.len()),
            None => glyphs.len() as u32 + self.budget.entry,
        };
        self.left = self.left.saturating_sub(charge);
        self.whole = false;
        x.queue_text(Some(layer), col, row, glyphs, font, at)
    }
}
