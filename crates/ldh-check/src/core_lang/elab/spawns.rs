//! A spawn (design part 12 ▸ Positions: each written argument `Exactly`
//! its field's type, the defaults the executor's, 04:36): of a kind into
//! its own slot, a declared pool or a pool parameter, or of a protocol into
//! a pool parameter of it (03 ▸ Pool parameters).

use ldh_ir::ast::{
    Expr as Typed, KindId, Origin, ParamIx, ProtocolId, Spawn as IrSpawn, SpawnArg as IrSpawnArg,
    SpawnTarget, Spawned, StmtKind as SK, Type,
};

use super::super::resolve::Res;
use super::super::stmt::Block;
use super::super::tree::Spawn;
use super::stmts::parser;
use super::{Elab, Reported, Site, Val, Want};
use crate::symbols::Def;

impl<'a> Elab<'a, '_> {
    /// A spawn read as a value: `K?`, none when the pool is full; `K` in a
    /// declared `recycle` pool, whose spawn cannot fail (04 §3 ▸ Recycling
    /// pools); `P?` through a pool parameter, whatever pool is passed (03 ▸
    /// Pool parameters).
    #[inline(never)]
    pub(super) fn spawn_value(&mut self, s: &Spawn<'a>) -> Val {
        match self.spawn_of(s) {
            Ok(sp) => {
                let made = spawned_type(sp.kind);
                let recycles = match sp.into {
                    SpawnTarget::Pool(p) => self
                        .decls
                        .syms
                        .pools
                        .get(self.decls.pools.name(p.0))
                        .is_some_and(|p| p.recycle),
                    SpawnTarget::Single | SpawnTarget::Param(_) => false,
                };
                Val::Typed(Typed {
                    ty: if recycles {
                        made
                    } else {
                        Type::Optional(Box::new(made))
                    },
                    origin: s.origin,
                    kind: ldh_ir::ast::ExprKind::Spawn(sp),
                })
            }
            Err(why) => Val::unknown(s.origin, why),
        }
    }

    /// The index of the enclosing callable's parameter `name` where it is a
    /// pool (03 ▸ Pool parameters).
    pub(super) fn pool_param(&self, name: &str) -> Option<usize> {
        let i = self.frame.param_names.iter().position(|(n, _)| n == name)?;
        super::pool_params::pool_member(self.frame.params.get(i)?).map(|_| i)
    }

    pub(super) fn spawn_of(&mut self, s: &Spawn<'a>) -> Result<IrSpawn, Reported> {
        let kind = s.kind.ok_or_else(parser)?;
        // A parameter is nearer than a declared pool of its name.
        let param = s.pool.and_then(|p| self.pool_param(p.text));
        let made = match self.decls.kinds.id(kind.text) {
            Some(k) => Some(Spawned::Kind(KindId(k))),
            None => param
                .and_then(|_| self.decls.protocols.id(kind.text))
                .map(|p| Spawned::Protocol(ProtocolId(p))),
        };
        let mut args = Vec::new();
        let mut failed = None;
        for a in &s.args {
            let Some(e) = super::call_args::written_value(&a.value) else {
                failed = Some(parser());
                continue;
            };
            let found = match (made, a.field) {
                (Some(m), Some(f)) => self.decls.field(&spawned_type(m), f),
                _ => None,
            };
            let r = match found {
                Some(super::fields::Found {
                    ix, ty: Some(ty), ..
                }) => {
                    let site = Site::argument(a.field.unwrap_or(""), kind.text);
                    self.checked(e, Want::Exactly(ty, site))
                        .map(|value| IrSpawnArg { field: ix, value })
                }
                // A declared field's failed type: poison (members.rs ▸
                // untyped_field).
                Some(found) if found.declared => {
                    let _ = self.against_error(e);
                    Err(super::stmts::refused_type())
                }
                Some(_) => {
                    let _ = self.synth(e);
                    Err(self.defect(
                        e.origin,
                        "a spawn argument of a field with no type".to_owned(),
                    ))
                }
                // No kind to have the field: a refused pool's (review
                // rv77b F1), its value still judged.
                None if made.is_none() && self.spawns_into_refused_pool(s, param) => {
                    self.judged_alone(e);
                    Err(super::stmts::refused_type())
                }
                // No field: its error was reported (the desugarer's
                // D-ARG-COUNT or the resolver's D-UNKNOWN-NAME), and a value
                // only the field could type (`(8, 8)`, `.up`) is no fault of
                // its own (review rv89 F2).
                None => {
                    let _ = self.against_error(e);
                    Err(self.elsewhere(e.origin, "a spawn argument binding no field"))
                }
            };
            match r {
                Ok(arg) => args.push(arg),
                Err(why) => failed = Some(why),
            }
        }
        if let Some(why) = failed {
            return Err(why);
        }
        let Some(made) = made else {
            // A refused pool's kind, spawned into it: that pool's fault.
            if self.spawns_into_refused_pool(s, param) {
                return Err(super::stmts::refused_type());
            }
            return Err(self.elsewhere(s.origin, "a spawn of a name that is no kind"));
        };
        let into = match (s.pool, param) {
            (None, _) => SpawnTarget::Single,
            (Some(p), Some(ix)) => {
                if let Some(why) = self.spawn_into_param(made, s, p.text) {
                    return Err(why);
                }
                SpawnTarget::Param(ParamIx(ix as u32))
            }
            (Some(p), None) => SpawnTarget::Pool(self.declared_pool(made, s, p)?),
        };
        Ok(IrSpawn {
            kind: made,
            into,
            args,
        })
    }

    /// Whether spawn `s`, `param` the pool parameter it names if any, is
    /// into a declared pool refused for its kind, the kind spawned
    /// (symbols.rs ▸ refused_pool_kind).
    fn spawns_into_refused_pool(&self, s: &Spawn<'a>, param: Option<usize>) -> bool {
        let (Some(pool), Some(kind), None) = (s.pool, s.kind, param) else {
            return false;
        };
        let res = self.names.by_origin.get(&self.token_origin(pool.span));
        res == Some(&Res::Item(Def::Pool))
            && self.decls.syms.refused_pool_kind(pool.text, kind.text)
    }

    /// The declared pool `pool` names in a spawn of `made`: D-TYPE-MISMATCH
    /// where it is a pool of another kind (12 Revision 42), or a name that
    /// is no pool, a local or a global hiding a pool of its name among them
    /// (Revision 43); after the resolver's D-UNKNOWN-NAME where it names
    /// nothing.
    #[inline(never)]
    fn declared_pool(
        &mut self,
        made: Spawned,
        s: &Spawn<'a>,
        pool: super::super::tree::Ident<'a>,
    ) -> Result<ldh_ir::ast::PoolId, Reported> {
        let at = self.token_origin(pool.span);
        let res = self.names.by_origin.get(&at).copied();
        let declared = match res {
            // A refused pool is poison, whatever is spawned into it.
            Some(Res::Item(Def::Pool)) if self.decls.refused_pool(pool.text).is_some() => {
                return Err(super::stmts::refused_type());
            }
            Some(Res::Item(Def::Pool)) => self.decls.pool(pool.text),
            _ => None,
        };
        match (made, declared) {
            (Spawned::Kind(m), Some((id, k))) if k == m => Ok(id),
            (Spawned::Kind(m), Some((_, k))) => {
                let want = self.decls.name(&Type::Kind(k));
                let got = self.decls.name(&Type::Kind(m));
                let remedy = format!(
                    "spawn {want}(…) in {}, or spawn {got}(…) in a pool of {got}",
                    pool.text
                );
                Err(self.spawn_into_another(s, pool.text, &Type::Kind(k), remedy))
            }
            // Only a pool parameter makes a protocol (spawn_of's `made`).
            (Spawned::Protocol(_), _) => {
                Err(self.elsewhere(at, "a spawn of a protocol into a declared pool"))
            }
            (Spawned::Kind(m), None) => {
                // A declaration that is no value (a kind, a scene, an
                // enum) is named by its word, as today's checker names it.
                let word = match res {
                    Some(Res::Item(d))
                        if !matches!(d, Def::Var | Def::Const | Def::Asset(_) | Def::Imported) =>
                    {
                        crate::asset_names::declared_kind(self.decls.syms, pool.text)
                    }
                    _ => None,
                };
                let got = match word {
                    Some(w) => w,
                    None => {
                        let v = self.name(pool.text, at);
                        let ty = self.typed(v)?.ty;
                        self.decls.name(&ty)
                    }
                };
                Err(self.spawn_into_no_pool(m, pool.text, &got, at, res))
            }
        }
    }

    /// What hides the declared pool `pool` names, by its word (`local`,
    /// `parameter`, `field`), where `res`, its resolution in a spawn, is a
    /// local, a parameter or a field and a pool of that name holding
    /// `kind`, the kind spawned, is declared: one of another kind is no
    /// remedy, since renaming would spawn into it (review rv69 F3).
    fn pool_hidden_by(&self, pool: &str, kind: &str, res: Option<Res>) -> Option<&'static str> {
        if self.decls.syms.pools.get(pool)?.kind != kind {
            return None;
        }
        match res? {
            Res::Local(_) => Some("local"),
            Res::Param(_) => Some("parameter"),
            Res::OwnerField | Res::ActorField => Some("field"),
            _ => None,
        }
    }

    /// D-TYPE-MISMATCH at `s`'s kind, spawned into `pool`, a pool of
    /// `member` (a kind, or a pool parameter's protocol), as Revision 111
    /// words it for a pool parameter, with `remedy`.
    pub(super) fn spawn_into_another(
        &mut self,
        s: &Spawn<'a>,
        pool: &str,
        member: &Type,
        remedy: String,
    ) -> Reported {
        let Some(written) = s.kind else {
            return Reported::upstream(super::work::Upstream::Parser);
        };
        let want = self.decls.name(member);
        let got = written.text;
        let place = format!("a spawn into {pool}, a pool {want}");
        let expr = format!("{got}(…)");
        let at = self.token_origin(written.span);
        let holes = [
            ("want", want.as_str()),
            ("place", place.as_str()),
            ("got", got),
            ("expr", expr.as_str()),
        ];
        let d = self
            .catalog(ldh_diag::Code::TypeMismatch, at, &holes)
            .with_remedy(remedy);
        self.report(d)
    }

    /// D-TYPE-MISMATCH at `pool`, which is `got` (a type, or a
    /// declaration's word) and no pool, a spawn of kind `made` into it (12
    /// Revision 43). Where `pool` is a local, a parameter or a field hiding
    /// a declared pool of its name (`res`), the remedy names what hides it,
    /// since naming that pool again is the same program (review rv68a F3).
    fn spawn_into_no_pool(
        &mut self,
        made: KindId,
        pool: &str,
        got: &str,
        at: Origin,
        res: Option<Res>,
    ) -> Reported {
        let kind = self.decls.name(&Type::Kind(made));
        let holes = [
            ("want", "a pool"),
            ("place", "spawn"),
            ("got", got),
            ("expr", pool),
        ];
        let mut pools: Vec<&str> = (self.decls.syms.pools.iter())
            .filter(|(_, p)| p.kind == kind)
            .map(|(n, _)| *n)
            .collect();
        pools.sort_unstable();
        let hidden = self.pool_hidden_by(pool, &kind, res);
        let remedy = match (hidden, pools.first()) {
            (Some(word), _) => format!(
                "the {word} {pool} hides the pool {pool}; rename the {word} to spawn into the pool"
            ),
            (None, Some(p)) => format!("spawn {kind}(…) in {p}, a pool of {kind}"),
            (None, None) => format!(
                "spawn {kind}(…) in a pool of {kind}: declare pool NAME: {kind}[N], or take into: pool {kind}"
            ),
        };
        let d = self
            .catalog(ldh_diag::Code::TypeMismatch, at, &holes)
            .with_remedy(remedy);
        self.report(d)
    }

    #[inline(never)]
    pub(super) fn spawn_stmt(
        &mut self,
        at: ldh_ir::ast::Origin,
        s: &Spawn<'a>,
        otherwise: Option<&Block<'a>>,
    ) -> Result<SK, Reported> {
        if otherwise.is_some() {
            self.recycling_else_rule(at);
        }
        let spawn = self.spawn_of(s);
        let otherwise = self.opt_block(otherwise);
        Ok(SK::Spawn {
            spawn: spawn?,
            otherwise,
        })
    }
}

/// The type of what a spawn makes, whose fields its arguments set.
pub(super) fn spawned_type(m: Spawned) -> Type {
    match m {
        Spawned::Kind(k) => Type::Kind(k),
        Spawned::Protocol(p) => Type::Protocol(p),
    }
}
