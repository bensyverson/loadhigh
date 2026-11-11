//! The arguments of a call that name a place beyond the body's locals, for
//! exclusivity against the callee's writes (by_value.rs): a by-value
//! argument, which is not copied (ruling 38), and an `inout` one, which the
//! callee writes through its parameter (03 ▸ Parameters ▸ Exclusivity).

use ldh_syntax::NodeKind;
use ldh_syntax::ast::{Arg, Node};

use super::Walker;
use crate::arg_binding::param_for;
use crate::effects::calls::Call;
use crate::effects::facts::Target;
use crate::effects::storage::Storage;

/// An argument naming `target`, at `arg`, of the call at index `call` of
/// the body's calls.
pub(crate) struct Passed<'a> {
    pub call: usize,
    pub arg: Node<'a>,
    pub target: Target,
}

impl<'a> Walker<'_, 'a> {
    /// Records the arguments of call `c` (at `index`) to a declared callee
    /// that name a place: each `&place`, and each by-value argument, which
    /// is neither `&`, nor to an `inout` parameter, nor an actor reference
    /// (an identity the callee may write).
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
            if a.is_ref() {
                if let Some(p) = a.place() {
                    let (to, _) = self.scope.place(p);
                    self.passed(index, p.0, to);
                }
                continue;
            }
            if param.marked || param.ty.is_actor_ref() {
                continue;
            }
            let Some(e) = a.value().map(|v| v.syntax()) else {
                continue;
            };
            let Some(r) = self.receiver(e) else {
                continue;
            };
            let (all, _) = self.scope.typed_path(r.res.as_ref(), r.base, &r.steps);
            if let Some(to) = all.last() {
                self.passed(index, e, to.clone());
            }
        }
    }

    /// Records argument `arg` of call `index`, landing at `to`, where that
    /// is a place beyond the body: not a local, not the body's own `inout`
    /// parameter (its caller passed that place), not the language's state.
    fn passed(&mut self, call: usize, arg: Node<'a>, to: Storage) {
        if let Storage::Target(t) = to
            && !matches!(t, Target::Param(_) | Target::Device(_))
        {
            self.out.passed.push(Passed {
                call,
                arg,
                target: t,
            });
        }
    }
}
