//! What each `fn` writes into its `inout` parameters, carried back to its
//! callers (review rv133 F1).

use std::collections::HashMap;

use super::scopes::Name;
use super::{Body, ShownParams};

impl ShownParams<'_> {
    /// Each pair `(o, q)` of `fn` `name`'s parameters such that `inout`
    /// parameter `o` may hold, when it returns, what `q` held when it was
    /// called (global_writes.rs).
    pub(crate) fn fills(&self, name: &str) -> &[(usize, usize)] {
        self.fills.get(name).map_or(&[], Vec::as_slice)
    }

    /// Whether any `fn` fills an `inout` parameter from another.
    pub(crate) fn writes_back(&self) -> bool {
        !self.fills.is_empty()
    }
}

/// Each `fn`'s fills, in a fixed order, for those with any.
pub(super) fn fills<'a>(
    bodies: &HashMap<&'a str, Body<'a>>,
) -> HashMap<&'a str, Vec<(usize, usize)>> {
    bodies
        .iter()
        .filter(|(_, b)| !b.fills.is_empty())
        .map(|(&name, b)| {
            let mut pairs: Vec<(usize, usize)> = b.fills.iter().copied().collect();
            pairs.sort_unstable();
            (name, pairs)
        })
        .collect()
}

impl Body<'_> {
    /// The pairs `(o, q)` of [`Body::fills`] its flow now gives that it
    /// did not before, added.
    pub(super) fn grown_fills(&mut self) -> Vec<(usize, usize)> {
        let mut out = Vec::new();
        for &o in &self.inouts {
            for q in self.flow.holds(o) {
                if q != o && self.fills.insert((o, q)) {
                    out.push((o, q));
                }
            }
        }
        out
    }
}

/// Carries what each `fn` writes into its `inout` parameters back to its
/// callers: at each call, the place passed to `inout` parameter `o` is
/// filled from the argument passed to `q` wherever the callee fills `o`
/// from `q`, so a caller that shows the place shows that argument. A
/// worklist over the pairs each `fn` gains, so each call is revisited only
/// when what its callee fills grows, and a chain of `fn`s passing an
/// `inout` on costs time in proportion to its length.
pub(super) fn fill_through_inouts(bodies: &mut HashMap<&str, Body<'_>>) {
    // Each call to a `fn`, by the `fn` it calls: its caller and its index
    // among the caller's calls.
    let mut sites: HashMap<&str, Vec<(&str, usize)>> = HashMap::new();
    let mut todo: Vec<(&str, usize, usize)> = Vec::new();
    for (&name, b) in bodies.iter() {
        for (k, c) in b.calls.iter().enumerate() {
            sites.entry(c.callee).or_default().push((name, k));
        }
        todo.extend(b.fills.iter().map(|&(o, q)| (name, o, q)));
    }
    while let Some((callee, o, q)) = todo.pop() {
        for &(caller, k) in sites.get(callee).into_iter().flatten() {
            let Some(b) = bodies.get_mut(caller) else {
                continue;
            };
            let call = &b.calls[k];
            let from: Vec<Name> = call
                .ins
                .iter()
                .filter(|(p, _)| *p == q)
                .flat_map(|(_, ns)| ns.iter().copied())
                .collect();
            if from.is_empty() {
                continue;
            }
            let targets: Vec<Name> = call
                .outs
                .iter()
                .filter(|(p, _)| *p == o)
                .map(|&(_, x)| x)
                .collect();
            for x in targets {
                b.flow.fill(x, from.clone());
            }
            todo.extend(b.grown_fills().into_iter().map(|(o, q)| (caller, o, q)));
        }
    }
}
