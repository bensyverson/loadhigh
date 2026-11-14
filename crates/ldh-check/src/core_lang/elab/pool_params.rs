//! Pool parameters (03 ▸ Callables, Pool parameters; rulings ▸
//! Twenty-eighth round 6, Thirty-first round 3): `into: pool Shot` is a
//! `Pool(Shot)`, `into: pool Projectile` a `ProtocolPool(Projectile)` and
//! `pool Actor` a `ProtocolPool` of the root protocol, which takes any
//! pool. Today's checker types every pool parameter Unknown
//! (symbols.rs ▸ resolve_type), so the elaborator reads the written type
//! itself, once per program, for the callable's frame and for its calls.

use std::collections::HashMap;

use ldh_ir::ast::{Expr as Typed, KindId, Origin, ProtocolId, Type};
use ldh_syntax::Parse;
use ldh_syntax::ast::TypeShape;

use super::{Decls, Elab, Reported};

/// The member of a pool that reads how many members are live.
const COUNT: &str = "count";
/// The member of a pool that reads its live member in the lowest slot.
const FIRST: &str = "first";

/// What a pool parameter's written type names.
#[derive(Clone)]
pub(crate) enum PoolParam {
    Typed(Type),
    /// A path that names no kind or protocol, as written.
    Unknown(String),
}

impl<'a> Decls<'a, '_> {
    /// These declarations with `files`' callables' pool parameters.
    pub fn with_pool_params(mut self, files: &'a [Parse]) -> Self {
        let mut out = HashMap::new();
        for parse in files {
            for item in parse.file().items() {
                let Some(c) = item.callable() else { continue };
                let Some(name) = c.name() else { continue };
                for (i, p) in c.params().enumerate() {
                    let Some(TypeShape::Pool { path }) = p.ty().map(|t| t.shape()) else {
                        continue;
                    };
                    let words: Vec<&str> = path.iter().map(|w| w.text).collect();
                    out.insert((name.text, i), self.pool_of(&words));
                }
            }
        }
        self.pool_params = out;
        self
    }

    /// These declarations with the pool parameters of each embedded std
    /// module's callables, by their qualified names (`racer.place`), the
    /// module's own kinds and protocols named with its prefix: what a
    /// program's call of one binds (05-kernel-racer's
    /// `racer.place(others)`).
    pub fn with_std_pool_params(mut self) -> Self {
        let mut out = HashMap::new();
        for (prefix, m) in super::std_merge::reached(self.syms) {
            for item in m.program.files[0].file().items() {
                let Some(c) = item.callable() else { continue };
                let Some(name) = c.name() else { continue };
                let qualified = format!("{prefix}{}", name.text);
                let Some((&q, _)) = self.syms.callables.get_key_value(qualified.as_str()) else {
                    continue;
                };
                for (i, p) in c.params().enumerate() {
                    let Some(TypeShape::Pool { path }) = p.ty().map(|t| t.shape()) else {
                        continue;
                    };
                    let own: Vec<String> =
                        path.iter().map(|w| format!("{prefix}{}", w.text)).collect();
                    let own: Vec<&str> = own.iter().map(String::as_str).collect();
                    let param = match self.pool_of(&own) {
                        PoolParam::Typed(t) => PoolParam::Typed(t),
                        PoolParam::Unknown(_) => {
                            let words: Vec<&str> = path.iter().map(|w| w.text).collect();
                            self.pool_of(&words)
                        }
                    };
                    out.insert((q, i), param);
                }
            }
        }
        self.pool_params.extend(out);
        self
    }

    /// `pool PATH`'s type: a kind's pool, or a protocol's (`Actor` among
    /// them).
    fn pool_of(&self, path: &[&str]) -> PoolParam {
        if let [one] = path {
            if let Some(k) = self.kinds.id(one) {
                return PoolParam::Typed(Type::Pool(KindId(k)));
            }
            if let Some(p) = self.protocols.id(one) {
                return PoolParam::Typed(Type::ProtocolPool(ProtocolId(p)));
            }
        }
        PoolParam::Unknown(path.join("."))
    }

    /// Parameter `i` of callable `callable`, of today's type `ty`: a pool
    /// parameter's type where it has one.
    pub fn param_ty(&self, callable: &str, i: usize, ty: &crate::ty::Ty) -> Option<Type> {
        match self.pool_params.get(&(callable, i)) {
            Some(PoolParam::Typed(t)) => Some(t.clone()),
            Some(PoolParam::Unknown(_)) => None,
            None => self.ty(ty),
        }
    }
}

/// The type of a member of pool type `t` (a `Pool`'s kind, a
/// `ProtocolPool`'s protocol); None for any other type.
pub(super) fn pool_member(t: &Type) -> Option<Type> {
    match t {
        Type::Pool(k) => Some(Type::Kind(*k)),
        Type::ProtocolPool(p) => Some(Type::Protocol(*p)),
        _ => None,
    }
}

/// The member type of the pool `t` is or holds as an element, an optional's
/// inner type or a ring's (`[into, into]`, a `pool Rock[2]`): where a pool
/// can live is the rule, not how its type was spelled (rulings ▸
/// Seventieth round 2; review rv61 F4). None where it holds none.
pub(super) fn pool_within(t: &Type) -> Option<Type> {
    match t {
        Type::Array(e, _) | Type::Optional(e) | Type::Ring(e, _) => pool_within(e),
        t => pool_member(t),
    }
}

impl<'a> Elab<'a, '_> {
    /// D-UNKNOWN-NAME where parameter `i` of `callable` is a pool of a
    /// path no declaration gives (`pool foes.Foe` with no `foes`), as a
    /// written `foes.Index` is (symbols.rs ▸ resolve_type); None for any
    /// other parameter.
    pub(super) fn unknown_pool(
        &mut self,
        callable: &str,
        i: usize,
        at: Origin,
    ) -> Option<Reported> {
        let Some(PoolParam::Unknown(path)) = self.decls.pool_params.get(&(callable, i)) else {
            return None;
        };
        let path = path.clone();
        // At the name itself, not the whole parameter (review rv70 F2).
        let written =
            &self.files[at.file.0 as usize].source()[at.span.start as usize..at.span.end as usize];
        let at = match written.rfind(path.as_str()) {
            Some(i) => Origin {
                span: ldh_ir::ast::Span {
                    start: at.span.start + i as u32,
                    end: at.span.start + (i + path.len()) as u32,
                },
                ..at
            },
            None => at,
        };
        if !self.quiet {
            self.out.sole.insert((at.file.0, at.span));
        }
        Some(self.unknown_named(&path, &[], at))
    }

    /// D-TYPE-MISMATCH for `spawn K(…) in into` where `into` is a pool
    /// parameter of another kind or protocol than `made` (a kind, or a
    /// protocol): 03 ▸ Pool parameters spawns only `P(…)` there, `P` the
    /// parameter's own kind or protocol. None where `into` is no pool
    /// parameter or `made` is its `P`.
    #[inline(never)]
    pub(super) fn spawn_into_param(
        &mut self,
        made: ldh_ir::ast::Spawned,
        s: &super::super::tree::Spawn<'a>,
        pool: &str,
    ) -> Option<Reported> {
        use ldh_ir::ast::Spawned;
        let i = self.frame.param_names.iter().position(|(n, _)| n == pool)?;
        let own = match (self.frame.params.get(i)?, made) {
            (Type::Pool(k), Spawned::Kind(m)) if *k == m => return None,
            (Type::ProtocolPool(q), Spawned::Protocol(m)) if *q == m => return None,
            (t @ (Type::Pool(_) | Type::ProtocolPool(_)), _) => t.clone(),
            _ => return None,
        };
        let member = pool_member(&own)?;
        let want = self.decls.name(&member);
        let remedy = format!(
            "spawn {want}(…) in {pool}: a pool parameter spawns only its own kind or protocol"
        );
        Some(self.spawn_into_another(s, pool, &member, remedy))
    }

    /// D-POOL-TYPE-PLACE at local `pattern` (`name`, at its name where it
    /// is one, as a `let`'s and a `var`'s alike; review rv61 F7) whose type
    /// `ty`, written or inferred, is or holds a pool: a pool can be a
    /// parameter's type only (03 ▸ Pool parameters; rulings ▸ Seventieth
    /// round 2: `let p = into` is refused as `let p: pool Rock = into` is,
    /// and `let a = [into, into]` as surely; review rv61 F4), as today's
    /// checker says (pool_param.rs ▸ pool_local). None for any other type.
    #[inline(never)]
    pub(super) fn pool_local(
        &mut self,
        pattern: &super::super::stmt::Pattern<'a>,
        name: &str,
        ty: &Type,
    ) -> Option<Reported> {
        let kind = self.decls.name(&pool_within(ty)?);
        let at = match &pattern.kind {
            super::super::stmt::PatternKind::Name(id) => self.token_origin(id.span),
            _ => pattern.origin,
        };
        let d = self
            .catalog(
                ldh_diag::Code::PoolTypePlace,
                at,
                &[("place", "local"), ("name", name), ("kind", &kind)],
            )
            .with_remedy(crate::pool_param::local_pool_remedy(name));
        Some(self.report(d))
    }

    /// D-POOL-TYPE-PLACE at each of a destructuring's `binders` whose value
    /// (of `values`, typed) keeps a pool, as `let a = into` would (review
    /// rv61 F4). The last one reported; None where there is none.
    pub(super) fn pool_components(
        &mut self,
        binders: &[super::super::stmt::Pattern<'a>],
        values: &[Typed],
    ) -> Option<Reported> {
        let mut kept = None;
        for (p, e) in binders.iter().zip(values) {
            let name = match &p.kind {
                super::super::stmt::PatternKind::Name(id) => id.text,
                _ => "_",
            };
            kept = self.pool_local(p, name, &e.ty).or(kept);
        }
        kept
    }

    /// Member `name` of a pool of type `pool` that reads the pool, as a
    /// call of a built-in over the pool's value, and its type; None for
    /// any other member or type. `count` is its live members, at most the
    /// object table's 40, a `u8` (03 ▸ Pool parameters: `into.count` reads
    /// the pool; review rv61 S1); `first` the live member in its lowest
    /// slot or `none`, its element made optional, a `K?` for a pool of kind
    /// `K` and a `P?` for a pool parameter of protocol `P` (rulings ▸
    /// Seventy-ninth round 2).
    #[allow(clippy::type_complexity)]
    pub(super) fn pool_member(
        pool: &Type,
        name: &str,
    ) -> Option<(Box<dyn FnOnce(Box<Typed>) -> ldh_ir::ast::ExprKind>, Type)> {
        use ldh_ir::ast::Builtin;
        let element = match pool {
            Type::ProtocolPool(p) => Type::Protocol(*p),
            Type::Pool(k) => Type::Kind(*k),
            _ => return None,
        };
        let (b, ty) = match name {
            COUNT => (Builtin::Count, Type::Scalar(ldh_tables::Scalar::U8)),
            FIRST => (Builtin::First, Type::Optional(Box::new(element))),
            _ => return None,
        };
        Some((
            Box::new(move |pool| {
                ldh_ir::ast::ExprKind::Call(ldh_ir::ast::Call {
                    callee: ldh_ir::ast::Callee::Builtin(b),
                    args: vec![ldh_ir::ast::Arg::Value(*pool)],
                })
            }),
            ty,
        ))
    }

    /// D-POOL-TYPE-PLACE at each place of `item` written with a type that
    /// is or holds a pool (pool_param.rs ▸ written_pool): an actor's, a
    /// scene's, a record's or a protocol's field and a union variant's
    /// payload field, at its name, and a callable's result, at the written
    /// type (03 ▸ Pool parameters), and a parameter that holds pools
    /// without being `pool P`, at its name (review rv63 S1), as today's
    /// checker says them (pool_param.rs ▸ pool_written, pool_param_held).
    /// The last one reported; None where there is none.
    #[inline(never)]
    pub(super) fn pool_places(&mut self, item: &super::super::stmt::Item<'a>) -> Option<Reported> {
        use super::super::stmt::ItemBody;
        use crate::pool_param::{FIELD_PLACE, PARAM_PLACE, RESULT_PLACE, written_pool};
        let mut places = Vec::new();
        match &item.body {
            ItemBody::Callable { params, ret, .. } => {
                for p in params {
                    if let (Some(n), Some(t)) = (p.name, p.ty)
                        && crate::pool_param::param_holding_pools(t).is_some()
                    {
                        places.push((PARAM_PLACE, n.text, n.span, t));
                    }
                }
                if let Some(t) = ret {
                    let (start, end) = t.syntax().range();
                    let span = ldh_ir::ast::Span {
                        start: start as u32,
                        end: end as u32,
                    };
                    let name = item.name.map_or("", |n| n.text);
                    places.push((RESULT_PLACE, name, span, *t));
                }
            }
            ItemBody::Owner { fields, .. } | ItemBody::Record { fields } => {
                for f in fields {
                    if let (Some(n), Some(t)) = (f.name, f.ty) {
                        places.push((FIELD_PLACE, n.text, n.span, t));
                    }
                }
            }
            ItemBody::Union { variants } => {
                for f in variants.iter().flat_map(|(_, fs)| fs) {
                    if let (Some(n), Some(t)) = (f.name, f.ty) {
                        places.push((FIELD_PLACE, n.text, n.span, t));
                    }
                }
            }
            ItemBody::Other if item.kind == ldh_syntax::ast::ItemKind::Protocol => {
                places.extend(self.protocol_fields(item.origin));
            }
            _ => {}
        }
        let mut refused = None;
        for (place, name, span, t) in places {
            let Some(kind) = written_pool(t) else {
                continue;
            };
            let at = self.token_origin(span);
            let args = [("place", place), ("name", name), ("kind", kind.as_str())];
            let d = self.catalog(ldh_diag::Code::PoolTypePlace, at, &args);
            refused = Some(self.report(d));
        }
        refused
    }

    /// The typed fields of the protocol declared at `origin`, read from the
    /// CST, since the Core holds no protocol body (stmt.rs ▸ ItemBody::Other;
    /// program_decls.rs reads its fields from the symbols, which keep no
    /// written type): each as `pool_places` takes a place, and
    /// decl_types.rs resolves it.
    pub(super) fn protocol_fields(
        &self,
        origin: Origin,
    ) -> Vec<(
        &'static str,
        &'a str,
        ldh_ir::ast::Span,
        ldh_syntax::ast::TypeRef<'a>,
    )> {
        let span = |start: usize, end: usize| ldh_ir::ast::Span {
            start: start as u32,
            end: end as u32,
        };
        let Some(item) = self.cst_item(origin, ldh_syntax::ast::ItemKind::Protocol) else {
            return Vec::new();
        };
        item.proto_fields()
            .iter()
            .filter_map(|f| {
                let (n, t) = f.name().zip(f.ty())?;
                let at = span(n.token.start, n.token.end());
                Some((crate::pool_param::FIELD_PLACE, n.text, at, t))
            })
            .collect()
    }

    /// The CST of the item of kind `kind` declared at `origin`, for the
    /// kinds whose parts the Core does not hold (ItemBody::Other).
    pub(super) fn cst_item(
        &self,
        origin: Origin,
        kind: ldh_syntax::ast::ItemKind,
    ) -> Option<ldh_syntax::ast::Item<'a>> {
        let parse = self.files.get(origin.file.0 as usize)?;
        parse.file().items().find(|i| {
            let (start, end) = ldh_syntax::ast::Node::new(i.syntax(), i.source_text()).range();
            i.kind == kind && (start as u32, end as u32) == (origin.span.start, origin.span.end)
        })
    }

    /// D-POOL-TYPE-PLACE at value `i` (from 0), `v`, of an `emit` of
    /// `event` where it is or holds a pool (rulings ▸ Seventy-fifth round
    /// 1), as today's checker says it (pool_param.rs ▸ pool_emitted). None
    /// for any other value.
    #[inline(never)]
    pub(super) fn pool_emitted(&mut self, event: &str, i: usize, v: &Typed) -> Option<Reported> {
        let kind = self.decls.name(&pool_within(&v.ty)?);
        let (place, name) = crate::pool_param::emit_place(event, i + 1);
        let args = [
            ("place", place.as_str()),
            ("name", name.as_str()),
            ("kind", kind.as_str()),
        ];
        let d = self
            .catalog(ldh_diag::Code::PoolTypePlace, v.origin, &args)
            .with_remedy(crate::pool_param::emit_pool_remedy(event));
        Some(self.report(d))
    }

    /// D-POOL-TYPE-PLACE at top-level `word` (`var`, `let`) `name` whose
    /// type `ty`, written or inferred, is or holds a pool, as today's
    /// checker says it (pool_param.rs ▸ pool_local). None for any other
    /// type.
    #[inline(never)]
    pub(super) fn pool_global(
        &mut self,
        word: &str,
        name: super::super::tree::Ident<'a>,
        ty: &Type,
    ) -> Option<Reported> {
        let kind = self.decls.name(&pool_within(ty)?);
        let at = self.token_origin(name.span);
        let args = [
            ("place", word),
            ("name", name.text),
            ("kind", kind.as_str()),
        ];
        let d = self.catalog(ldh_diag::Code::PoolTypePlace, at, &args);
        Some(self.report(d))
    }
}
