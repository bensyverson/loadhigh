//! The parameter defaults a call statement or a wait form leaves out
//! (`put(&out)`, `await t()`), which [`Defaults::left_out`] does not read:
//! the effect pass's starts (effects/starts.rs) and the template rules'
//! walk (template_walk.rs) share it.

use ldh_syntax::NodeKind;
use ldh_syntax::ast::{Arg, Node, Place};

use super::Defaults;
use crate::arg_binding::param_for;
use crate::program::{CheckedProgram, NodeKey, Resolution};
use crate::symbols::Def;

impl Defaults<'_> {
    /// The defaults call statement or wait form `n` in `file` leaves out,
    /// by index in [`Defaults::list`], when it calls the program's `fn`,
    /// `proc` or `task` by a bare name; empty for any other node.
    pub fn stated(&self, program: &CheckedProgram<'_>, file: usize, n: Node<'_>) -> Vec<usize> {
        if !matches!(n.kind(), NodeKind::CallStmt | NodeKind::WaitExpr) {
            return Vec::new();
        }
        let Some(place) = n.child(NodeKind::Place) else {
            return Vec::new();
        };
        let p = Place(place);
        let (Some(base), true) = (p.base(), p.segments().is_empty()) else {
            return Vec::new();
        };
        if !matches!(
            program.resolutions.get(&NodeKey::of(file, place)),
            Some(Resolution::Item(Def::Fn | Def::Proc | Def::Task))
        ) {
            return Vec::new();
        }
        let (Some(slots), Some(sig)) =
            (self.params(base.text), program.symbols.callable(base.text))
        else {
            return Vec::new();
        };
        let args: Vec<Arg<'_>> = n
            .child(NodeKind::Args)
            .into_iter()
            .flat_map(|a| a.children().filter_map(Arg::cast))
            .collect();
        let mut given = vec![false; sig.params.len()];
        for i in 0..args.len() {
            if let Some((q, _)) = param_for(&sig.params, &args, i) {
                given[q] = true;
            }
        }
        slots
            .iter()
            .zip(given)
            .filter(|(_, given)| !given)
            .filter_map(|(slot, _)| *slot)
            .collect()
    }
}
