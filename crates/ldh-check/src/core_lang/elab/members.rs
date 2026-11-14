//! Member reads (design part 12 ▸ The typed AST 3: member resolution needs
//! the receiver's type, so it happens inside `check`): `e.f` on a record,
//! vector, row, actor reference or array (its `len`), `D.m` on an enum,
//! union, table or single kind (`K.field` through K's one live slot,
//! 03:44), and a button of `held`, `pressed` or `released`. Behavior and
//! wording are today's (members.rs, field_names.rs, array_members.rs,
//! implicit.rs ▸ unknown_member). A `.` after a chain's link continues the
//! chain: the member when present, made optional (optional_chain.rs).

use ldh_diag::{Code, Diagnostic};
use ldh_ir::ast::{
    ButtonSet, Expr as Typed, ExprKind as TKind, Name, Origin, Span, TableId, Type, VariantIx,
};
use ldh_tables::Value;

use super::super::resolve::Res;
use super::super::tree::{Expr, ExprKind, Ident};
use super::{Elab, Reported, Val};
use crate::builtins;
use crate::symbols::Def;

impl<'a> Elab<'a, '_> {
    /// `base.f` read as a value.
    #[inline(never)]
    pub(super) fn field_read(&mut self, origin: Origin, base: &Expr<'a>, f: Ident<'a>) -> Val {
        if let Some(v) = self.declared_member(origin, base, f) {
            return v;
        }
        let b = self.synth(base);
        let b = self.settle(b);
        self.member_of(origin, b, base, f)
    }

    /// `base.f` where `base` names a declaration, a built-in or a std
    /// module's declaration rather than a value; None otherwise. Out of
    /// line: `field_read` is on the nested-expression recursion, and this
    /// one's temporaries would grow its frame (project/gotchas.md).
    #[inline(never)]
    fn declared_member(&mut self, origin: Origin, base: &Expr<'a>, f: Ident<'a>) -> Option<Val> {
        if let ExprKind::Name(n) = &base.kind
            && let Some(&res) = self.names.by_origin.get(&base.origin)
        {
            match res {
                Res::Item(Def::Module) => {
                    self.resolved(base.origin, res);
                    return Some(self.std_value(origin, base, f));
                }
                // A declared pool is a value (names.rs), read as one.
                Res::Item(def) if !matches!(def, Def::Var | Def::Const | Def::Pool) => {
                    self.resolved(base.origin, res);
                    let (n, def) = self.imported_member(n).unwrap_or((*n, def));
                    return Some(self.decl_member(origin, base.origin, n, def, f));
                }
                Res::Builtin if builtins::INPUTS.contains(n) => {
                    self.resolved(base.origin, res);
                    return Some(self.button(origin, base.origin, n, f));
                }
                // A member of a built-in that is no value alone (rulings ▸
                // Sixty-second round 5).
                Res::Builtin if matches!(*n, "oam" | "bg") => {
                    self.resolved(base.origin, res);
                    self.record(base.origin, &super::Work::Unknown);
                    let at = ident_origin(origin, f.span);
                    if *n == "oam" {
                        return Some(self.oam_member(origin, at, f.text));
                    }
                    return Some(self.bg_member(origin, at, f.text));
                }
                _ => {}
            }
        }
        // `m.E.member`: a member of a std module's declaration.
        if let ExprKind::Field(inner, d) = &base.kind
            && let Some((q, def)) = self.std_member_of(inner, d.text)
            && !matches!(def, Def::Var | Def::Const)
        {
            self.resolved(inner.origin, Res::Item(Def::Module));
            return Some(self.decl_member(origin, base.origin, q, def, f));
        }
        // `lead.Hat.narrow`: a variant of a part's enum.
        if let ExprKind::Field(inner, d) = &base.kind {
            return self.part_variant(origin, inner, d.text, f);
        }
        None
    }

    /// Member `f` of value `b`, the value of `base`.
    fn member_of(&mut self, origin: Origin, b: Val, base: &Expr<'a>, f: Ident<'a>) -> Val {
        let e = match b {
            Val::Typed(e) => e,
            Val::Unknown { why, .. } => return Val::unknown(origin, why),
            v => {
                let why = self.defect(v.origin(), "a receiver left untyped".to_owned());
                return Val::unknown(origin, why);
            }
        };
        let chained = self.chained_at(origin, base);
        let recv = match (&e.ty, chained) {
            (Type::Optional(inner), true) => (**inner).clone(),
            // `b.alive` with `b: Ball?` is a test, no access (03 ▸ Optional
            // references; optional_judge.rs ▸ of_field_expr): false for
            // none, as for a reference that names no live actor.
            (Type::Optional(inner), false)
                if f.text == "alive" && matches!(**inner, Type::Kind(_) | Type::Protocol(_)) =>
            {
                return Val::Typed(Typed {
                    ty: Type::BOOL,
                    origin,
                    kind: TKind::Alive(Box::new(e)),
                });
            }
            (Type::Optional(inner), false) => {
                // `wk.hp` with `wk: Walker?`: only `if let` and `guard let`
                // unwrap, into a plain reference (rulings ▸ Seventy-sixth
                // round 1), so this read is through what may be none.
                let why = self.unchecked(base, inner, super::unchecked::Use::Read(f.text));
                return Val::unknown(origin, why);
            }
            (t, _) => t.clone(),
        };
        match self.member_value(origin, e, &recv, f) {
            Val::Typed(mut m) if chained => {
                m.ty = optional(m.ty);
                Val::Typed(m)
            }
            v => v,
        }
    }

    /// Member `f` of `e`, read as a value of type `recv`.
    pub(super) fn member_value(
        &mut self,
        origin: Origin,
        e: Typed,
        recv: &Type,
        f: Ident<'a>,
    ) -> Val {
        match self.member_type(origin, recv, &e, f) {
            Ok((kind, ty)) => Val::Typed(Typed {
                ty,
                origin,
                kind: kind(Box::new(e)),
            }),
            Err(why) => Val::unknown(origin, why),
        }
    }

    /// The node and type of member `f` of a value of type `recv` (`e`'s,
    /// unwrapped where `e` is a chain's link).
    #[allow(clippy::type_complexity)]
    fn member_type(
        &mut self,
        origin: Origin,
        recv: &Type,
        e: &Typed,
        f: Ident<'a>,
    ) -> Result<(Box<dyn FnOnce(Box<Typed>) -> TKind>, Type), Reported> {
        let at = ident_origin(origin, f.span);
        match recv {
            Type::Array(_, n) if f.text == crate::array_members::LEN => {
                let (s, n) = (len_scalar(*n), i64::from(*n));
                // A constant (03 ▸ Arrays): the base is not evaluated.
                Ok((
                    Box::new(move |_| TKind::Const(Value::new(n, s))),
                    Type::Scalar(s),
                ))
            }
            Type::Array(..) => {
                let written = self.text(e.origin);
                let near = crate::nearest::closest(f.text, [crate::array_members::LEN].into_iter())
                    .into_iter()
                    .map(|m| format!("{written}.{m}"))
                    .collect::<Vec<_>>();
                Err(self.unknown_named(&format!("{written}.{}", f.text), &near, at))
            }
            Type::Kind(_) | Type::Protocol(_) if f.text == "alive" => {
                Ok((Box::new(TKind::Alive), Type::BOOL))
            }
            _ if let Some(m) = Self::pool_member(recv, f.text) => Ok(m),
            Type::Pool(_) | Type::ProtocolPool(_) => Err(self.pool_no_member(e.origin, f, at)),
            _ => self.field_of(recv, f, at),
        }
    }

    /// Field `f` of a value of type `recv`: D-UNKNOWN-NAME where `recv`'s
    /// members are all known and none is `f`.
    #[allow(clippy::type_complexity)]
    fn field_of(
        &mut self,
        recv: &Type,
        f: Ident<'a>,
        at: Origin,
    ) -> Result<(Box<dyn FnOnce(Box<Typed>) -> TKind>, Type), Reported> {
        if let Some(why) = self.spriteless_look(recv, f.text, at) {
            return Err(why);
        }
        match self.decls.field(recv, f.text) {
            Some(found) => match found.ty {
                Some(ty) => {
                    let field = found.ix;
                    Ok((Box::new(move |base| TKind::Field { base, field }), ty))
                }
                None => Err(self.defect(
                    at,
                    format!(
                        "no type for the root Actor field {} (part 12 ▸ open)",
                        f.text
                    ),
                )),
            },
            None => match self.decls.field_names(recv) {
                Some(members) => {
                    let ty = self.decls.name(recv);
                    let near = crate::nearest::closest(f.text, members.iter().copied())
                        .into_iter()
                        .map(|m| format!("{ty}.{m}"))
                        .collect::<Vec<_>>();
                    Err(self.unknown_named(&format!("{ty}.{}", f.text), &near, at))
                }
                None => Err(self.defect(
                    at,
                    format!(
                        "not yet elaborated: member {} of {}",
                        f.text,
                        self.decls.name(recv)
                    ),
                )),
            },
        }
    }

    /// `D.m`, D a declaration's name (not a `var` or `let`).
    fn decl_member(
        &mut self,
        origin: Origin,
        base: Origin,
        d: &str,
        def: Def,
        m: Ident<'a>,
    ) -> Val {
        let at = ident_origin(origin, m.span);
        let typed = |ty: Type, kind: TKind| Val::Typed(Typed { ty, origin, kind });
        match def {
            Def::Enum => {
                let Some(id) = self.decls.enums.id(d) else {
                    return self.no_id(origin, d);
                };
                // The built-in `Dir` is its own type wherever it is written
                // (decls.rs ▸ the type of `Ty::Enum("Dir")`).
                let ty = if d == "Dir" {
                    Type::Dir
                } else {
                    Type::Enum(ldh_ir::ast::EnumId(id))
                };
                match self.decls.member(&ty, m.text) {
                    Some(ix) => typed(ty, TKind::Member(ix)),
                    None => self.no_member(&ty, d, m, at),
                }
            }
            Def::Union => {
                let Some(id) = self.decls.unions.id(d) else {
                    return self.no_id(origin, d);
                };
                let ty = Type::Union(ldh_ir::ast::UnionId(id));
                match self.decls.variant(&ty, m.text) {
                    Some((ix, fields)) if fields.is_empty() => typed(ty, variant(ix)),
                    Some(_) => {
                        let why = self.defect(
                            origin,
                            "not yet elaborated: a payload variant named without its payload"
                                .to_owned(),
                        );
                        Val::unknown(origin, why)
                    }
                    None => self.no_member(&ty, d, m, at),
                }
            }
            Def::Table => self.table_member(origin, d, m, at),
            Def::Kind => self.single_member(origin, base, d, m),
            Def::Scene => self.scene_value(origin, d, m, at),
            Def::Rng | Def::Raster => self.no_value_member((origin, base), d, def, m),
            Def::Asset(crate::ty::AssetKind::Map) => self.map_member(origin, d, m),
            Def::Asset(k @ (crate::ty::AssetKind::Sprite | crate::ty::AssetKind::Tiles)) => {
                self.asset_member(origin, d, k, m, at)
            }
            _ => {
                let why = self.defect(
                    origin,
                    format!("not yet elaborated: a member of {d}, a {def:?}"),
                );
                Val::unknown(origin, why)
            }
        }
    }

    /// `t.len` or `t.ROW` on table `t`.
    fn table_member(&mut self, origin: Origin, d: &str, m: Ident<'a>, at: Origin) -> Val {
        let Some(id) = self.decls.tables.id(d).map(TableId) else {
            return self.no_id(origin, d);
        };
        let rows = self.decls.syms.tables.get(d).and_then(|t| t.rows);
        if m.text == crate::array_members::LEN {
            // A table whose rows are not known has no length to fold, which
            // is the checker's fault, never a silent 0 (review rv46).
            let Some(rows) = rows else {
                let why = self.defect(origin, format!("{d}.len of a table with no known rows"));
                return Val::unknown(origin, why);
            };
            let s = len_scalar(rows);
            return Val::Typed(Typed {
                ty: Type::Scalar(s),
                origin,
                kind: TKind::Const(Value::new(i64::from(rows), s)),
            });
        }
        match (self.decls.row(id, m.text), self.decls.row_type(id)) {
            (Some(ix), Some(ty)) => Val::Typed(Typed {
                ty,
                origin,
                kind: TKind::Row(id, ix),
            }),
            _ => {
                let names = self
                    .decls
                    .syms
                    .tables
                    .get(d)
                    .map(|t| t.names.clone())
                    .unwrap_or_default();
                let why = self.unknown_among(d, &names, m, at);
                Val::unknown(origin, why)
            }
        }
    }

    /// `K.field` or `K.alive` for kind `K` (03:44): a read through its one
    /// live slot; D-NOT-SINGLE-KIND for a kind with a pool. Whether the
    /// read is guarded (D-SINGLE-KIND-UNGUARDED) is the flow walk's.
    fn single_member(&mut self, origin: Origin, base: Origin, k: &str, m: Ident<'a>) -> Val {
        let Some(id) = self.decls.kinds.id(k).map(ldh_ir::ast::KindId) else {
            return self.no_id(origin, k);
        };
        let ty = Type::Kind(id);
        let slot = Typed {
            ty: ty.clone(),
            origin: base,
            kind: TKind::Name(Name::Single(id)),
        };
        if m.text != "alive"
            && let Some(pool) = self.decls.syms.kinds.get(k).and_then(|s| s.pool)
        {
            // Spanning the kind, as today (members.rs ▸ single_kind).
            let d = self.catalog(
                Code::NotSingleKind,
                base,
                &[("kind", k), ("field", m.text), ("pool", pool)],
            );
            let why = self.report(d);
            return Val::unknown(origin, why);
        }
        self.member_value(origin, slot, &ty, m)
    }

    /// `held.left`: a button's state, a `bool`; D-UNKNOWN-NAME for one the
    /// pad lacks.
    fn button(&mut self, origin: Origin, base: Origin, set: &str, b: Ident<'a>) -> Val {
        self.record(base, &super::Work::Unknown);
        let set_kind = match set {
            "held" => ButtonSet::Held,
            "pressed" => ButtonSet::Pressed,
            _ => ButtonSet::Released,
        };
        match button_named(b.text) {
            Some(button) => Val::Typed(Typed {
                ty: Type::BOOL,
                origin,
                kind: TKind::Button {
                    set: set_kind,
                    button,
                },
            }),
            None => {
                let at = ident_origin(origin, b.span);
                let near = crate::nearest::closest(b.text, builtins::BUTTONS.iter().copied())
                    .into_iter()
                    .map(|m| format!("{set}.{m}"))
                    .collect::<Vec<_>>();
                let why = self.unknown_named(&format!("{set}.{}", b.text), &near, at);
                Val::unknown(origin, why)
            }
        }
    }

    /// D-UNKNOWN-NAME for member `m` of enum or union type `ty` (written
    /// `d`), with the nearest members (implicit.rs ▸ unknown_member).
    pub(super) fn no_member(&mut self, ty: &Type, d: &str, m: Ident<'a>, at: Origin) -> Val {
        let names = match ty {
            Type::Union(_) | Type::Choice => self.decls.variant_names(ty),
            Type::Row(t, _) => self
                .decls
                .syms
                .tables
                .get(self.decls.tables.name(t.0))
                .map(|s| s.names.clone())
                .unwrap_or_default(),
            _ => self.decls.member_names(ty),
        };
        let why = self.unknown_among(d, &names, m, at);
        Val::unknown(at, why)
    }

    fn unknown_among(&mut self, d: &str, names: &[&str], m: Ident<'a>, at: Origin) -> Reported {
        let near = crate::nearest::closest(m.text, names.iter().copied())
            .into_iter()
            .map(|n| format!("{d}.{n}"))
            .collect::<Vec<_>>();
        self.unknown_named(&format!("{d}.{}", m.text), &near, at)
    }

    /// D-UNKNOWN-NAME for `name` at `at`, with 08's first wording where a
    /// nearest name is offered (nearest.rs ▸ report_unknown).
    pub(super) fn unknown_named(&mut self, name: &str, near: &[String], at: Origin) -> Reported {
        let d = if near.is_empty() {
            self.catalog_also(Code::UnknownName, at, &[("name", name)])
        } else {
            let joined = near.join(", ");
            Diagnostic::from_catalog(
                Code::UnknownName,
                self.span(at.file.0, at.span),
                &[("name", name), ("nearest", &joined)],
            )
            .expect("08's template for D-UNKNOWN-NAME")
        };
        self.report(d)
    }

    /// D-UNKNOWN-NAME for `.member` at `at` where `ty`, a known type with
    /// no members, is expected, with the remedy today's checker gives
    /// (nearest.rs ▸ memberless_remedy; review rv60 S4).
    pub(super) fn memberless(&mut self, ty: &str, member: &str, at: Origin) -> Reported {
        let name = format!("{ty}.{member}");
        let d = self
            .catalog_also(Code::UnknownName, at, &[("name", &name)])
            .with_remedy(crate::nearest::memberless_remedy(ty, member));
        self.report(d)
    }

    fn no_id(&mut self, origin: Origin, d: &str) -> Val {
        let why = self.defect(origin, format!("no id for the declaration {d}"));
        Val::unknown(origin, why)
    }
}

/// The button named `name` (builtins.rs ▸ BUTTONS).
fn button_named(name: &str) -> Option<ldh_ir::Button> {
    use ldh_ir::Button;
    Some(match name {
        "a" => Button::A,
        "b" => Button::B,
        "select" => Button::Select,
        "start" => Button::Start,
        "right" => Button::Right,
        "left" => Button::Left,
        "up" => Button::Up,
        "down" => Button::Down,
        _ => return None,
    })
}

/// A variant with no payload.
fn variant(ix: VariantIx) -> TKind {
    TKind::Variant {
        variant: ix,
        payload: Vec::new(),
    }
}

/// `t` made optional, unless it already is (a chain's value is one
/// optional, however many links).
pub(super) fn optional(t: Type) -> Type {
    match t {
        Type::Optional(_) => t,
        t => Type::Optional(Box::new(t)),
    }
}

/// The type of `len` of `n` elements: a `u8` up to 255, a `u16` past
/// (array_members.rs ▸ len_ty).
fn len_scalar(n: u32) -> ldh_tables::Scalar {
    if n <= 255 {
        ldh_tables::Scalar::U8
    } else {
        ldh_tables::Scalar::U16
    }
}

/// The origin of a name token at `span` inside the node at `origin`.
pub(super) fn ident_origin(origin: Origin, span: Span) -> Origin {
    Origin { span, ..origin }
}
