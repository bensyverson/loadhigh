//! Whether a copy or an in-place sum that writes a value's leaves one at
//! a time may read a leaf it has already written (review rv148 F1:
//! deciding it by operand equality missed `pos` as `Saved` and `w.pos`
//! as `Base` in a `for` over the owner's own pool, the same bytes when
//! `w` is the running slot). Two operands may share a byte unless they
//! provably do not; the answer may be yes where the bytes never meet,
//! which costs a temporary, and is never no where they may.
//!
//! One case needs no temporary however the places lie: a whole place
//! read into a whole place of the same shape (`mover.cell = to`). Places
//! nest or are apart, so two of one size either coincide, where leaf i
//! reads only leaf i, or share no byte. Only a value that is a place
//! expression is one place: a construction's leaves are separate places
//! that may line up one leaf below the destination (`v = V(x: a, y: v.x)`
//! with `a` just before `v`; review rv151 F1), so the caller says which.

use ldh_ir::lir::Operand;

use crate::calls::shifted;

/// The address space an operand's offsets are counted in.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Space {
    /// A constant: no bytes.
    None,
    /// The expression temporaries (`hT0`…, then a spill area).
    Tmp,
    /// Absolute addresses.
    Abs,
    /// An actor's or scene's slot, from a base: the current one (`Base`),
    /// the saved owner's (`Saved`) or a hit's other actor's (`Other`).
    /// Two of them are one slot only when they share a kind, whose layout
    /// puts a field at one offset, so offsets compare across the three.
    Slot,
    /// A single kind's one slot in slot group `.0`, placed later.
    Single(usize),
    /// Through the pointer at `.0`, which may hold any place's address.
    Ind(u16),
}

fn place(o: &Operand) -> (Space, u32) {
    match *o {
        Operand::Imm { .. } => (Space::None, 0),
        Operand::Tmp { index, .. } => (Space::Tmp, u32::from(index)),
        Operand::Abs { address, .. } => (Space::Abs, u32::from(address)),
        Operand::Base { offset, .. }
        | Operand::Saved { offset, .. }
        | Operand::Other { offset, .. } => (Space::Slot, u32::from(offset)),
        Operand::Single { group, offset, .. } => (Space::Single(group), u32::from(offset)),
        Operand::Ind { ptr, offset, .. } => (Space::Ind(ptr), u32::from(offset)),
    }
}

/// Whether `a` and `b` may share a byte. `union_start` is where the slots
/// and scene records begin: an absolute place below it (a `var`, a frame,
/// the camera) is in none of them.
pub(crate) fn may_alias(a: &Operand, b: &Operand, union_start: u16) -> bool {
    let ((sa, at_a), (sb, at_b)) = (place(a), place(b));
    let overlap = || {
        let (na, nb) = (a.ty().bytes() as u32, b.ty().bytes() as u32);
        at_a < at_b + nb && at_b < at_a + na
    };
    let in_union = |at: u32, o: &Operand| at + o.ty().bytes() as u32 > u32::from(union_start);
    match (sa, sb) {
        (Space::None, _) | (_, Space::None) => false,
        (Space::Tmp, Space::Tmp) | (Space::Abs, Space::Abs) | (Space::Slot, Space::Slot) => {
            overlap()
        }
        (Space::Tmp, _) | (_, Space::Tmp) => false,
        (Space::Single(g), Space::Single(h)) => g == h && overlap(),
        // One pointer, one place; two may hold one address.
        (Space::Ind(p), Space::Ind(q)) => p != q || overlap(),
        (Space::Ind(_), _) | (_, Space::Ind(_)) => true,
        (Space::Abs, Space::Slot | Space::Single(_)) => in_union(at_a, a),
        (Space::Slot | Space::Single(_), Space::Abs) => in_union(at_b, b),
        // The running slot may be a single kind's.
        (Space::Slot, Space::Single(_)) | (Space::Single(_), Space::Slot) => true,
    }
}

/// Whether writing `dst`'s leaves in order, each from the same leaf of
/// `src`, may read a leaf of `src` after a write to its bytes: some
/// `src[i]` may share a byte with an earlier `dst[j]`, and the two are
/// not whole places of one shape. `src_is_place` says the value is one
/// place's leaves (a name or a field path, or a call's `ret` slot), not
/// a construction of several.
pub(crate) fn reads_written(
    dst: &[Operand],
    src: &[Operand],
    src_is_place: bool,
    union_start: u16,
) -> Vec<bool> {
    let whole = src_is_place && same_shape(dst, src);
    (0..src.len())
        .map(|i| {
            !whole
                && dst[..i.min(dst.len())]
                    .iter()
                    .any(|d| may_alias(d, &src[i], union_start))
        })
        .collect()
}

/// Whether `dst` and `src` are each one place's leaves, at the same
/// offsets from their first and of the same types.
fn same_shape(dst: &[Operand], src: &[Operand]) -> bool {
    let (Some(d0), Some(s0)) = (dst.first(), src.first()) else {
        return false;
    };
    let (space, at0) = place(d0);
    dst.len() == src.len()
        && dst.iter().zip(src).all(|(d, s)| {
            let (sp, at) = place(d);
            let Some(k) = at.checked_sub(at0).and_then(|k| u16::try_from(k).ok()) else {
                return false;
            };
            sp == space
                && d.ty() == s.ty()
                && shifted(d0, k, d.ty()).as_ref() == Some(d)
                && shifted(s0, k, s.ty()).as_ref() == Some(s)
        })
}
