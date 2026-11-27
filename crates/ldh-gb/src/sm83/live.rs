//! Whether `A` or the flags are read before they are overwritten, looking
//! ahead through a section's items: what the tracker's rewrites ask before
//! they drop the instruction that sets one.

use super::blocks::{Kind, kind};
use super::table::{FLOW_DIVERGENCES, Which};
use super::{Effects, Insn, Item, Use};

/// Whether `name` is an LIR block's label (lib.rs ▸ label): no row reads
/// `A` or a flag it has not set itself, so neither is live where a block
/// begins.
fn block(name: &str) -> bool {
    name.strip_prefix('S')
        .and_then(|r| r.split_once("_B"))
        .is_some_and(|(s, b)| {
            !s.is_empty()
                && !b.is_empty()
                && s.bytes().all(|c| c.is_ascii_digit())
                && b.bytes().all(|c| c.is_ascii_digit())
        })
}

/// How `insn` meets `A` (`a`) or the flags. Where the table knows an
/// instruction does not read what the first, hand-written reading (flow.rs)
/// assumed it reads, that reading stands: it keeps the output of the
/// register tracker as it was (leaf dMGUoZ), and an instruction the table
/// lacks counts as a read.
fn use_of(insn: &Insn, a: bool) -> Use {
    let which = if a { Which::AUse } else { Which::FUse };
    if FLOW_DIVERGENCES
        .iter()
        .any(|d| d.which == which && (d.applies)(insn))
    {
        return Use::Reads;
    }
    match Effects::of(insn) {
        Some(e) if a => e.a_use(),
        Some(e) => e.f_use(),
        None => Use::Reads,
    }
}

/// How `items` from the start meet `A` (`a`) or the flags: the first
/// instruction that reads or kills it decides. Where a block begins,
/// neither is live; any other label, a branch other than a jump to a
/// block, the end of the code or anything not understood counts as a
/// read.
pub fn live(items: &[Item], a: bool) -> bool {
    for item in items {
        match kind(item) {
            Kind::Quiet => {}
            Kind::Label(name) => return !block(name),
            Kind::Other => return true,
            Kind::Insn(insn) => {
                if let Some(to) = insn.jump_target()
                    && block(&to.0)
                {
                    if insn.y.is_none() {
                        return false;
                    }
                    if !a {
                        return true;
                    }
                    continue;
                }
                match use_of(insn, a) {
                    Use::Reads => return true,
                    Use::Kills => return false,
                    Use::Passes => {}
                }
            }
        }
    }
    true
}
