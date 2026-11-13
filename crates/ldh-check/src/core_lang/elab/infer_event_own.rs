//! Step 1's relays whose value has a type of its own (rulings ▸
//! Sixty-eighth round 2; infer_events.rs drives the steps): a relay's value
//! that reads a binder but whose type does not come from it (`table[a]`,
//! `if a > 0 { w } else { w }`, a typed local written from the binder)
//! types its position in step 1, as an outside typed `emit` does, and its
//! literals (`if a > 0 { 1 } else { 300 }`) count in step 3 with the rest
//! (review rv57 F1). A binder not typed yet reads Unknown, which poisons
//! whatever reads it, so in step 1 such a value is not typed at all. Its
//! handler is elaborated again with every untyped binder read as one type,
//! then as another: a value typed alike both times, or passing literals
//! both times, has that of its own; one that changes with the binder
//! (`a`, `a + 1`, `[a, a]`) is typed by it and waits for step 2.

use std::collections::HashMap;

use ldh_ir::ast::Type;
use ldh_tables::Scalar;

use super::Elab;
use super::infer_event_types::{Cap, Rank};
use super::infer_event_units::Unit;

/// The two types an untyped binder is read as: two integer widths, so a
/// value typed by its binder's width is told from one typed by its own.
const PROBES: [Scalar; 2] = [Scalar::U8, Scalar::U16];

impl Elab<'_, '_> {
    /// What each `emit` in the handlers `relaying` passes when its binders'
    /// types are the two of [`PROBES`] in turn, by the `emit`'s rank: per
    /// position, the type both runs gave, or the literals both passed, or
    /// nothing. Each handler runs twice more, so step 1 stays linear.
    pub(super) fn own_relay_values(&mut self, relaying: &[Unit]) -> HashMap<Rank, Vec<Cap>> {
        let mut own = HashMap::new();
        if relaying.is_empty() {
            return own;
        }
        let Some(inf) = self.inferring.as_mut() else {
            return own;
        };
        let kept = std::mem::take(&mut inf.captured);
        let mut runs: Vec<HashMap<Rank, Vec<Cap>>> = Vec::new();
        for s in PROBES {
            if let Some(inf) = self.inferring.as_mut() {
                inf.assumed = Some(Type::Scalar(s));
            }
            for &u in relaying {
                self.quiet_unit(u);
            }
            let Some(inf) = self.inferring.as_mut() else {
                return own;
            };
            runs.push(
                std::mem::take(&mut inf.captured)
                    .into_iter()
                    .map(|(rank, _, caps)| (rank, caps))
                    .collect(),
            );
        }
        if let Some(inf) = self.inferring.as_mut() {
            inf.assumed = None;
            inf.captured = kept;
        }
        let [first, second] = &runs[..] else {
            return own;
        };
        for (rank, a) in first {
            let Some(b) = second.get(rank) else { continue };
            let caps = a.iter().zip(b).map(|(a, b)| alike(a, b)).collect();
            own.insert(*rank, caps);
        }
        own
    }
}

/// What one position passes whatever its binders' types, from what it
/// passed under the two of [`PROBES`]: the same type, or the same literals,
/// else nothing.
fn alike(a: &Cap, b: &Cap) -> Cap {
    match (a, b) {
        (Cap::Typed(x), Cap::Typed(y)) if x == y => Cap::Typed(x.clone()),
        (Cap::Literals(x), Cap::Literals(y)) if x == y => Cap::Literals(x.clone()),
        _ => Cap::Nothing,
    }
}
