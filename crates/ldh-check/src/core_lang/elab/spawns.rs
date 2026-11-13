//! A spawn (design part 12 ▸ Positions: each written argument `Exactly`
//! its field's type, the defaults the executor's, 04:36): of a kind into
//! its own slot, a declared pool or a pool parameter, or of a protocol into
//! a pool parameter of it (03 ▸ Pool parameters).

use ldh_ir::ast::{
    Expr as Typed, KindId, ParamIx, ProtocolId, Spawn as IrSpawn, SpawnArg as IrSpawnArg,
    SpawnTarget, Spawned, StmtKind as SK, Type,
};

use super::super::stmt::Block;
use super::super::tree::Spawn;
use super::stmts::parser;
use super::{Elab, Reported, Site, Val, Want};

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
                Some(_) => {
                    let _ = self.synth(e);
                    Err(self.defect(
                        e.origin,
                        "a spawn argument of a field with no type".to_owned(),
                    ))
                }
                // No field: its error was reported (the desugarer's
                // D-ARG-COUNT or the resolver's D-UNKNOWN-NAME).
                None => {
                    let _ = self.synth(e);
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
            (Some(p), None) => match (made, self.decls.pool(p.text)) {
                (Spawned::Kind(_), Some((id, _))) => SpawnTarget::Pool(id),
                _ => {
                    let at = self.token_origin(p.span);
                    return Err(self.elsewhere(at, "a spawn into a name that is no pool"));
                }
            },
        };
        Ok(IrSpawn {
            kind: made,
            into,
            args,
        })
    }

    #[inline(never)]
    pub(super) fn spawn_stmt(
        &mut self,
        s: &Spawn<'a>,
        otherwise: Option<&Block<'a>>,
    ) -> Result<SK, Reported> {
        let spawn = self.spawn_of(s);
        let otherwise = self.opt_block(otherwise);
        Ok(SK::Spawn {
            spawn: spawn?,
            otherwise: otherwise?,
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
