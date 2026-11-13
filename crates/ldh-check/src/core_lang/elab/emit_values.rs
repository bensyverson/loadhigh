//! An `emit`'s values (04:30; design part 12 ▸ Positions): each `Exactly`
//! its payload type, as the inference found it, and D-EMIT-MISMATCH at the
//! later of two `emit`s that disagree, and at a relay that disagrees with
//! the type its position was given (rulings ▸ Sixty-seventh round 1). A
//! literal in an `emit` before the
//! typed one that typed its position is that earlier `emit`; one the type
//! does not hold is refused at the typed `emit`, naming the literal's line,
//! as today's checker does (events.rs ▸ admit; review rv49 F4).

use ldh_ir::ast::{Expr as Typed, Origin, Type};

use super::super::tree::Arg;
use super::infer_event_types::{EmitLines, Rank};
use super::stmts::parser;
use super::{Elab, Lit, Reported, Site, Want};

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

    /// Value `i` of an `emit` of `event` at `rank`, `e`, whose payload type
    /// is `t`.
    fn emit_value(
        &mut self,
        e: &super::super::tree::Expr<'a>,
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
