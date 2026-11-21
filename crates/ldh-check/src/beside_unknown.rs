//! A D-FN-IMPURE the effect pass gives for a write it cannot place
//! (effects/callables.rs ▸ fn_impure, 08's second wording) whose place is
//! an undeclared name is that name's D-UNKNOWN-NAME alone (08 ▸ Style
//! guide 3; review rv210 F6): `nope = x` in a fn is one mistake, and once
//! the name is declared the write is judged as its declaration says.

use std::collections::HashSet;

use ldh_diag::{Code, Diagnostic};

/// Drops each D-FN-IMPURE of `walk` (the CST passes') that starts where a
/// D-UNKNOWN-NAME of `walk` or of `elab` does: the written place's base,
/// which heads it. A D-FN-IMPURE of a named place or of a call starts at
/// a declared name, so only the unplaced wording goes. Linear.
pub(crate) fn impure_writes(walk: &mut Vec<Diagnostic>, elab: &[&[Diagnostic]]) {
    if !walk.iter().any(|d| d.code == Code::FnImpure) {
        return;
    }
    let unknown: HashSet<(&str, usize)> = walk
        .iter()
        .chain(elab.iter().flat_map(|ds| ds.iter()))
        .filter(|d| d.code == Code::UnknownName)
        .map(|d| (d.primary.file.as_str(), d.primary.start))
        .collect();
    if unknown.is_empty() {
        return;
    }
    let dropped: Vec<bool> = walk
        .iter()
        .map(|d| {
            d.code == Code::FnImpure
                && unknown.contains(&(d.primary.file.as_str(), d.primary.start))
        })
        .collect();
    let mut i = 0;
    walk.retain(|_| {
        i += 1;
        !dropped[i - 1]
    });
}
