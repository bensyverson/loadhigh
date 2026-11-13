//! An `emit`'s values (04:30; design part 12 ▸ Positions): each `Exactly`
//! its payload type, as the inference found it, and D-EMIT-MISMATCH at the
//! later of two `emit`s that disagree, and at a relay that disagrees with
//! the type its position was given (rulings ▸ Sixty-seventh round 1). A
//! literal in an `emit` before the
//! typed one that typed its position is that earlier `emit`; one the type
//! does not hold is refused at the typed `emit`, naming the literal's line,
//! as today's checker does (events.rs ▸ admit; review rv49 F4).

use ldh_ir::ast::{Expr as Typed, Origin, Type};

use super::super::resolve::Res;
use super::super::tree::{Arg, Callee, Expr, ExprKind};
use super::infer_event_types::{EmitLines, Rank};
use super::stmts::parser;
use super::{Elab, Lit, Reported, Site, Val, Want};
use crate::symbols::Def;

impl<'a> Elab<'a, '_> {
    /// The values of `emit event(args)` at `at`, whose count agrees with
    /// the event's.
    #[inline(never)]
    pub(super) fn emit_values(
        &mut self,
        at: Origin,
        event: &str,
        args: &[Arg<'a>],
    ) -> Result<Vec<Typed>, Reported> {
        let payload = self.event_payload(event);
        let lines = self.event_lines.get(event).cloned().unwrap_or_default();
        let rank = (at.file.0, at.span.start);
        let mut values = Vec::new();
        let mut failed = None;
        for (i, a) in args.iter().enumerate() {
            let Some(e) = super::call_args::written_value(a) else {
                failed = Some(parser());
                continue;
            };
            if let Some(why) = self.pool_in_pair(event, i, e) {
                failed = Some(why);
                continue;
            }
            let r = match payload
                .as_ref()
                .and_then(|p| p.get(i))
                .and_then(Option::as_ref)
            {
                Some(t) => self.emit_value(e, (event, i), t, &lines, rank),
                // Reported at the event (infer_events_untyped.rs).
                None if self.untyped_events.contains(event) => {
                    let _ = self.synth(e);
                    Err(Reported::issued())
                }
                None => {
                    let _ = self.synth(e);
                    Err(self.defect(
                        e.origin,
                        format!("an emit value with no payload type: {event}"),
                    ))
                }
            };
            match r {
                Ok(v) => values.push(v),
                Err(why) => failed = Some(why),
            }
        }
        match failed {
            Some(why) => Err(why),
            None => Ok(values),
        }
    }

    /// The values of `emit event(args)` whose count disagrees with the
    /// event's, judged for their own errors as today's checker types them
    /// before it compares the count (review rv49 F3), and for a pool among
    /// them, D-POOL-TYPE-PLACE whatever the count (review rv66c S1).
    pub(super) fn emit_values_alone(&mut self, event: &str, args: &[Arg<'a>]) {
        for (i, a) in args.iter().enumerate() {
            let Some(e) = super::call_args::written_value(a) else {
                continue;
            };
            if self.pool_in_pair(event, i, e).is_some() {
                continue;
            }
            // A variant built with a payload is judged by its parts
            // (stmts.rs ▸ judged_alone), as is what needs a context.
            let built = matches!(&e.kind, ExprKind::Call(c)
                if matches!(&c.callee, Callee::Expr(f) if matches!(f.kind, ExprKind::Member(_))));
            if built || super::operands::needs_context(e) {
                self.judged_alone(e);
            } else if let Val::Typed(v) = self.synth(e) {
                let _ = self.pool_emitted(event, i, &v);
            }
        }
    }

    /// D-POOL-TYPE-PLACE at each component of pair `e`, value `i` of an
    /// `emit` of `event`, that names a pool, at any depth of pairs
    /// (`emit E((rocks, 1))`; review rv66c F3), as today's checker says it
    /// (pool_param.rs ▸ pool_emitted): the pair would carry the pool to
    /// the handler as a bare pool would. Its other components are judged
    /// alone. None, judging nothing, where `e` is no pair or names no
    /// pool, so it is typed as before.
    fn pool_in_pair(&mut self, event: &str, i: usize, e: &Expr<'a>) -> Option<Reported> {
        let ExprKind::Tuple(items) = &e.kind else {
            return None;
        };
        let mut pools = Vec::new();
        let mut others = Vec::new();
        let mut todo: Vec<&Expr<'a>> = items.iter().rev().collect();
        while let Some(x) = todo.pop() {
            match &x.kind {
                ExprKind::Tuple(xs) => todo.extend(xs.iter().rev()),
                ExprKind::Name(text) if self.names_pool(x) => pools.push((*text, x.origin)),
                _ => others.push(x),
            }
        }
        if pools.is_empty() {
            return None;
        }
        let mut why = None;
        for (text, origin) in pools {
            if let Val::Typed(v) = self.name(text, origin) {
                why = self.pool_emitted(event, i, &v).or(why);
            }
        }
        for o in others {
            self.judged_alone(o);
        }
        Some(why.unwrap_or_else(Reported::issued))
    }

    /// Whether name `x` is a declared pool or a pool parameter, read from
    /// the resolver and the frame alone, so nothing is judged twice.
    fn names_pool(&self, x: &Expr<'a>) -> bool {
        match self.names.by_origin.get(&x.origin) {
            Some(Res::Item(Def::Pool)) => true,
            Some(Res::Param(i)) => self
                .frame
                .params
                .get(*i as usize)
                .is_some_and(|t| super::pool_params::pool_within(t).is_some()),
            _ => false,
        }
    }

    /// Value `i` of an `emit` of `event` at `rank`, `e`, whose payload type
    /// is `t`.
    fn emit_value(
        &mut self,
        e: &Expr<'a>,
        (event, i): (&str, usize),
        t: &Type,
        lines: &EmitLines,
        rank: Rank,
    ) -> Result<Typed, Reported> {
        let early = lines.early.get(i).map_or(&[][..], Vec::as_slice);
        if let Some(lits) = lines.held_at(i, rank)
            && !lits.iter().all(|l| self.emit_literal_fits(*l, t))
        {
            // Refused at the typed `emit` that comes later; its own errors
            // are still said here.
            let _ = self.synth(e);
            return Err(Reported::issued());
        }
        let line = lines.line_for(i);
        let site = Site::emit(event, i + 1, line);
        let v = self.checked(e, Want::Exactly(t.clone(), site))?;
        if let Some(why) = self.pool_emitted(event, i, &v) {
            return Err(why);
        }
        if lines.typed_at.get(i) == Some(&Some(rank)) {
            for (_, line, lits) in early {
                if let Some(l) = lits.iter().find(|l| !self.emit_literal_fits(**l, t)) {
                    let site = Site::emit(event, i + 1, *line);
                    let (want, got) = (literal_text(*l), self.decls.name(t));
                    return Err(self.emit_mismatch(&want, &got, e.origin, &site));
                }
            }
        }
        Ok(v)
    }

    /// Whether `t` holds literal `l`, an `emit`'s value.
    fn emit_literal_fits(&self, l: Lit, t: &Type) -> bool {
        let l = match l {
            Lit::Exact(r) => Lit::Fixed(r.fixed()),
            l => l.int().map_or(l, Lit::Int),
        };
        self.literal_fits(l, t)
    }
}

/// A literal as D-EMIT-MISMATCH names it (events.rs ▸ described).
fn literal_text(l: Lit) -> String {
    match (l, l.int()) {
        (_, Some(v)) => v.to_string(),
        (Lit::None, _) => "none".to_owned(),
        _ => "a fixed-point literal".to_owned(),
    }
}
