//! L-SHADOWS-FRAME (rulings ▸ Forty-second round 4, open question 134),
//! moved here from the walk over the CST (question 428 (c); design part
//! 12 ▸ Where the checks no judge owns live): inside an actor, a local, a
//! field, a built-in or a top-level declaration is found before a frame
//! or animation of the actor's sprite of the same name (03 ▸ Asset
//! handles), so the frame is reachable only qualified. The lint names the
//! pair once per actor and name, at the first bare use, read or a place's
//! base, that resolves to the declaration; a field's base counts unless it
//! is a declaration, whose member it reads.

use ldh_diag::{Code, Diagnostic};
use ldh_ir::ast::Span;

use crate::builtins;

use super::super::scope::OwnerCtx;
use super::{Res, Resolver};

impl<'a> Resolver<'a, '_> {
    /// L-SHADOWS-FRAME at bare `name`, over `span`, which resolves to
    /// `res`, when the actor's sprite has a frame or animation of the name
    /// and this actor has not been told of the name yet. Kept whatever
    /// else is reported, as the walk's was.
    pub(super) fn shadows_frame(&mut self, name: &str, span: Span, res: Res) {
        let OwnerCtx::Actor(actor) = self.owner else {
            return;
        };
        let Some(sprite) = self.syms.kinds.get(actor).and_then(|k| k.sprite) else {
            return;
        };
        let Some(look) = self.syms.sprite_look_of(sprite, name) else {
            return;
        };
        let Some(what) = declared_as(name, res) else {
            return;
        };
        if !self.shadowed_frames.insert((actor, name.to_owned())) {
            return;
        }
        let d = Diagnostic::from_catalog(
            Code::ShadowsFrame,
            self.span(span),
            &[
                ("name", name),
                ("actor", actor),
                ("what", what),
                ("look", look.word()),
                ("sprite", sprite),
            ],
        )
        .expect("08's template for L-SHADOWS-FRAME")
        .with_item(self.label.clone());
        self.out.kept.push(d.clone());
        self.out.diags.push(d);
    }
}

/// What bare `name`, resolved to `res`, names, as the lint words it; None
/// for nothing but the frame itself (the resolver's built-in) or `self`.
fn declared_as(name: &str, res: Res) -> Option<&'static str> {
    Some(match res {
        Res::Param(_) => "a parameter",
        Res::Local(_) => "a local",
        Res::OwnerField => "its field",
        Res::ActorField => "a built-in",
        Res::Item(_) => "a top-level declaration",
        Res::Builtin if builtins::value(name).is_some() || builtins::CALLABLES.contains(&name) => {
            "a built-in"
        }
        _ => return None,
    })
}
