//! A pool or a protocol as the set of its live actors (03 ▸ Protocols 3):
//! what `for`, `any` and `all` walk. A pool gives its live members in slot
//! order; a protocol every live actor of every conforming kind, kinds in
//! declaration order, single and pooled alike, slots in index order (the
//! walk's group order, model.rs).

use ldh_ir::ast::ProtocolId;

use crate::exec::Exec;
use crate::value::Val;

impl Exec<'_, '_> {
    /// The live members of walk group `g` not killed this tick, in slot
    /// order (04 §3 ▸ Kill during iteration: a member killed this tick reads
    /// as not alive, and every walk skips it).
    pub(crate) fn group_members(&self, g: usize) -> Vec<Val> {
        let w = &self.world;
        (0..w.groups[g].slots.len())
            .filter(|&s| {
                w.groups[g].slots[s]
                    .as_ref()
                    .is_some_and(|a| a.live && !a.killed)
            })
            .map(|s| Val::Actor(Some(w.reference(g, s))))
            .collect()
    }

    /// The live actors conforming to protocol `p`; every kind conforms to
    /// the root protocol `Actor`.
    pub(crate) fn conformers(&self, p: ProtocolId) -> Vec<Val> {
        let typed = self.model.typed;
        let root = typed.protocols[p.index()].name == "Actor";
        let conforms = |k: usize| root || typed.kinds[k].conforms.iter().any(|c| c.protocol == p);
        (0..self.model.groups.len())
            .filter(|&g| conforms(self.model.groups[g].kind))
            .flat_map(|g| self.group_members(g))
            .collect()
    }
}
