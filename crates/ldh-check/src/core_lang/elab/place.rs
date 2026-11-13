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
    BuiltinValue, Expr as Typed, ExprKind as TKind, LocalSlot, Name, Origin, ParamIx,
    Place as IrPlace, PlaceBase as IrBase, Type,
};

use super::super::resolve::Res;
use super::super::tree::{Place, PlaceBase, Seg};
use super::work::Upstream;
use super::{Elab, Reported, Site, Val};
use crate::symbols::Def;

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

/// A place's base as resolved, with what judges writing it.
struct Base {
    place: IrPlace,
    /// The binding a write to it alone (no actor between) would change, as
    /// D-LET-REASSIGNED or D-PARAM-READONLY name it.
    guard: Guard,
}

#[derive(Clone)]
enum Guard {
    None,
    Let(String),
    Param { name: String, ty: Type },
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
        let mut rom = false;
        for seg in segs {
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
                        Type::Row(..) if write && !rom => {
                            let d = self.catalog(Code::RomWrite, p.origin, &[("place", &text)]);
                            return Err(self.report(d));
                        }
                        // `wk.hp = 1` with `wk: Walker?`: D-OPTIONAL-UNCHECKED
                        // is the flow walk's, as for a read (members.rs ▸
                        // member_of), never a confident D-UNKNOWN-NAME.
                        Type::Optional(_) => {
                            return Err(self.defect(
                                at,
                                "a field written through an optional reference: flow \
                                 narrowing is not elaborated"
                                    .to_owned(),
                            ));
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
                            let t = self.decls.name(t);
                            return Err(self.defect(
                                p.origin,
                                format!("not yet elaborated: an index of {t} in a place"),
                            ));
                        }
                    };
                    let base_read = read_of(place.clone());
                    let base_text = self.place_text_upto(p, e.origin.span.start);
                    let base_text = base_text.trim_end().trim_end_matches('[').trim_end();
                    let iv = self.synth(e);
                    match self.index_value(iv, &base_read, base_text, len, p.origin) {
                        Val::Typed(ix) => place = place.index(ix, elem),
                        Val::Unknown { why, .. } => return Err(why),
                        v => {
                            return Err(self.defect(v.origin(), "an index left untyped".to_owned()));
                        }
                    }
                }
            }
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
                Guard::Let(name)
            }
            _ => Guard::None,
        };
        self.binding_written(at, &guard, &text)
    }

    /// D-LET-REASSIGNED or D-PARAM-READONLY where the write lands on a
    /// `let`, a binder or a read-only parameter.
    fn binding_written(&mut self, at: Origin, guard: &Guard, text: &str) -> Result<(), Reported> {
        match guard {
            Guard::None => Ok(()),
            Guard::Let(name) => {
                let d = self.catalog(Code::LetReassigned, at, &[("name", name)]);
                Err(self.report(d))
            }
            Guard::Param { name, ty } => {
                let ty = self.decls.name(ty);
                let callable = self.frame.callable.clone();
                let d = self.catalog(
                    Code::ParamReadonly,
                    at,
                    &[
                        ("param", name),
                        ("callable", &callable),
                        ("place", text),
                        ("ty", &ty),
                    ],
                );
                Err(self.report(d))
            }
        }
    }

    /// The place's base, resolved and typed.
    fn place_base(
        &mut self,
        p: &Place<'a>,
        n: usize,
        write: bool,
        text: &str,
    ) -> Result<Base, Reported> {
        let name = match p.base {
            PlaceBase::Name(id) => id.text,
            PlaceBase::Temp(_) => "<temp>",
            PlaceBase::Missing => return Err(Reported::upstream(Upstream::Parser)),
        };
        let Some(&res) = self.names.by_origin.get(&p.origin) else {
            let Val::Unknown { why, .. } = self.name(name, p.origin) else {
                unreachable!("an unresolved name is Unknown")
            };
            return Err(why);
        };
        self.resolved(p.origin, res);
        let base = |ty: Type, n: Name, guard: Guard| Base {
            place: IrPlace::base(ty, p.origin, IrBase::Name(n)),
            guard,
        };
        let missing = |e: &mut Self| e.defect(p.origin, format!("no type for {name}"));
        // A name an `if let` or `guard let` narrowed is its binder, a `let`.
        if let Some((slot, ty)) = self.narrowed_as(res) {
            return Ok(base(ty, Name::Local(slot), Guard::Let(name.to_owned())));
        }
        let b = match res {
            Res::Local(s) | Res::Temp(s) => {
                let Some(ty) = self.frame.locals.get(&s).cloned() else {
                    return Err(self.literal_poisoned(res).unwrap_or_else(|| missing(self)));
                };
                let guard = if self.frame.fixed.contains(&s) {
                    Guard::Let(name.to_owned())
                } else {
                    Guard::None
                };
                base(ty, Name::Local(LocalSlot(s.0)), guard)
            }
            Res::Param(i) => {
                let Some(ty) = self.frame.params.get(i as usize).cloned() else {
                    return Err(missing(self));
                };
                let inout = self
                    .frame
                    .param_names
                    .get(i as usize)
                    .is_some_and(|(_, inout)| *inout);
                let guard = if inout {
                    Guard::None
                } else {
                    Guard::Param {
                        name: name.to_owned(),
                        ty: ty.clone(),
                    }
                };
                base(ty, Name::Param(ParamIx(i)), guard)
            }
            Res::Item(Def::Var) | Res::Item(Def::Const) => {
                let Some((g, ty)) = self.decls.global(name) else {
                    return Err(missing(self));
                };
                let guard = if res == Res::Item(Def::Const) {
                    Guard::Let(name.to_owned())
                } else {
                    Guard::None
                };
                base(ty, Name::Global(g), guard)
            }
            Res::Item(Def::Table) if write && n > 0 => {
                let d = self.catalog(Code::RomWrite, p.origin, &[("place", text)]);
                return Err(self.report(d));
            }
            // `Walker = one`: writing a single kind's slot itself, which no
            // ruling gives a meaning and today's checker accepts (review
            // rv46): the checker's fault, never a silent write.
            Res::Item(Def::Kind) if write && n == 0 => {
                return Err(self.defect(
                    p.origin,
                    format!("not yet elaborated: a write to the single kind {name} itself"),
                ));
            }
            Res::Item(Def::Kind) => {
                let Some(k) = self.decls.kinds.id(name).map(ldh_ir::ast::KindId) else {
                    return Err(missing(self));
                };
                base(Type::Kind(k), Name::Single(k), Guard::None)
            }
            Res::Builtin if name == "camera" => {
                base(Type::V2, Name::Builtin(BuiltinValue::Camera), Guard::None)
            }
            Res::Builtin if write && n == 0 && crate::builtins::READ_ONLY.contains(&name) => {
                let d = self.catalog(Code::BuiltinReadonly, p.origin, &[("place", name)]);
                return Err(self.report(d));
            }
            Res::OwnerField | Res::ActorField | Res::SelfActor => {
                let (n, ty) = self.owner_name(name, res, p.origin)?;
                base(ty, n, Guard::None)
            }
            Res::Unknown => return Err(Reported::upstream(Upstream::Resolver)),
            _ => {
                return Err(self.defect(p.origin, format!("not yet elaborated: the place {name}")));
            }
        };
        self.record(p.origin, &super::Work::Known(b.place.ty.clone()));
        Ok(b)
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
            }) => Ok(PlaceField { ix, ty, marked }),
            Some(_) => Err(self.defect(at, format!("no type for the root Actor field {name}"))),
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
        let (bind, name) = if simple {
            (format!("if let {base}"), base)
        } else {
            (format!("if let s = {base}"), "s")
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
