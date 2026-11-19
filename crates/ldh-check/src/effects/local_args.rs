//! The arguments of a call that name a place beyond the body's locals, for
//! exclusivity against the callee's writes (by_value.rs): a by-value
//! argument, which is not copied (ruling 38), and an `inout` one, which the
//! callee writes through its parameter (03 ▸ Parameters ▸ Exclusivity).
//! An argument bound to an `inout` parameter without `&` is kept apart:
//! D-INOUT-UNMARKED's fix would lend it (by_value.rs ▸ lent_overlaps).

use ldh_syntax::NodeKind;
use ldh_syntax::ast::{Arg, Node};

use super::Walker;
use crate::arg_binding::param_for;
use crate::effects::calls::Call;
use crate::effects::facts::{Device, Target};
use crate::effects::storage::Storage;

/// An argument naming `target`, at `arg`, of the call at index `call` of
/// the body's calls.
pub(crate) struct Passed<'a> {
    pub call: usize,
    pub arg: Node<'a>,
    pub target: Target,
    /// Passed with `&` to an `inout` parameter: it may not overlap what
    /// the callee reads either, if the callee writes through it.
    pub lent: bool,
    /// The callee's parameter it binds.
    pub param: &'a str,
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
                    if let Some(p) = beyond(index, p.0, to, param.name) {
                        self.out.passed.push(Passed { lent: true, ..p });
                    }
                }
                continue;
            }
            if !param.marked && param.ty.is_actor_ref() {
                continue;
            }
            let Some(e) = a.value().map(|v| v.syntax()) else {
                continue;
            };
            let Some(to) = self.value_storage(e) else {
                continue;
            };
            let Some(p) = beyond(index, e, to, param.name) else {
                continue;
            };
            // Unmarked for an `inout` parameter, the argument is
            // D-INOUT-UNMARKED, and only `&` would lend it.
            if param.marked {
                self.out.unmarked.push(p);
            } else {
                self.out.passed.push(p);
            }
        }
    }

    /// Where the place value `e` names lands; None for a value that names
    /// no place.
    fn value_storage(&self, e: Node<'a>) -> Option<Storage> {
        let r = self.receiver(e)?;
        let (all, _) = self.scope.typed_path(r.res.as_ref(), r.base, &r.steps);
        all.last().cloned()
    }
}

/// Argument `arg` of call `call`, bound to the callee's parameter `param`
/// and landing at `to`, where that is a place beyond the body: not a
/// local, not the body's own `inout` parameter (its caller passed that
/// place), not the language's state other than `camera`, the one device
/// that is a value place, passed and written as a `var` is (review rv147
/// F1: `shift(camera)` with `shift` writing it checked clean, and the
/// interpreter's copy and the ROM's address disagreed).
fn beyond<'a>(call: usize, arg: Node<'a>, to: Storage, param: &'a str) -> Option<Passed<'a>> {
    let place = |t: &Target| match t {
        Target::Param(_) => false,
        Target::Device(d) => *d == Device::Camera,
        _ => true,
    };
    match to {
        Storage::Target(t) if place(&t) => Some(Passed {
            call,
            arg,
            target: t,
            lent: false,
            param,
        }),
        _ => None,
    }
}
