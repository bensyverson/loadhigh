//! Members: `x.f` on a value, `D.m` on a declaration, and the single-kind
//! rules (D-SINGLE-KIND-UNGUARDED, D-NOT-SINGLE-KIND).

use ldh_diag::Code;
use ldh_syntax::ast::{Expr, FieldExpr, Name, Node};

use crate::builtins;
use crate::check::{Checker, Owner};
use crate::program::Resolution;
use crate::symbols::Def;
use crate::ty::{IntTy, Ty};

impl<'a> Checker<'a, '_> {
    /// D-SINGLE-KIND-UNGUARDED and D-NOT-SINGLE-KIND for a use of kind
    /// `kind` by name at `at`; `field` for `K.field`.
    pub fn single_kind(&mut self, kind: &str, at: Node<'a>, access: &str, field: Option<&str>) {
        let Some(sig) = self.syms.kinds.get(kind) else {
            return;
        };
        if let Some(pool) = sig.pool {
            if let Some(field) = field {
                self.report_at(
                    Code::NotSingleKind,
                    at,
                    &[("kind", kind), ("field", field), ("pool", pool)],
                );
            }
            return;
        }
        let exempt = matches!(self.owner, Owner::Test(_) | Owner::Top)
            || matches!(self.owner, Owner::Actor(k) if k == kind)
            || self.guarded.contains(&kind)
            || self.spawned.contains(&kind);
        if !exempt {
            let owner = self.label.split(',').next().unwrap_or("").to_owned();
            self.report_at(
                Code::SingleKindUnguarded,
                at,
                &[("access", access), ("owner", &owner), ("kind", kind)],
            );
        }
    }

    /// Records the single kinds whose `alive` a condition tests on every
    /// path into its block: the condition or a conjunct of it.
    pub fn collect_guards(&mut self, e: Expr<'a>) {
        match e {
            Expr::Field(f) if f.name().is_some_and(|n| n.text == "alive") => {
                if let Some(Expr::Name(n)) = f.base()
                    && let Some(name) = n.name()
                {
                    self.guarded.push(name.text);
                }
            }
            Expr::Binary(b) if b.op() == Some(ldh_syntax::ast::BinOp::And) => {
                if let Some(l) = b.lhs() {
                    self.collect_guards(l);
                }
                if let Some(r) = b.rhs() {
                    self.collect_guards(r);
                }
            }
            Expr::Paren(p) => {
                if let Some(i) = p.inner() {
                    self.collect_guards(i);
                }
            }
            _ => {}
        }
    }

    /// The type of member `name` of a value of type `base`.
    pub fn member_type(&self, base: &Ty, name: &str) -> Ty {
        let find = |fields: &[crate::symbols::FieldSig<'_>]| {
            fields.iter().find(|f| f.name == name).map(|f| f.ty.clone())
        };
        let found = match base {
            Ty::Kind(k) => self
                .syms
                .kinds
                .get(k.as_str())
                .and_then(|s| find(&s.fields))
                .or_else(|| self.kind_actor_field(k, name)),
            Ty::Protocol(p) => self
                .syms
                .protocols
                .get(p.as_str())
                .and_then(|f| find(f))
                .or_else(|| builtins::actor_field(name)),
            Ty::Record(r) => self.syms.records.get(r.as_str()).and_then(|f| find(f)),
            Ty::V2 if matches!(name, "x" | "y") => Some(Ty::Px),
            Ty::Vel2 if matches!(name, "x" | "y") => Some(Ty::Fx),
            _ => None,
        };
        // `b.alive`, every reference's test of its slot (03 ▸ Optional
        // references), so `b?.alive` is a `bool?` (review rv31 F3).
        let alive = name == "alive" && matches!(base, Ty::Kind(_) | Ty::Protocol(_));
        found
            .or_else(|| alive.then_some(Ty::Bool))
            .unwrap_or(Ty::Unknown)
    }

    /// Types `base.name`; `access` is the whole chain's text, for messages.
    pub fn field(&mut self, f: FieldExpr<'a>, access: &str) -> Ty {
        let Some(name) = f.name() else {
            return Ty::Unknown;
        };
        let base_ty = match f.base() {
            Some(Expr::Name(n)) => {
                let text = n.name().map_or("", |w| w.text);
                let shadowed = self.local(text).is_some()
                    || self.owner_field(text).is_some()
                    || text == "self";
                match (shadowed, self.syms.def(text)) {
                    (false, Some(def)) => {
                        let key = self.key(n.0);
                        self.out.resolutions.insert(key, Resolution::Item(def));
                        let ty = self.def_member(def, text, name, n.0, access);
                        if def == Def::Union {
                            self.bare_variant_value(f.0, &ty, name);
                        }
                        return ty;
                    }
                    (false, None) => {
                        // `held.left`: the set is no value alone, so its
                        // name is not typed as one (builtins.rs).
                        if builtins::INPUTS.contains(&text) {
                            return self.button(n, text, name);
                        }
                        let t = self.expr(Expr::Name(n));
                        if let Some(m) = builtins::member(text, name.text) {
                            return m;
                        }
                        // `camera.x`: a member of the value's type.
                        t
                    }
                    _ => self.expr(Expr::Name(n)),
                }
            }
            Some(Expr::Field(inner)) => {
                if let Some(t) = self.part_variant_access(inner, name) {
                    return t;
                }
                let t = self.field(inner, access);
                let key = self.key(inner.0);
                self.out.expr_types.insert(key, t.clone());
                t
            }
            Some(b) => self.expr(b),
            None => Ty::Unknown,
        };
        self.chain_member(f, &base_ty, name)
    }

    /// `lead.Hat.narrow`, where `inner` is `lead.Hat` on a sprite named by
    /// its declaration and `Hat` is a part's enum, not a frame, an animation
    /// or a part field: the variant's type. None for anything else.
    fn part_variant_access(&mut self, inner: FieldExpr<'a>, member: Name<'a>) -> Option<Ty> {
        let (Some(Expr::Name(n)), Some(ty)) = (inner.base(), inner.name()) else {
            return None;
        };
        let sprite = n.name()?.text;
        let shadowed =
            self.local(sprite).is_some() || self.owner_field(sprite).is_some() || sprite == "self";
        let def = self.syms.def(sprite)?;
        if shadowed || def != Def::Asset(crate::ty::AssetKind::Sprite) {
            return None;
        }
        let t = self.qualified_part_variant(sprite, ty.text, member)?;
        let key = self.key(n.0);
        self.out.resolutions.insert(key, Resolution::Item(def));
        Some(t)
    }

    /// `D.member` for a declaration D; `Mood.nosuch` is D-UNKNOWN-NAME.
    fn def_member(
        &mut self,
        def: Def,
        d: &str,
        member_name: Name<'a>,
        at: Node<'a>,
        access: &str,
    ) -> Ty {
        let member = member_name.text;
        match def {
            Def::Kind if member == "alive" => Ty::Bool,
            // A pool's live members (array_members.rs ▸ value_member).
            Def::Pool if member == "count" => Ty::Int(IntTy::U8),
            // The live member in the lowest slot, or none (rulings ▸
            // Seventy-ninth round 2).
            Def::Pool if member == crate::array_members::POOL_FIRST => {
                match self.syms.pools.get(d) {
                    Some(p) => Ty::Optional(Box::new(Ty::Kind(p.kind.to_owned()))),
                    None => Ty::Unknown,
                }
            }
            Def::Kind => {
                self.single_kind(d, at, &format!("{access} read"), Some(member));
                self.checked_member(&Ty::Kind(d.to_owned()), member_name)
            }
            Def::Enum | Def::Union => self.qualified_member(def, d, member_name),
            Def::Scene => self.checked_scene_field(d, member_name),
            Def::Table => match self.syms.tables.get(d) {
                Some(t) if member == crate::array_members::LEN => t
                    .rows
                    .map_or(Ty::Int(IntTy::U8), crate::array_members::len_ty),
                _ if member == crate::array_members::LEN => Ty::Int(IntTy::U8),
                // A row name is a row of the table, which reads the row
                // record's fields (rulings ▸ Forty-eighth round 21).
                Some(t) if self.syms.records.contains_key(t.row) => {
                    // A name no row has is an unknown member, as an enum's
                    // (question 300).
                    if !t.names.is_empty() && !t.names.contains(&member) {
                        self.unknown_member(d, member_name);
                    }
                    self.syms.row_of(d).unwrap_or(Ty::Unknown)
                }
                _ => Ty::Unknown,
            },
            Def::Var | Def::Const => {
                let t = self.syms.global(d).cloned().unwrap_or(Ty::Unknown);
                self.value_member(&t, d, member_name)
            }
            Def::Module => self.std_value(d, at, member_name),
            Def::Asset(crate::ty::AssetKind::Sprite) => {
                self.sprite_field(d, member_name, at.range().0)
            }
            Def::Asset(crate::ty::AssetKind::Tiles) => self.tileset_member(d, member_name),
            _ => Ty::Unknown,
        }
    }
}
