//! What each name of one `fn`'s body may hold of its text parameters, kept
//! as the fills between names are added: a fill a callee's `inout`
//! parameter makes is known only once the callee's own flow is (review
//! rv133 F1), so fills arrive after the body is walked.

use std::collections::{HashMap, HashSet};

use super::scopes::Name;

/// The text parameters each name may hold, and the fills that spread
/// them: each name is revisited only when what it holds grows.
pub(super) struct Flow {
    holds: HashMap<Name, HashSet<usize>>,
    /// Each fill: the name filled and the names its value reads.
    fills: Vec<(Name, Vec<Name>)>,
    /// The fills that read each name.
    readers: HashMap<Name, Vec<usize>>,
}

impl Flow {
    /// A flow in which each name of `holds` holds what it gives.
    pub fn new(holds: HashMap<Name, HashSet<usize>>) -> Self {
        Flow {
            holds,
            fills: Vec::new(),
            readers: HashMap::new(),
        }
    }

    /// Fills `target` from the names `from`, from here on: it holds what
    /// they hold now and whatever they come to hold.
    pub fn fill(&mut self, target: Name, from: Vec<Name>) {
        let k = self.fills.len();
        let mut gained: HashSet<usize> = HashSet::new();
        for &r in &from {
            self.readers.entry(r).or_default().push(k);
            gained.extend(self.holds.get(&r).into_iter().flatten().copied());
        }
        self.fills.push((target, from));
        if self.grow(target, &gained) {
            self.spread(target);
        }
    }

    /// The parameters any of `names` may hold.
    pub fn held(&self, names: &[Name]) -> HashSet<usize> {
        names
            .iter()
            .filter_map(|n| self.holds.get(n))
            .flatten()
            .copied()
            .collect()
    }

    /// The parameters `name` may hold.
    pub fn holds(&self, name: Name) -> impl Iterator<Item = usize> + '_ {
        self.holds.get(&name).into_iter().flatten().copied()
    }

    /// Adds `more` to what `target` holds; whether it grew.
    fn grow(&mut self, target: Name, more: &HashSet<usize>) -> bool {
        let into = self.holds.entry(target).or_default();
        let before = into.len();
        into.extend(more.iter().copied());
        into.len() > before
    }

    /// Spreads what `name` holds, grown, to the names filled from it, and
    /// on until none grows.
    fn spread(&mut self, name: Name) {
        let mut todo = vec![name];
        while let Some(name) = todo.pop() {
            let Some(from) = self.holds.get(&name).cloned() else {
                continue;
            };
            let readers = self.readers.get(&name).cloned().unwrap_or_default();
            for k in readers {
                let target = self.fills[k].0;
                if self.grow(target, &from) {
                    todo.push(target);
                }
            }
        }
    }
}
