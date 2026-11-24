//! The walk every start shares in decl_calls.rs and start_tasks.rs: each
//! call a start reaches is found once, by the first start in source order
//! that reaches it, and each body is entered once for the whole program.

use std::collections::HashSet;

use ldh_syntax::ast::Node;

use super::Call;
use crate::start_walk::{Body, Found, Reach, Root, Visits};

/// The starts' walk over the program's bodies, shared by every start in
/// source order, so that each call is found once, by the first start that
/// reaches it, and each body entered once for the whole program (review
/// rv252 F4: a walk per start re-entered every body a chain of record
/// defaults reaches, and reported each call once per start, `n²/2`).
pub(super) struct StartCalls<'a> {
    /// Each body's own [`Call`]s.
    own: Vec<Vec<Found<'a, Call>>>,
    /// Whether each body reaches any.
    any: Vec<Option<()>>,
    /// The bodies an earlier start entered: each reaches only calls
    /// already found, since a walk enters everything it can reach.
    visits: Visits,
    /// The calls already found.
    seen: HashSet<Call>,
}

impl<'a> StartCalls<'a> {
    pub(super) fn new(reach: &Reach<'_, 'a>, own: Vec<Vec<Found<'a, Call>>>) -> Self {
        let any = reach.reachable_max(|i| (!own[i].is_empty()).then_some(()));
        let mut visits = reach.visits();
        visits.begin();
        StartCalls {
            own,
            any,
            visits,
            seen: HashSet::new(),
        }
    }
}

/// A call in a record's or payload's default that a start reaches:
/// the range of the root through which it runs, the call's key, and the
/// default's index with the call's node.
pub(super) type Reached<'a> = ((usize, usize), Call, (usize, Node<'a>));

/// Each call `calls` picked that `roots` reach and no earlier start
/// reached, once each, in the order the roots reach them. The walk enters
/// no body an earlier start entered, so all the starts together enter
/// each body once.
pub(super) fn reached<'a>(
    reach: &Reach<'_, 'a>,
    calls: &mut StartCalls<'a>,
    roots: Vec<Root<'a>>,
) -> Vec<Reached<'a>> {
    let StartCalls {
        own,
        any,
        visits,
        seen,
    } = calls;
    let mut found = Vec::new();
    for root in roots {
        reach.walk(
            visits,
            &root.reached,
            |b| any[b].is_some(),
            |b| {
                for f in &own[b] {
                    let Body::Default(i) = f.body else { continue };
                    if seen.insert(f.key) {
                        found.push((root.root, f.key, (i, f.node)));
                    }
                }
            },
        );
    }
    found
}
