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
            .and_then(|b| self.body_block(b));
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
                    return Err(self.elsewhere(at, "on hit of a name that is no kind"));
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
                let Some(id) = self.event_id(event) else {
                    // An event no `emit` names has no payload to bind.
                    if words.len() <= 2 {
                        return Err(self.defect(at, format!("an event no emit names: {event}")));
                    }
                    return Err(self.defect(at, format!("an event with no payload types: {event}")));
                };
                let payload = self.event_payload(event);
                let count = payload.as_ref().map_or(0, Vec::len);
                let widest = self.event_lines.get(event).map_or(0, |l| l.widest);
                if self.untyped_events.contains(event) {
                    let bound = &words[2.min(words.len())..];
                    // A binder no `emit` passes is refused whether or not
                    // the event is typed (review rv61 F6); an event no
                    // `emit` names is refused at itself instead, as today
                    // (events.rs ▸ extra_binders).
                    if self.inferring.is_none() && self.event_lines.contains_key(event) {
                        for b in bound.iter().skip(count.max(widest)) {
                            self.extra_binder(event, *b, count);
                        }
                    }
                    return Err(self.untyped_binders(bound));
                }
                let mut binders = Vec::new();
                let mut untyped = Vec::new();
                for (i, b) in words.iter().skip(2).enumerate() {
                    // A binder no `emit` passes is D-ANNOTATION-NEEDED; one
                    // only an `emit` refused for its count passes is that
                    // refusal's (04:30, Revision 119).
                    if i >= count && self.inferring.is_none() {
                        if i >= widest {
                            self.extra_binder(event, *b, count);
                        }
                        untyped.push(*b);
                        continue;
                    }
                    let Some(ty) = payload.as_ref().and_then(|p| p.get(i)).cloned().flatten()
                    else {
                        // While inferring, a binder not typed yet reads
                        // Unknown, and its handler runs again once it is
                        // (infer_events.rs).
                        if self.inferring.is_some() {
                            untyped.push(*b);
                            continue;
                        }
                        return Err(
                            self.defect(at, format!("an event binder with no type: {}", b.text))
                        );
                    };
                    let o = self.token_origin(b.span);
                    binders.push(self.declare_named(*b, ty, Mutability::Let, o)?);
                }
                if !untyped.is_empty() {
                    return Err(self.untyped_binders(&untyped));
                }
                Ok(Trigger::Event { event: id, binders })
            }
            _ => Err(self.defect(
                at,
                format!("not yet elaborated: the trigger {}", self.text(at)),
            )),
        }
    }
}
