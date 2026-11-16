//! The names of a `fn`'s body in scope, so each local is matched to the
//! binder that declares it, not to every binder of its name (review
//! rv130 F1).

use std::collections::HashMap;

/// A name of one `fn`'s body: a parameter by its index, a local after
/// them in the order its binder is met.
pub(super) type Name = usize;

/// The names of one `fn`'s body in scope, as a walk in source order meets
/// them: a binder is seen from the end of its `let` or `var`, from its
/// clause through the rest of the `if` or of the block a `guard` stands
/// in, or through the arm or `for` that binds it.
pub(super) struct Scopes<'a> {
    pub params: HashMap<&'a str, Name>,
    /// The open scopes, the innermost last: each one's end and its names.
    pub open: Vec<(usize, HashMap<&'a str, Name>)>,
    /// The binders seen once their statement ends: its end, the number of
    /// scopes open at it, and the binder's name and [`Name`]; the soonest
    /// to end last, so closing them pops only what ends (review rv133 F3).
    pub pending: Vec<(usize, usize, &'a str, Name)>,
    pub next: Name,
}

impl<'a> Scopes<'a> {
    /// Closes what ends before `start`: binders first, into the scope
    /// their statement stands in, then the scopes.
    pub fn advance(&mut self, start: usize) {
        while let Some(&(end, depth, name, id)) = self.pending.last()
            && end <= start
        {
            if let Some((_, names)) = depth.checked_sub(1).and_then(|d| self.open.get_mut(d)) {
                names.insert(name, id);
            }
            self.pending.pop();
        }
        while self.open.last().is_some_and(|(end, _)| *end <= start) {
            self.open.pop();
        }
    }

    /// The [`Name`] `name` is seen as here.
    pub fn lookup(&self, name: &str) -> Option<Name> {
        let local = self.open.iter().rev().find_map(|(_, s)| s.get(name));
        local.or_else(|| self.params.get(name)).copied()
    }

    /// A new binder: seen from here in the innermost scope, or, `after`
    /// its statement's end, in the scope that statement stands in.
    pub fn bind(&mut self, name: &'a str, after: Option<usize>) -> Name {
        let id = self.next;
        self.next += 1;
        match after {
            // Statements nest, and a walk in source order closes those
            // ended before it binds, so a new binder's statement ends no
            // later than any pending: it goes on top, past a search from
            // the top in case it does not.
            Some(end) => {
                let at = self.pending.len()
                    - self.pending.iter().rev().take_while(|p| p.0 < end).count();
                self.pending.insert(at, (end, self.open.len(), name, id));
            }
            None => {
                if let Some((_, names)) = self.open.last_mut() {
                    names.insert(name, id);
                }
            }
        }
        id
    }
}
