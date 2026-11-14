//! Handlers (04:17, 04:28; design part 12 ▸ The core language,
//! Declarations): the trigger, read through its CST node, with its binders
//! (`on hit K as b` the actor, `on E(a, b)` the event's payload types), a
//! `when` condition or guard `Bool`, and the body.

use ldh_ir::ast::{
    Block as IrBlock, Expr as Typed, HitTarget, Mutability, Origin, ProtocolId, Trigger, Type,
};

use super::super::stmt::Handler;
use super::super::tree::Ident;
use super::stmts::parser;
use super::{Elab, Reported};
use crate::symbols::Def;

impl<'a> Elab<'a, '_> {
    #[allow(clippy::type_complexity)]
    pub(super) fn handler(
        &mut self,
        h: &Handler<'a>,
    ) -> Result<(Origin, Trigger, Option<Typed>, IrBlock), Reported> {
        let trigger = self.trigger(h);
        let when = h
            .guard
            .as_ref()
            .map(|g| self.condition(g, "when"))
            .transpose();
        let body = h
            .body
            .as_ref()
            .ok_or_else(parser)
            .map(|b| self.body_block(b));
        Ok((h.origin, trigger?, when?, body?))
    }

    fn trigger(&mut self, h: &Handler<'a>) -> Result<Trigger, Reported> {
        let t = h.trigger.ok_or_else(parser)?;
        let at = self.form_origin(t);
        let words: Vec<Ident<'a>> = t.words().map(Ident::of).collect();
        let word = |i: usize| words.get(i).map_or("", |w| w.text);
        match (word(0), word(1)) {
            ("when", _) | (_, "when") if h.condition.is_some() => {
                let c = h.condition.as_ref().ok_or_else(parser)?;
                Ok(Trigger::When(self.condition(c, "when")?))
            }
            ("every", "frame") => Ok(Trigger::EveryFrame),
            ("every", _) => {
                let text = self.text(at);
                let n = text
                    .split_whitespace()
                    .nth(1)
                    .and_then(crate::expr::parse_int)
                    // A count is a `u32` (04 ▸ 3; past it D-LITERAL-RANGE).
                    .and_then(|n| u32::try_from(n).ok());
                match n {
                    Some(n) => Ok(Trigger::Every(n)),
                    None => Err(self.elsewhere(at, "an every count that is no number")),
                }
            }
            ("on", "press") => Ok(Trigger::Press(
                self.button_named(*words.get(2).ok_or_else(parser)?)?,
            )),
            ("on", "release") => Ok(Trigger::Release(
                self.button_named(*words.get(2).ok_or_else(parser)?)?,
            )),
            ("on", "hit") => {
                let target = word(2);
                let (target, ty) = if let Some(k) = self.decls.kinds.id(target) {
                    let k = ldh_ir::ast::KindId(k);
                    (HitTarget::Kind(k), Type::Kind(k))
                } else if let Some(p) = self.decls.protocols.id(target) {
                    (
                        HitTarget::Protocol(ProtocolId(p)),
                        Type::Protocol(ProtocolId(p)),
                    )
                } else {
                    return Err(self.hit_of_another_kind(at, words.get(2).copied()));
                };
                let binder = match words
                    .iter()
                    .position(|w| w.text == "as")
                    .and_then(|i| words.get(i + 1))
                {
                    Some(b) => {
                        let o = self.token_origin(b.span);
                        Some(self.declare_named(*b, ty, Mutability::Let, o)?)
                    }
                    None => None,
                };
                Ok(Trigger::Hit { target, binder })
            }
            ("on", event) => {
                let bound = &words[2.min(words.len())..];
                let Some(id) = self.event_id(event) else {
                    return Err(self.defect(at, format!("an event with no id: {event}")));
                };
                // An undeclared event carries no values, so none may be
                // bound (rulings ▸ Eighty-first round 4).
                let Some(payload) = self.event_payload(event).map(<[_]>::to_vec) else {
                    if bound.is_empty() {
                        return Ok(Trigger::Event {
                            event: id,
                            binders: Vec::new(),
                        });
                    }
                    let why = self.undeclared_event(words[1], at);
                    self.poison_names(bound);
                    return Err(why);
                };
                // A handler may bind fewer values than declared, never more.
                if let Some(extra) = bound.get(payload.len()) {
                    let why = self.extra_binder((event, *extra), (bound.len(), payload.len()), at);
                    self.poison_names(bound);
                    return Err(why);
                }
                let mut binders = Vec::new();
                let mut failed = None;
                for (b, ty) in bound.iter().zip(payload) {
                    let o = self.token_origin(b.span);
                    match ty {
                        Some(ty) => binders.push(self.declare_named(*b, ty, Mutability::Let, o)?),
                        // Its declaration reports the written type.
                        None => {
                            self.poison_names(std::slice::from_ref(b));
                            failed = Some(Reported::issued());
                        }
                    }
                }
                if let Some(why) = failed {
                    return Err(why);
                }
                Ok(Trigger::Event { event: id, binders })
            }
            _ => Err(self.defect(
                at,
                format!("not yet elaborated: the trigger {}", self.text(at)),
            )),
        }
    }

    /// Binders `names` left unbound by a fault their handler reports: each
    /// read is Unknown (part 12 ▸ Unknown is poison).
    fn poison_names(&mut self, names: &[Ident<'a>]) {
        for b in names {
            if let Some(s) = self.binder_slot(*b) {
                self.frame.untyped.insert(s);
            }
        }
    }

    /// `on hit K` at `at` with `K` no kind or protocol: D-TYPE-MISMATCH
    /// where `K` declares something else (asset_names.rs); a name nothing
    /// declares is the walk's D-UNKNOWN-NAME.
    #[inline(never)]
    fn hit_of_another_kind(&mut self, at: Origin, target: Option<Ident<'a>>) -> Reported {
        let declared =
            target.filter(|t| !matches!(self.decls.syms.def(t.text), None | Some(Def::Imported)));
        let reported = declared.and_then(|t| {
            let wording = (
                "an actor kind or protocol",
                "on hit",
                "name an actor kind or a protocol",
            );
            self.wrong_kind_rule((self.token_origin(t.span), t.text), None, wording)
        });
        reported.unwrap_or_else(|| self.elsewhere(at, "on hit of a name that is no kind"))
    }
}
