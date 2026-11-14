//! What a wait does to D-OPTIONAL-UNCHECKED's narrowings (optional_flow.rs
//! has the rule and its state): a wait ends the narrowing of a local whose
//! kind some `kill` can kill, and keeps the narrowing of one nothing kills
//! (rulings ▸ Forty-ninth round 9, question 282), the same reading of a
//! wait as D-REF-ACROSS-WAIT's (refwait.rs ▸ killable). A field's
//! narrowing lasts one statement whatever its kind, since another trail may
//! write the field during the wait.

use ldh_syntax::NodeKind;
use ldh_syntax::ast::Node;

use super::{Decl, Key, Walk};
use crate::program::NodeKey;
use crate::ty::Ty;

impl<'a> Walk<'_, 'a> {
    /// Whether a value of type `ty` (optional or not) outlives a wait: a
    /// kind no `kill` names, a protocol no conforming kind of which can be
    /// killed, or any value no `kill` reaches (a `Dir?`, a ring's result:
    /// rulings ▸ Forty-ninth round 9, Fifty-first round 2). Every kind
    /// conforms to the root `Actor` though none lists it (mismatch.rs ▸
    /// conforms_to), so an `Actor` outlives a wait only where nothing can be
    /// killed (review rv67a F6). An unknown type is taken as killable.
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
                .any(|(k, s)| s.conforms_to(p) && killable.contains(*k)),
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

    /// The early exit on `== none` a block around here made for local `d`,
    /// as a remedy shows its block, unless a wait that ends an unwrapping
    /// of type `ty` may come between it and the access at `at`, where a
    /// `guard let` there would not hold (early_exit.rs ▸
    /// ExitIndex::waits_between).
    pub(super) fn early_exit(
        &self,
        d: Decl<'a>,
        (ty, at): (&crate::ty::Ty, usize),
    ) -> Option<String> {
        let (_, block, end) = self.exits.iter().rev().find(|(e, ..)| *e == d)?;
        let killable = !self.outlives_waits(ty);
        (!self.exit_index().waits_between((*end, at), killable)).then(|| block.clone())
    }

    /// What the early-exit remedy asks of the item's tree, indexed at its
    /// first use (early_exit.rs ▸ ExitIndex), with the effect pass's wait
    /// nodes.
    pub(super) fn exit_index(&self) -> &crate::early_exit::ExitIndex<'a> {
        self.exit_index.get_or_init(|| {
            let waits = &self.program.effects.wait_nodes;
            let item = Node::new(self.item.syntax(), self.item.source_text());
            crate::early_exit::ExitIndex::new(item, &|w| waits.contains(&NodeKey::of(self.file, w)))
        })
    }

    /// A wait at `n`: every narrowing ends but those of a kind nothing
    /// kills (optional_waits.rs).
    pub(super) fn waited(&mut self, n: Node<'a>) {
        self.waits += 1;
        let Some(f) = &mut self.state else { return };
        let start = n.range().0;
        let line = self.program.files[self.file].span(start, start).line as usize;
        let text = n.text();
        let cut = text.find(['{', '\n']).unwrap_or(text.len());
        let text = match n.kind() {
            NodeKind::WaitExpr => format!("await {}", text[..cut].trim()),
            _ => text[..cut].trim().to_owned(),
        };
        let lasting = self.lasting.borrow();
        let ended: Vec<Key<'a>> = f
            .narrowed
            .iter()
            .filter(|k| !lasting.contains(k))
            .copied()
            .collect();
        for k in ended {
            f.narrowed.remove(&k);
            f.ended.insert(k, (text.clone(), line));
        }
        drop(lasting);
        // The statement around may be aborted here, its `finally` run.
        self.way_out(n);
    }
}
