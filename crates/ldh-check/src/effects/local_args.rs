//! The by-value arguments of a call: each one that names a place beyond
//! the body's locals, for ruling 38's exclusivity (by_value.rs). A
//! by-value argument is not copied, so the callee must not write it.

use ldh_syntax::NodeKind;
use ldh_syntax::ast::{Arg, Node};

use super::Walker;
use crate::arg_binding::param_for;
use crate::effects::calls::Call;
use crate::effects::facts::Target;
use crate::effects::storage::Storage;

/// A by-value argument naming `target`, at `arg`, of the call at index
/// `call` of the body's calls.
pub(crate) struct Passed<'a> {
    pub call: usize,
    pub arg: Node<'a>,
    pub target: Target,
}

impl<'a> Walker<'_, 'a> {
    /// Records the by-value arguments of call `c` (at `index`) to a
    /// declared callee: not `&`, not to an `inout` parameter, and not an
    /// actor reference, which is an identity the callee may write.
    pub(super) fn by_value_args(&mut self, c: &Call<'a>, index: usize) {
        let Some(sig) = self.program.symbols.callable(c.name) else {
            return;
        };
        let args = c
            .node
            .child(NodeKind::Args)
            .into_iter()
            .flat_map(|a| a.children().filter_map(Arg::cast))
            .collect::<Vec<_>>();
        for (i, &a) in args.iter().enumerate() {
            let Some((_, param)) = param_for(&sig.params, &args, i) else {
                continue;
            };
            if a.is_ref() || param.marked || param.ty.is_actor_ref() {
                continue;
            }
            let Some(e) = a.value().map(|v| v.syntax()) else {
                continue;
            };
            let Some(r) = self.receiver(e) else {
                continue;
            };
            let (all, _) = self.scope.typed_path(r.res.as_ref(), r.base, &r.steps);
            if let Some(Storage::Target(t)) = all.last()
                && !matches!(t, Target::Param(_) | Target::Device(_))
            {
                self.out.passed.push(Passed {
                    call: index,
                    arg: e,
                    target: t.clone(),
                });
            }
        }
    }
}
