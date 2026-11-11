//! L-SHADOWS-FRAME (rulings ▸ Forty-second round 4, open question 134):
//! inside an actor, a local, a field, a built-in or a top-level
//! declaration is found before a frame or animation of the actor's sprite
//! of the same name (03 ▸ Asset handles), so the frame is reachable only
//! qualified. The lint names the pair once per actor and name, at the
//! first bare use that resolves to the declaration.

use ldh_diag::Code;
use ldh_syntax::ast::Name;

use crate::builtins;
use crate::check::{Checker, LocalKind, Owner};

impl<'a> Checker<'a, '_> {
    /// L-SHADOWS-FRAME at bare `name`, read or written, when it resolves to
    /// a declaration and the actor's sprite has a frame or animation of the
    /// name, and this actor has not been told of the name yet.
    pub(crate) fn shadows_frame(&mut self, name: Name<'a>) {
        let Owner::Actor(actor) = self.owner else {
            return;
        };
        let Some((sprite, look)) = self.own_sprite_look_of(name.text) else {
            return;
        };
        let Some(what) = self.declared_as(name.text) else {
            return;
        };
        let key = (actor.to_owned(), name.text.to_owned());
        if !self.out.shadowed_frames.insert(key) {
            return;
        }
        self.report(
            Code::ShadowsFrame,
            name.token.start,
            name.token.end(),
            &[
                ("name", name.text),
                ("actor", actor),
                ("what", what),
                ("look", look.word()),
                ("sprite", sprite),
            ],
        );
    }

    /// What bare `name` resolves to inside an actor, in the order it is
    /// looked up, as the lint's message words it; None for nothing.
    fn declared_as(&self, name: &str) -> Option<&'static str> {
        if let Some(l) = self.local(name) {
            return Some(match l.kind {
                LocalKind::Param { .. } => "a parameter",
                _ => "a local",
            });
        }
        if self.owner_field(name).is_some() {
            return Some("its field");
        }
        if builtins::actor_field(name).is_some() {
            return Some("a built-in");
        }
        if self.syms.def(name).is_some() {
            return Some("a top-level declaration");
        }
        (builtins::value(name).is_some() || builtins::CALLABLES.contains(&name))
            .then_some("a built-in")
    }
}
