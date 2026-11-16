//! The walk over the bodies a start reaches, each once per walk.

use super::Reach;

impl Reach<'_, '_> {
    /// Walks the bodies reachable from `starts`, depth first in order of
    /// first reach, each once per `visits.begin()`, entering only those
    /// `enter` accepts, calling `visit` on each as it is entered: a body's
    /// own nodes come before what it reaches, as a start runs them. An
    /// explicit stack, so a long chain costs heap, not stack.
    pub fn walk(
        &self,
        visits: &mut Visits,
        starts: &[usize],
        enter: impl Fn(usize) -> bool,
        mut visit: impl FnMut(usize),
    ) {
        for &start in starts {
            if !enter(start) || !visits.first(start) {
                continue;
            }
            visit(start);
            let mut stack = vec![(start, 0)];
            while let Some(&mut (b, ref mut next)) = stack.last_mut() {
                let Some(&j) = self.bodies[b].edges.get(*next) else {
                    stack.pop();
                    continue;
                };
                *next += 1;
                if enter(j) && visits.first(j) {
                    visit(j);
                    stack.push((j, 0));
                }
            }
        }
    }

    /// A fresh set of visited bodies for [`Reach::walk`].
    pub fn visits(&self) -> Visits {
        Visits {
            mark: vec![0; self.bodies.len()],
            epoch: 0,
        }
    }
}

/// The bodies one walk has entered, cleared in constant time by
/// [`Visits::begin`].
pub(crate) struct Visits {
    mark: Vec<u32>,
    epoch: u32,
}

impl Visits {
    /// Starts a new walk: no body is visited.
    pub fn begin(&mut self) {
        self.epoch += 1;
    }

    /// Marks body `b` visited, and says whether it was not yet.
    fn first(&mut self, b: usize) -> bool {
        let first = self.mark[b] != self.epoch;
        self.mark[b] = self.epoch;
        first
    }
}
