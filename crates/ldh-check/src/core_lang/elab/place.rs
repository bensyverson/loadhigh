//! `place(p)` (design part 12 ▸ Typing, judge 3): a place's type and
//! writability, for an assignment's left side, a test's `set` and an `&p`
//! argument. It owns D-LET-REASSIGNED, D-ROM-WRITE,
//! D-PROTOCOL-FIELD-READONLY, D-PARAM-READONLY and D-BUILTIN-READONLY,
//! worded as today's (write.rs ▸ place and walk_segments, ring_method.rs ▸
//! param_readonly). A field through an actor reference starts the place
//! again at that actor (`PlaceBase::ActorField`): the write reaches the
//! actor, not the binding that holds the reference (rulings ▸ Twenty-fifth
//! round 4), so a `let` or a read-only parameter holding one may be
//! written through.

use ldh_diag::Code;
use ldh_ir::ast::{
    Expr as Typed, ExprKind as TKind, LocalSlot, Name, Origin, ParamIx, Place as IrPlace,
    PlaceBase as IrBase, Type,
};

use super::super::tree::{Place, Seg};
use super::place_base::Guard;
use super::{Elab, Reported, Site, Val};

/// What a place is used for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Access {
    /// Read (a call's receiver that only reads, `q.size`).
    Read,
    /// Written: an assignment's left side, an `&p` argument, a mutating
    /// ring method's receiver.
    Write,
    /// A test's `set`, which may set what a body may not (02 ▸ Tests): typed
    /// as a write, no write rule applied.
    Set,
}

impl<'a> Elab<'a, '_> {
    /// The typed place `p`, used as `access` says, or Unknown's token after
    /// a reported error.
    #[inline(never)]
    pub fn place(&mut self, p: &Place<'a>, access: Access) -> Result<IrPlace, Reported> {
        self.place_upto(p, p.segs.len(), access)
    }

    /// Place `p` up to its first `n` segments: a ring method's receiver is
    /// its callee's place without the method.
    pub(super) fn place_upto(
        &mut self,
        p: &Place<'a>,
        n: usize,
        access: Access,
    ) -> Result<IrPlace, Reported> {
        let write = access == Access::Write;
        // A ring method's receiver is named without its method: "it writes
        // r" (ring_method.rs ▸ ring_write).
        let text = match p.segs.get(n) {
            Some(Seg::Field(m)) => self
                .place_text_upto(p, m.span.start)
                .trim_end_matches(['.', '?'])
                .trim_end()
                .to_owned(),
            _ => self.text(p.origin).to_owned(),
        };
        let segs = &p.segs[..n];
        let base = self.place_base(p, n, write, &text)?;
        let mut place = base.place;
        // Whether the next write lands on the binding: until a segment
        // passes through an actor reference.
        let mut guard = base.guard;
        let base_skip = base.skip;
        let refused = base.refused;
        let mut rom = false;
        for seg in segs.get(base_skip..).unwrap_or_default() {
            match seg {
                Seg::Field(f) => {
                    let at = super::members::ident_origin(p.origin, f.span);
                    match place.ty.clone() {
                        Type::Kind(_) | Type::Protocol(_) => {
                            let protocol = match &place.ty {
                                Type::Protocol(q) => Some(*q),
                                _ => None,
                            };
                            let actor = read_of(place);
                            let found = self.place_field(&actor.ty, f.text, f.span, at)?;
                            if write
                                && let Some(q) = protocol
                                && found.marked
                            {
                                let upto = self.place_text_upto(p, f.span.end);
                                let name = self.decls.protocols.name(q.0).to_owned();
                                let d = self.catalog(
                                    Code::ProtocolFieldReadonly,
                                    Origin {
                                        span: ldh_ir::ast::Span {
                                            start: p.origin.span.start,
                                            end: f.span.end,
                                        },
                                        ..p.origin
                                    },
                                    &[("place", &upto), ("protocol", &name)],
                                );
                                self.report(d);
                            }
                            guard = Guard::None;
                            place = IrPlace::base(
                                found.ty,
                                p.origin,
                                IrBase::ActorField {
                                    actor: Box::new(actor),
                                    field: found.ix,
                                },
                            );
                        }
                        Type::Asset(ldh_ir::ast::AssetKind::Canvas) => {
                            return Err(self.canvas_place(p, *f));
                        }
                        Type::Pool(_) | Type::ProtocolPool(_) => {
                            let next = segs.iter().skip_while(|s| !std::ptr::eq(*s, seg)).nth(1);
                            return Err(self.pool_member_place_through(p, &place.ty, *f, next));
                        }
                        Type::Row(table, _) if write && !rom => {
                            let at_base = matches!(&place.base, IrBase::Name(Name::Local(_)))
                                && place.segs.is_empty();
                            return Err(self.rom_write(p, &text, table, at_base));
                        }
                        // `wk.hp = 1` with `wk: Walker?`: D-OPTIONAL-UNCHECKED,
                        // as for a read (members.rs ▸ member_of), never a
                        // confident D-UNKNOWN-NAME.
                        Type::Optional(r) => {
                            let first = std::ptr::eq(seg, &segs[base_skip]);
                            return Err(self.unchecked_place(p, first, f.span.start, &r));
                        }
                        recv => {
                            let found = self.place_field(&recv, f.text, f.span, at)?;
                            place = place.field(found.ix, found.ty);
                            rom = rom || matches!(recv, Type::Row(..));
                        }
                    }
                }
                Seg::OptField(_) => {
                    // `&b?.hp`: a place through a chain may be none.
                    let mut site = Site::cast("");
                    site.misuse = "written through".to_owned();
                    let inner = match &place.ty {
                        Type::Optional(t) => (**t).clone(),
                        t => t.clone(),
                    };
                    return Err(self.optional_result(p.origin, &inner, &site));
                }
                Seg::Index(e) => {
                    let (elem, len) = match &place.ty {
                        Type::Array(t, n) => ((**t).clone(), Some(*n)),
                        Type::Ring(t, _) => ((**t).clone(), None),
                        t => {
                            let at = self.indexed_base(p, e.origin.span.start);
                            if let Some(why) = self.no_array_indexed(at, t) {
                                return Err(why);
                            }
                            // A pool parameter's slot itself written.
                            if write
                                && std::ptr::eq(seg, &segs[segs.len() - 1])
                                && let Some(why) = self.param_slot_written(at, e, t)
                            {
                                return Err(why);
                            }
                            let t = self.decls.name(t);
                            return Err(self.defect(
                                p.origin,
                                format!("not yet elaborated: an index of {t} in a place"),
                            ));
                        }
                    };
                    let base_read = read_of(place.clone());
                    let base_at = self.indexed_base(p, e.origin.span.start);
                    let base_text = self.text(base_at).to_owned();
                    let base_text = base_text.as_str();
                    let iv = self.synth(e);
                    match self.index_value(iv, &base_read, base_text, len, p.origin) {
                        Val::Typed(ix) => place = place.index(ix, elem),
                        // The element's type does not depend on the index, so
                        // a value stored there is still judged against it
                        // (part 12 ▸ Unknown is poison; review rv76 F4).
                        Val::Unknown { why, origin } => {
                            let ix = self.error_expr(origin, why);
                            place = place.index(ix, elem);
                        }
                        v => {
                            return Err(self.defect(v.origin(), "an index left untyped".to_owned()));
                        }
                    }
                }
            }
        }
        if let Some(why) = refused {
            return Err(why);
        }
        if write && segs.iter().all(|s| !matches!(s, Seg::OptField(_))) {
            self.binding_written(p.origin, &guard, &text)?;
        }
        Ok(place)
    }

    /// The receiver of a mutating ring method in an expression
    /// (`take(r.pop() ?? 0)`), typed as a read and judged here as a write:
    /// D-PARAM-READONLY or D-LET-REASSIGNED where the write lands on the
    /// binding, spanning the receiver as ring_method.rs ▸ ring_write does.
    /// A ring reached through an actor reference is the actor's
    /// (`PlaceBase::ActorField`), which any binding may change.
    pub(super) fn receiver_written(&mut self, place: &IrPlace, at: Origin) -> Result<(), Reported> {
        let text = self.text(at).to_owned();
        let guard = match &place.base {
            IrBase::Name(Name::Param(ParamIx(i))) => {
                match self.frame.param_names.get(*i as usize) {
                    Some((name, false)) => match self.frame.params.get(*i as usize) {
                        Some(ty) => Guard::Param {
                            name: name.clone(),
                            ty: ty.clone(),
                        },
                        None => Guard::None,
                    },
                    _ => Guard::None,
                }
            }
            IrBase::Name(Name::Local(LocalSlot(s)))
                if self.frame.fixed.contains(&super::super::resolve::Slot(*s)) =>
            {
                let name = text
                    .split(|c: char| !(c.is_alphanumeric() || c == '_'))
                    .next()
                    .unwrap_or("")
                    .to_owned();
                let decl = self.local_let(super::super::resolve::Slot(*s));
                Guard::Let(name, decl)
            }
            _ => Guard::None,
        };
        self.binding_written(at, &guard, &text)
    }

    /// D-ROM-WRITE at place `p` (its text `text`), through a row of
    /// `table`. Where the row is a local's own value (`at_base`), the remedy
    /// names the record the local can hold a copy of instead (question 330;
    /// table.rs ▸ row_local_write).
    #[inline(never)]
    fn rom_write(
        &mut self,
        p: &Place<'a>,
        text: &str,
        table: ldh_ir::ast::TableId,
        at_base: bool,
    ) -> Reported {
        let d = self.catalog(Code::RomWrite, p.origin, &[("place", text)]);
        let record = self.decls.row_record(table).filter(|_| at_base);
        let d = match (record, p.base) {
            (Some(r), super::super::tree::PlaceBase::Name(id)) => {
                let row = self.decls.name(&Type::Record(r));
                let name = id.text;
                d.with_remedy(format!(
                    "write var {name}: {row} where {name} is declared, so it holds a copy of the \
                     row"
                ))
            }
            _ => d,
        };
        self.report(d)
    }

    /// Field `name` of a place's value of type `recv`.
    fn place_field(
        &mut self,
        recv: &Type,
        name: &str,
        span: ldh_ir::ast::Span,
        at: Origin,
    ) -> Result<PlaceField, Reported> {
        if let Some(why) = self.spriteless_look(recv, name, at) {
            return Err(why);
        }
        match self.decls.field(recv, name) {
            Some(super::fields::Found {
                ix,
                ty: Some(ty),
                marked,
                ..
            }) => Ok(PlaceField { ix, ty, marked }),
            Some(found) => Err(self.untyped_field(found.declared, name, at)),
            None => {
                let ty = self.decls.name(recv);
                let near = match self.decls.field_names(recv) {
                    Some(ms) => crate::nearest::closest(name, ms.iter().copied())
                        .into_iter()
                        .map(|m| format!("{ty}.{m}"))
                        .collect(),
                    None => Vec::new(),
                };
                let _ = span;
                Err(self.unknown_named(&format!("{ty}.{name}"), &near, at))
            }
        }
    }

    /// D-OPTIONAL-RESULT where `&p`, lent to `callee` (`written` arguments
    /// as written), reaches through a chain (`bump8(&wk?.hp)`): nothing is
    /// there to lend when the chain is none, and the remedy is the
    /// unwrapped lend, worded as chain_misuse.rs ▸ lent_through_chain.
    /// None where `p` has no `?.`.
    pub(super) fn lent_through_chain(
        &mut self,
        p: &Place<'a>,
        callee: &str,
        written: usize,
    ) -> Option<Reported> {
        if !p.segs.iter().any(|s| matches!(s, Seg::OptField(_))) {
            return None;
        }
        let text = self.text(p.origin);
        let at = text.find("?.")?;
        let (base, rest) = (text[..at].trim_end(), &text[at + 2..]);
        let simple = base.chars().all(|c| c.is_alphanumeric() || c == '_');
        // A binder fresh in the item, as chain_misuse.rs names it (review
        // rv64b F8).
        let fresh = self.fresh_at(p.origin, "s");
        let (bind, name) = if simple {
            (format!("if let {base}"), base)
        } else {
            (format!("if let {fresh} = {base}"), fresh.as_str())
        };
        let more = if written > 1 { ", …" } else { "" };
        let lent = format!("lent to {callee}");
        let d = self
            .catalog(
                Code::OptionalResult,
                p.origin,
                &[
                    ("value", text),
                    ("use", &lent),
                    ("default", "0"),
                    ("name", name),
                ],
            )
            .with_remedy(format!(
                "unwrap it: {bind} {{ {callee}(&{name}.{rest}{more}) }}"
            ));
        Some(self.report(d))
    }

    /// The origin of what place `p` indexes at the index starting at
    /// `index`: its text up to the `[`. The tree drops an index's
    /// parentheses, so `index` may start past `(`s (`k[(1)]`, review rv68a
    /// F2): the `[` is the last one before it.
    fn indexed_base(&self, p: &Place<'a>, index: u32) -> ldh_ir::ast::Origin {
        let src = self.files[p.origin.file.0 as usize].source();
        let start = p.origin.span.start;
        let upto = &src[start as usize..index as usize];
        let base = upto[..upto.rfind('[').unwrap_or(upto.len())].trim_end();
        let mut at = p.origin;
        at.span.end = start + base.len() as u32;
        at
    }

    /// The source of place `p` up to byte `end`.
    fn place_text_upto(&self, p: &Place<'a>, end: u32) -> String {
        let src = self.files[p.origin.file.0 as usize].source();
        src[p.origin.span.start as usize..end as usize]
            .trim()
            .to_owned()
    }
}

struct PlaceField {
    ix: ldh_ir::ast::FieldIx,
    ty: Type,
    marked: bool,
}

/// The value a place holds, read: the actor reference a field write goes
/// through, a ring a method reads.
pub(super) fn read_of(place: IrPlace) -> Typed {
    use ldh_ir::ast::PlaceSeg;
    let IrPlace {
        ty,
        origin,
        base,
        segs,
    } = place;
    // Each segment's base type is the read before it; the last read is
    // the place's own type.
    let mut tys: Vec<Type> = segs
        .iter()
        .map(|s| match s {
            PlaceSeg::Field { base_ty, .. } | PlaceSeg::Index { base_ty, .. } => base_ty.clone(),
        })
        .collect();
    tys.push(ty);
    let mut tys = tys.into_iter();
    let first = tys.next().expect("a base type");
    let mut e = match base {
        IrBase::Name(n) => Typed {
            ty: first,
            origin,
            kind: TKind::Name(n),
        },
        IrBase::ActorField { actor, field } => Typed {
            ty: first,
            origin,
            kind: TKind::Field { base: actor, field },
        },
    };
    for (seg, ty) in segs.into_iter().zip(tys) {
        let kind = match seg {
            PlaceSeg::Field { field, .. } => TKind::Field {
                base: Box::new(e),
                field,
            },
            PlaceSeg::Index { index, .. } => TKind::Index {
                base: Box::new(e),
                index,
            },
        };
        e = Typed { ty, origin, kind };
    }
    e
}
