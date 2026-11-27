//! A `jp` to a label of its own section within reach is a `jr`: two
//! bytes for three, one M-cycle less taken or not. A section's distances
//! do not depend on where the bank plan places it; another section's do,
//! so a jump out of the section stays `jp`.
//!
//! Every `jp` starts as it is, and each sweep relaxes every one in reach
//! at the sizes the last sweep left, until a sweep relaxes none. Sizes
//! only shrink, so a distance only shrinks and a `jr` once in reach stays
//! in reach, whatever else the same sweep relaxes.

use super::{Offsets, build, guarded, in_reach};
use crate::sm83::{Insn, Item, Mnemonic};

pub(super) fn run(mut items: Vec<Item>) -> Vec<Item> {
    let code = build(&items);
    let guard = guarded(&code, items.len());
    let mut open: Vec<(usize, usize)> = (0..items.len())
        .filter(|&i| {
            matches!(
                &items[i],
                Item::Insn(Insn {
                    op: Mnemonic::Jp,
                    ..
                })
            ) && !guard[i]
        })
        .filter_map(|i| Some((i, code.target(i)?)))
        .collect();
    loop {
        let offsets = Offsets::of(&items);
        let before = open.len();
        open.retain(|&(i, t)| {
            if !offsets.jr_offset(i, t, 3).is_some_and(in_reach) {
                return true;
            }
            if let Item::Insn(insn) = &mut items[i] {
                insn.op = Mnemonic::Jr;
            }
            false
        });
        if open.len() == before {
            return items;
        }
    }
}
