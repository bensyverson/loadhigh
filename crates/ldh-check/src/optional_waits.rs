//! What a wait does to D-OPTIONAL-UNCHECKED's narrowings (optional_flow.rs
//! has the rule and its state): a wait ends the narrowing of a local whose
//! kind some `kill` can kill, and keeps the narrowing of one nothing kills
//! (rulings ▸ Forty-ninth round 9, question 282), the same reading of a
//! wait as D-REF-ACROSS-WAIT's (refwait.rs ▸ killable). A field's
//! narrowing lasts one statement whatever its kind, since another trail may
//! write the field during the wait.

use ldh_syntax::NodeKind;
use ldh_syntax::ast::Node;

use super::{Key, Walk};
use crate::program::NodeKey;
use crate::ty::Ty;

impl<'a> Walk<'_, 'a> {
    /// Whether a value of type `ty` (optional or not) outlives a wait: a
    /// kind no `kill` names, a protocol no conforming kind of which can be
    /// killed, or any value no `kill` reaches (a `Dir?`, a ring's result:
    /// rulings ▸ Forty-ninth round 9, Fifty-first round 2). An unknown
    /// type is taken as killable.
    pub(super) fn outlives_waits(&self, ty: &Ty) -> bool {
        let killable = &self.program.effects.killable;
        match ty {
            Ty::Optional(t) => self.outlives_waits(t),
            Ty::Kind(k) => !killable.contains(k),
            Ty::Protocol(p) => !self
                .program
                .symbols
                .kinds
                .iter()
                .any(|(k, s)| s.conforms.contains(&p.as_str()) && killable.contains(*k)),
            Ty::Unknown => false,
            _ => true,
        }
    }

    /// Records that local `key` outlives waits when the value at `n` is of
    /// such a type (the key's own declaration fixes it, so once is enough).
    pub(super) fn note_lasting(&self, key: Key<'a>, n: Node<'a>) {
        if !matches!(key, Key::Local(_)) || self.lasting.borrow().contains(&key) {
            return;
        }
        let n = if n.kind() == NodeKind::ParenExpr {
            n.children().next().unwrap_or(n)
        } else {
            n
        };
        let ty = self.program.expr_types.get(&NodeKey::of(self.file, n));
        if ty.is_some_and(|t| self.outlives_waits(t)) {
            self.lasting.borrow_mut().insert(key);
        }
    }
}
