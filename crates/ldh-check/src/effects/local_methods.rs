//! A method call on a value, `hist.push(x)` (03 ▸ ring), as a statement
//! or inside an expression: what it reads and writes of its receiver. A
//! method this cannot read on a value is a write it cannot place, which
//! still makes a fn impure. A member of a module is a call: of an embedded
//! std module (`platformer.State()`), with its facts; of one ldh-std does
//! not embed (`grid.step(…)`), whose facts are unknown.

use ldh_syntax::NodeKind;
use ldh_syntax::ast::{Node, Place, PlaceSeg};

use super::Walker;
use super::record::Via;
use crate::effects::calls::Callee;
use crate::effects::paths::Step;
use crate::effects::site::CallPos;
use crate::effects::storage::Storage;
use crate::program::Resolution;
use crate::ring_method::{RING_READS, RING_WRITES};
use crate::symbols::Def;
use crate::ty::Ty;

/// The ring writes that give a value (03 ▸ ring: `pop` gives the element,
/// or none): the ones that can stand inside an expression. `push` and
/// `clear` give none, so one there is no value (D-NO-RESULT's, not this
/// pass's; the checker does not type a method's result yet).
const RING_WRITES_WITH_RESULT: &[&str] = &["pop"];

/// A receiver path: its base, resolved, and its steps.
pub(super) struct Receiver<'s> {
    pub res: Option<Resolution>,
    pub base: &'s str,
    pub steps: Vec<Step<'s>>,
    indexed: bool,
}

impl<'a> Walker<'_, 'a> {
    /// Call statement `node`, `place(…)`, whose place has segments: a
    /// method of a value, or a module's member. Returns whether the place
    /// was a value's method.
    pub(super) fn method_stmt(&mut self, node: Node<'a>, p: Place<'a>) -> bool {
        let segs = p.segments();
        let (Some(base), Some((PlaceSeg::Field(m), recv))) = (p.base(), segs.split_last()) else {
            return false;
        };
        // The checker records what a call statement's base names where it
        // stands (ring_method.rs); failing that, the base is resolved in
        // the checker's order (scope.rs ▸ resolve).
        let r = Receiver {
            res: self
                .resolution(p.0)
                .cloned()
                .or_else(|| self.scope.resolve(base.text)),
            base: base.text,
            steps: recv.iter().map(step).collect(),
            indexed: recv.iter().any(|s| matches!(s, PlaceSeg::Index(_))),
        };
        let text = p.0.text();
        let text = text.rsplit_once('.').map_or(text, |(t, _)| t);
        if r.res.is_none() && self.scope.is_local(r.base) {
            // Bound in the body and also naming something else: which one
            // the base is here cannot be told. When the other is a value
            // too, a ring write is a write this cannot place; a ring read,
            // or a base that may be a module (a member call, whose facts
            // are unknown), is only incomplete.
            let other_is_value = self
                .program
                .symbols
                .def(r.base)
                .is_none_or(|d| is_value(Some(&Resolution::Item(d)), r.base));
            if other_is_value && !RING_READS.contains(&m.text) {
                self.unplaced(node, text);
            } else {
                self.incomplete();
            }
            return true;
        }
        if !is_value(r.res.as_ref(), r.base) {
            return false;
        }
        self.method(&r, m.text, node, text, None);
        true
    }

    /// Call `node` whose callee is field expression `callee`,
    /// `recv.method(…)`.
    pub(super) fn method_expr(&mut self, node: Node<'a>, callee: Node<'a>, pos: CallPos) {
        let (Some(recv), Some(m)) = (callee.children().next(), callee.words().next()) else {
            self.unplaced(node, callee.text());
            return;
        };
        // The receiver is evaluated as an expression: its reads are its own.
        self.queue(recv, CallPos::Inner, false);
        match self.receiver(recv) {
            Some(r) if r.res.is_none() && self.scope.is_local(r.base) => {
                self.ambiguous_method(&r, m.text, node, recv.text(), pos);
            }
            Some(r) if is_value(r.res.as_ref(), r.base) => {
                self.method(&r, m.text, node, recv.text(), Some(pos));
            }
            // A module's member: an embedded std module's with its facts.
            Some(r) => {
                let (name, kind) = r
                    .steps
                    .is_empty()
                    .then(|| self.std_callee(r.base, m.text))
                    .flatten()
                    .unwrap_or((r.base, Callee::Unknown));
                self.call(name, kind, node, None, pos);
            }
            // A method of a computed value: a read only if it names one.
            None if RING_READS.contains(&m.text) => self.incomplete(),
            None => self.unplaced(node, recv.text()),
        }
    }

    /// Method `m` of receiver `r`, called at `node` inside an expression
    /// at `pos`, where `r`'s base is bound in the body and also names
    /// something else, so which one it is here cannot be told (scope.rs ▸
    /// resolve), as [`Self::method_stmt`] finds for a statement. Where both
    /// are rings, a pop is a ring's pop either way, recorded as a call
    /// (question 415; review rv39 F4: a local ring shadowing a global ring
    /// escaped); its write, and any other, is placed as the statement's.
    fn ambiguous_method(
        &mut self,
        r: &Receiver<'a>,
        m: &'a str,
        node: Node<'a>,
        text: &'a str,
        pos: CallPos,
    ) {
        let syms = &self.program.symbols;
        let owner = self.scope.actor.or(self.scope.scene);
        let other = match owner.map(|o| self.scope.owner_field(o, r.base)) {
            Some(t) if t.is_known() => Some(t),
            _ => syms.globals.get(r.base).cloned(),
        };
        let rings = r.steps.is_empty()
            && matches!(self.scope.local(r.base), Ty::Ring(..))
            && matches!(other, Some(Ty::Ring(..)));
        if rings && RING_WRITES_WITH_RESULT.contains(&m) {
            self.call(m, Callee::Ring, node, None, pos);
        }
        let other_is_value = syms
            .def(r.base)
            .is_none_or(|d| is_value(Some(&Resolution::Item(d)), r.base));
        if other_is_value && !RING_READS.contains(&m) {
            self.unplaced(node, text);
        } else {
            self.incomplete();
        }
    }

    /// Method `m` of receiver `r`, called at `node`; `text` is the
    /// receiver's source. `expr` is where the call stands when it is an
    /// expression, whose receiver the walk visits; a statement's place is
    /// not walked, so its receiver's reads are recorded here.
    fn method(
        &mut self,
        r: &Receiver<'a>,
        m: &'a str,
        node: Node<'a>,
        text: &'a str,
        expr: Option<CallPos>,
    ) {
        let reads = expr.is_none();
        let (mut all, ty) = self.scope.typed_path(r.res.as_ref(), r.base, &r.steps);
        // A ring's write called as an expression stands where a proc may
        // (question 415): recorded as a call, before its write, so the
        // write is within the call's events and a hoist moves it with the
        // call.
        if let (Ty::Ring(..), Some(pos)) = (&ty, expr)
            && RING_WRITES_WITH_RESULT.contains(&m)
        {
            self.call(m, Callee::Ring, node, None, pos);
        }
        if r.indexed {
            // An element of an array of rings: placed by no rule here.
            self.unplaced(node, text);
            return;
        }
        let to = all.pop().unwrap_or(Storage::Unknown);
        // A ring field of an actor parameter's actor is reached through
        // the parameter (question 272 (2)).
        let at_use = node.range().0;
        let via = Via::of(&self.scope, r.res.as_ref(), r.base, at_use, &all, &to);
        let at = |k: usize| via.and_then(|v| (v.at == k).then_some(v.param));
        let through = if reads { all } else { Vec::new() };
        match ty {
            Ty::Ring(..) if RING_WRITES.contains(&m) => {
                if reads {
                    for (k, s) in through.iter().cloned().enumerate() {
                        self.read_storage_via(s, at(k));
                    }
                    self.read_storage_via(to.clone(), at(usize::MAX));
                }
                let last = via.filter(|v| v.at == usize::MAX);
                self.land_via(to, Vec::new(), node, text, last);
            }
            Ty::Ring(..) if RING_READS.contains(&m) => {
                if reads {
                    for (k, s) in through.into_iter().enumerate() {
                        self.read_storage_via(s, at(k));
                    }
                    self.read_storage_via(to, at(usize::MAX));
                }
            }
            _ => self.unplaced(node, text),
        }
    }

    /// Expression `e` as a receiver path: a name, then fields and
    /// elements; None for anything else.
    pub(super) fn receiver(&self, e: Node<'a>) -> Option<Receiver<'a>> {
        let mut steps = Vec::new();
        let mut indexed = false;
        let mut n = e;
        loop {
            match n.kind() {
                NodeKind::FieldExpr | NodeKind::OptFieldExpr => {
                    steps.push(Step::Field(n.words().next()?.text));
                }
                NodeKind::IndexExpr => {
                    steps.push(Step::Index);
                    indexed = true;
                }
                NodeKind::ParenExpr => {}
                NodeKind::NameRef => break,
                _ => return None,
            }
            n = n.children().next()?;
        }
        steps.reverse();
        let base = n.words().next()?.text;
        // The checker records no resolution for a bare field of the owner
        // as a method's receiver (`trail.pop()`); failing one, the base is
        // resolved in the checker's order, as a call statement's is.
        Some(Receiver {
            res: self
                .resolution(n)
                .cloned()
                .or_else(|| self.scope.resolve(base)),
            base,
            steps,
            indexed,
        })
    }
}

fn step<'s>(s: &PlaceSeg<'s>) -> Step<'s> {
    match s {
        // Through a chain, a write still writes (the optional-chaining
        // design ▸ P12).
        PlaceSeg::Field(f) | PlaceSeg::OptField(f) => Step::Field(f.text),
        PlaceSeg::Index(_) => Step::Index,
    }
}

/// Whether a path from `base`, resolved as `res`, starts at a value (state
/// a method can change) rather than a module.
fn is_value(res: Option<&Resolution>, base: &str) -> bool {
    match res {
        Some(
            Resolution::Local | Resolution::Param | Resolution::OwnerField | Resolution::ActorField,
        ) => true,
        Some(Resolution::Item(d)) => matches!(d, Def::Var | Def::Kind | Def::Pool | Def::Scene),
        Some(Resolution::Builtin) | None => matches!(base, "self" | "it" | "camera"),
    }
}
