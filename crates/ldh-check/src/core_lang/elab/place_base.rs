//! A place's base (place.rs ▸ `place`): the name it starts from, resolved
//! and typed, and the binding a write to it alone would change, which
//! D-LET-REASSIGNED and D-PARAM-READONLY judge.

use ldh_diag::Code;
use ldh_ir::ast::{
    BuiltinValue, LocalSlot, Name, Origin, ParamIx, Place as IrPlace, PlaceBase as IrBase,
    RegisterIx, Type,
};

use super::super::resolve::Res;
use super::super::tree::{Place, PlaceBase, Seg};
use super::let_reassigned::LetDecl;
use super::work::Upstream;
use super::{Elab, Reported, Val};
use crate::symbols::Def;

/// A place's base as resolved, with what judges writing it.
pub(super) struct Base {
    pub place: IrPlace,
    /// The binding a write to it alone (no actor between) would change, as
    /// D-LET-REASSIGNED or D-PARAM-READONLY name it.
    pub guard: Guard,
    /// How many of the place's segments the base took (`Level.won`'s one).
    pub skip: usize,
    /// An error at the base that the segments are still typed after, so
    /// their own faults are reported and the side tables filled
    /// (D-NOT-SINGLE-KIND: the flow walk's D-OPTIONAL-UNCHECKED at
    /// `Ball.mate.hp` reads the base's type there).
    pub refused: Option<Reported>,
}

#[derive(Clone)]
pub(super) enum Guard {
    None,
    /// A `let`, with the statement or top-level item that declares it
    /// where a `let` of one name does (D-LET-REASSIGNED's fix).
    Let(String, Option<LetDecl>),
    /// A name an `if let` or `guard let` unwrapped, a `let` (rulings ▸
    /// Seventy-eighth round 1), by where its clause names it.
    Unwrapped(String, Origin),
    Param {
        name: String,
        ty: Type,
    },
}

impl<'a> Elab<'a, '_> {
    /// D-LET-REASSIGNED or D-PARAM-READONLY where the write lands on a
    /// `let`, a binder or a read-only parameter.
    pub(super) fn binding_written(
        &mut self,
        at: Origin,
        guard: &Guard,
        text: &str,
    ) -> Result<(), Reported> {
        match guard {
            Guard::None => Ok(()),
            Guard::Let(name, decl) => {
                let d = self.let_reassigned(name, at, *decl);
                Err(self.report(d))
            }
            Guard::Unwrapped(name, clause) => {
                let file = clause.file.0 as usize;
                let p = &self.files[file];
                let guard =
                    crate::optional_remedy::unwrapped_by_guard(p, clause.span.start as usize);
                let binder = self.fresh_at(at, crate::optional_remedy::rebind_name(name));
                let remedy = crate::optional_remedy::unwrapped_reassigned(name, guard, &binder);
                let d = self.let_reassigned_with(name, at, remedy);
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
                let d = match crate::inout_suggestion::edits(self.files, &callable, name) {
                    Some(edits) => edits
                        .into_iter()
                        .try_fold(d.clone(), |d, (f, at, text)| {
                            d.with_suggestion(self.files[f].span(at, at), "", text)
                        })
                        .unwrap_or(d),
                    None => d,
                };
                Err(self.report(d))
            }
        }
    }

    /// The declared type of the binding `place` names whole, where an `if
    /// let` or `guard let` unwrapped it here: an optional, whose binder
    /// reads as the plain reference.
    pub(super) fn unwrapped_binding_type(&self, place: &Place<'a>) -> Option<Type> {
        if !place.segs.is_empty() {
            return None;
        }
        let res = *self.names.by_origin.get(&place.origin)?;
        self.narrowed_as(res)?;
        match res {
            Res::Local(s) => self.frame.locals.get(&s).cloned(),
            Res::Param(i) => self.frame.params.get(i as usize).cloned(),
            _ => None,
        }
    }

    /// The place's base, resolved and typed.
    pub(super) fn place_base(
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
            skip: 0,
            refused: None,
        };
        let missing = |e: &mut Self| e.defect(p.origin, format!("no type for {name}"));
        // A name an `if let` or `guard let` narrowed is its binder, a `let`.
        if let Some((slot, ty)) = self.narrowed_as(res) {
            self.unnarrowed(p.origin, &ty);
            let guard = match self.narrowed_at(res) {
                Some(clause) => Guard::Unwrapped(name.to_owned(), clause),
                None => Guard::Let(name.to_owned(), None),
            };
            return Ok(base(ty, Name::Local(slot), guard));
        }
        let b = match res {
            Res::Local(s) | Res::Temp(s) => {
                let Some(ty) = self.frame.locals.get(&s).cloned() else {
                    return Err(self.untyped_poisoned(res).unwrap_or_else(|| missing(self)));
                };
                if matches!(res, Res::Temp(_)) && std::mem::take(&mut self.chain_narrowed) {
                    self.unnarrowed(p.origin, &ty);
                    let b = base(ty, Name::Local(LocalSlot(s.0)), Guard::None);
                    return Ok(b);
                }
                let guard = if self.frame.fixed.contains(&s) {
                    Guard::Let(name.to_owned(), self.local_let(s))
                } else {
                    Guard::None
                };
                base(ty, Name::Local(LocalSlot(s.0)), guard)
            }
            Res::Param(i) => {
                let Some(ty) = self.frame.params.get(i as usize).cloned() else {
                    return Err(missing(self));
                };
                // Its written type failed: poison (Revision 65).
                if ty == Type::Error {
                    return Err(super::stmts::refused_type());
                }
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
                    // Its written type failed: poison (names.rs ▸ name_type).
                    if self.failed_global(name).is_some() {
                        return Err(super::stmts::refused_type());
                    }
                    return Err(missing(self));
                };
                let guard = if res == Res::Item(Def::Const) {
                    Guard::Let(name.to_owned(), self.top_level_let(name))
                } else {
                    Guard::None
                };
                base(ty, Name::Global(g), guard)
            }
            // `road[0] = 1`: a raster is no array (raster_index.rs).
            Res::Item(Def::Raster) if matches!(p.segs.first(), Some(Seg::Index(_))) => {
                let PlaceBase::Name(id) = p.base else {
                    unreachable!("a raster's place is named")
                };
                return Err(self.raster_indexed(self.token_origin(id.span), name));
            }
            Res::Item(def @ (Def::Rng | Def::Raster | Def::Event)) => {
                return Err(self.no_value_place(p, name, def));
            }
            // `Hp.hp = 1`: a protocol's set has no fields (no_value.rs ▸
            // no_such_member).
            Res::Item(Def::Protocol) if let Some(Seg::Field(f)) = p.segs.first() => {
                let at = super::members::ident_origin(p.origin, f.span);
                return Err(self
                    .no_such_member(name, Def::Protocol, *f, at)
                    .unwrap_or_else(|| unreachable!("a protocol's set has no members")));
            }
            // `rocks.count = 1`: the pool, whose member place.rs judges.
            // A refused pool's every use is poison (names.rs ▸ name_type).
            Res::Item(Def::Pool) if self.decls.refused_pool(name).is_some() => {
                return Err(super::stmts::refused_type());
            }
            Res::Item(Def::Pool) if matches!(p.segs.first(), Some(Seg::Field(_))) => {
                let Some((pool, k)) = self.decls.pool(name) else {
                    return Err(missing(self));
                };
                base(Type::Pool(k), Name::Pool(pool), Guard::None)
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
                let refused = self.pooled_single_place(p, n, name);
                let Some(k) = self.decls.kinds.id(name).map(ldh_ir::ast::KindId) else {
                    return Err(missing(self));
                };
                Base {
                    refused,
                    ..base(Type::Kind(k), Name::Single(k), Guard::None)
                }
            }
            // `Level.won`: the base is the scene's field, its first segment.
            Res::Item(Def::Scene) if n > 0 => {
                let Some(Seg::Field(f)) = p.segs.first() else {
                    return Err(self.defect(p.origin, format!("an index of the scene {name}")));
                };
                let at = super::members::ident_origin(p.origin, f.span);
                let (field, ty) = self.scene_field(name, *f, at)?;
                Base {
                    skip: 1,
                    ..base(ty, field, Guard::None)
                }
            }
            // `reg.scx`, `sound.fresh`: the base is the std module's global,
            // its first segment, as `m.v` read is (std_names.rs).
            Res::Item(Def::Module) if n > 0 => {
                let Some(Seg::Field(f)) = p.segs.first() else {
                    return Err(self.defect(p.origin, format!("an index of the module {name}")));
                };
                let Some((q, def @ (Def::Var | Def::Const))) =
                    self.decls.syms.std_member(name, f.text)
                else {
                    if let Some(why) = self.unknown_std_member(name, p.origin, *f) {
                        return Err(why);
                    }
                    return Err(
                        self.defect(p.origin, format!("not yet elaborated: the place {text}"))
                    );
                };
                if def == Def::Var
                    && let Some((r, access, ty)) = self.decls.register(q)
                {
                    return self.register_base(p.origin, q, r, access, ty, write);
                }
                let Some((g, ty)) = self.decls.global(q) else {
                    return Err(missing(self));
                };
                let guard = if def == Def::Const {
                    Guard::Let(q.to_owned(), None)
                } else {
                    Guard::None
                };
                Base {
                    skip: 1,
                    ..base(ty, Name::Global(g), guard)
                }
            }
            // `reg = 1`: the module itself is no place (review rv60 F4).
            Res::Item(Def::Module) => return Err(self.module_as_value(name, p.origin)),
            // `ly` after `use std.hw.gb.reg { ly }`: the register, as
            // `reg.ly` is. Another imported `var` stays the defect below.
            Res::Item(Def::Imported)
                if let Some((q, Def::Var)) = self.imported_member(name)
                    && let Some((r, access, ty)) = self.decls.register(q) =>
            {
                let b = self.register_base(p.origin, q, r, access, ty, write)?;
                return Ok(Base { skip: 0, ..b });
            }
            // `bg.pal`: the base is the background's palette.
            Res::Builtin if name == "bg" && n > 0 => {
                let Some(Seg::Field(f)) = p.segs.first() else {
                    return Err(self.defect(p.origin, "an index of bg".to_owned()));
                };
                let at = super::members::ident_origin(p.origin, f.span);
                let (field, ty) = self.bg_field(at, f.text)?;
                Base {
                    skip: 1,
                    ..base(ty, field, Guard::None)
                }
            }
            // `pad.width = 1`: a canvas's fields are read-only
            // (canvas_members.rs).
            Res::Item(Def::Asset(crate::ty::AssetKind::Canvas)) if n > 0 => {
                return match p.segs.first() {
                    Some(Seg::Field(f)) => Err(self.canvas_place(p, *f)),
                    _ => {
                        Err(self.defect(p.origin, format!("not yet elaborated: the place {name}")))
                    }
                };
            }
            // `lead.hat`: the base is the sprite's part (sprite_parts.rs).
            Res::Item(Def::Asset(crate::ty::AssetKind::Sprite | crate::ty::AssetKind::Map))
                if n > 0 =>
            {
                let found = match p.segs.first() {
                    Some(Seg::Field(f)) => {
                        let whole = (write && n == 1).then_some(text);
                        self.sprite_part_place(name, f.text, p.origin, whole)
                    }
                    _ => None,
                };
                let Some(found) = found else {
                    // `lead.Hat`, a part's enum, is a type (parts.rs).
                    if let Some(Seg::Field(f)) = p.segs.first()
                        && let Some(why) = self.part_enum_as_value(p.origin, name, *f)
                    {
                        return Err(why);
                    }
                    // `lead.pending` on a sprite without parts, or a frame
                    // or animation so named (D-PART-NAME-TAKEN's, where the
                    // sprite has parts).
                    if let Some(Seg::Field(f)) = p.segs.first()
                        && f.text == crate::parts::PENDING
                        && !self.decls.syms.sprite_look(name, f.text)
                        && self.decls.syms.sprite_member(name, f.text).is_none()
                    {
                        let at = super::members::ident_origin(p.origin, f.span);
                        return Err(self.sprite_lacks(p.origin, name, *f, at));
                    }
                    return Err(
                        self.defect(p.origin, format!("not yet elaborated: the place {name}"))
                    );
                };
                let (field, ty) = found?;
                Base {
                    skip: 1,
                    ..base(ty, field, Guard::None)
                }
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
                // A pool subscript (`bs[0].hp = 1`) is no place here yet;
                // its entry is the pool, which the flow walk reads to
                // judge the subscript (optional_place.rs).
                if let (Res::Item(Def::Pool), Some((_, k))) = (res, self.decls.pool(name)) {
                    self.record(p.origin, &super::Work::Known(Type::Pool(k)));
                    // The slot itself written (`shots[i] = none`).
                    if let (true, 1, Some(Seg::Index(ix))) = (write, n, p.segs.first()) {
                        let at = self.through_bracket(p.origin, ix.origin.span.end);
                        let kind = self.decls.name(&Type::Kind(k));
                        let text = self.text(at).to_owned();
                        return Err(self.slot_written(at, &text, (name, &kind)));
                    }
                }
                return Err(self.defect(p.origin, format!("not yet elaborated: the place {name}")));
            }
        };
        self.record(p.origin, &super::Work::Known(b.place.ty.clone()));
        Ok(b)
    }

    /// D-NOT-SINGLE-KIND where place `p`, up to its first `n` segments,
    /// is a field of kind `k` through the kind's name and `k` has a pool:
    /// the name names no one actor to read or write (03:44), though the
    /// kind has a single slot a spawn with no `in` fills (question 632 (a)). It spans the
    /// place, as the walk's did (write.rs ▸ place, before 8086af14); a
    /// read in an expression spans the kind (members.rs ▸ single_member).
    #[inline(never)]
    pub(super) fn pooled_single_place(
        &mut self,
        p: &Place<'a>,
        n: usize,
        k: &str,
    ) -> Option<Reported> {
        let Some(Seg::Field(f) | Seg::OptField(f)) = p.segs.first().filter(|_| n > 0) else {
            return None;
        };
        if f.text == "alive" {
            return None;
        }
        let pool = self.decls.syms.kinds.get(k).and_then(|s| s.named_pool())?;
        // A ring method's receiver is the place without its method.
        let origin = match p.segs.get(n - 1) {
            Some(Seg::Field(last) | Seg::OptField(last)) if n < p.segs.len() => Origin {
                span: ldh_ir::ast::Span {
                    start: p.origin.span.start,
                    end: last.span.end,
                },
                ..p.origin
            },
            _ => p.origin,
        };
        let d = self.catalog(
            Code::NotSingleKind,
            origin,
            &[("kind", k), ("field", f.text), ("pool", pool)],
        );
        Some(self.report(d))
    }

    /// `&Ball.mate?.vx`, refused for its chain before its place is typed:
    /// a pooled kind's D-NOT-SINGLE-KIND beside that refusal.
    #[inline(never)]
    pub(super) fn pooled_single_lent(&mut self, p: &Place<'a>) {
        if let PlaceBase::Name(id) = p.base
            && let Some(&Res::Item(Def::Kind)) = self.names.by_origin.get(&p.origin)
        {
            let _ = self.pooled_single_place(p, p.segs.len(), id.text);
        }
    }

    /// `reg.ly` as a place's base, std member `q`, register `r`: a write
    /// to a read-only register is D-BUILTIN-READONLY (rulings ▸
    /// Sixty-ninth round 1), worded as a read-only built-in's.
    fn register_base(
        &mut self,
        origin: Origin,
        q: &str,
        r: RegisterIx,
        access: ldh_std::reg::Access,
        ty: Type,
        write: bool,
    ) -> Result<Base, Reported> {
        if write && !access.writable() {
            let d = self.catalog(Code::BuiltinReadonly, origin, &[("place", q)]);
            return Err(self.report(d));
        }
        self.record(origin, &super::Work::Known(ty.clone()));
        Ok(Base {
            place: IrPlace::base(ty, origin, IrBase::Name(Name::Register(r))),
            guard: Guard::None,
            skip: 1,
            refused: None,
        })
    }
}
