//! A spawn into a pool parameter (03 ▸ Pool parameters: `spawn Shot(…) in
//! into`, or a protocol's, `spawn Projectile(…) in into`; leaf DBSJsf). The
//! parameter is its slot group's index, one byte (pool_params.rs), so the
//! spawn is lowered once for each group the parameter's type admits, behind
//! a test of the byte, as a walk over the parameter is. Each copy is the
//! spawn of that group's kind into its declared pool, so every rule of a
//! spawn into a named pool (recycling, defaults that run code) holds in it
//! unchanged. A protocol's spawn names its fields as the protocol does; each
//! copy writes them to the field of the same name in its kind. A pool the
//! caller's walk visits no group of (the byte is `NO_GROUP`) takes nothing,
//! as the interpreter's full pool does: no slot, `ok` false, no reference.

use ldh_ir::ast::{self, Origin};
use ldh_ir::lir::{Op, Operand};
use ldh_tables::Scalar;

use crate::LowerError;
use crate::code::Lower;

impl Lower<'_> {
    /// `spawn` into the pool parameter `ix`, with `ok` and `at` as
    /// [`Lower::spawn_at`] takes them.
    pub(crate) fn spawn_into_param(
        &mut self,
        o: &Origin,
        spawn: &ast::Spawn,
        ix: ast::ParamIx,
        ok: Option<Operand>,
        at: Option<Operand>,
    ) -> Result<(), LowerError> {
        let ty = match spawn.kind {
            ast::Spawned::Kind(k) => ast::Type::Pool(k),
            ast::Spawned::Protocol(p) => ast::Type::ProtocolPool(p),
        };
        let byte = self
            .param_parts(ix, o)?
            .into_iter()
            .next()
            .ok_or_else(|| LowerError::Internal("a pool parameter with no byte".into()))?;
        self.per_admitted(byte, &ty, o, &mut |l, group| match group {
            Some(group) => l.spawn_in_group(o, spawn, group, ok.clone(), at.clone()),
            None => {
                for (dst, ty) in [(ok.clone(), Scalar::Bool), (at.clone(), Scalar::U16)] {
                    if let Some(dst) = dst {
                        let src = Operand::Imm { value: 0, ty };
                        l.op(o, Op::Copy { dst, src });
                    }
                }
                Ok(())
            }
        })
    }

    /// `spawn` as the spawn of slot group `group`'s kind into its declared
    /// pool.
    fn spawn_in_group(
        &mut self,
        o: &Origin,
        spawn: &ast::Spawn,
        group: usize,
        ok: Option<Operand>,
        at: Option<Operand>,
    ) -> Result<(), LowerError> {
        let g = &self.statics.groups[group];
        let (walk_kind, pool) = (g.kind, g.pool);
        let pool =
            pool.ok_or_else(|| LowerError::Internal("a spawn into a poolless group".into()))?;
        let kind = self.m.kinds[walk_kind];
        let decl = &self.m.p.kinds[kind.index()];
        let mut args = Vec::with_capacity(spawn.args.len());
        for a in &spawn.args {
            let field = match spawn.kind {
                ast::Spawned::Kind(_) => a.field,
                ast::Spawned::Protocol(p) => {
                    let name = &self.m.p.protocols[p.index()]
                        .fields
                        .get(a.field.index())
                        .ok_or_else(|| {
                            LowerError::Internal("a protocol field out of range".into())
                        })?
                        .name;
                    let at = decl
                        .fields
                        .iter()
                        .position(|d| d.decl.name == *name)
                        .ok_or_else(|| self.unsupported("a protocol field a kind lacks", o))?;
                    ast::FieldIx(at as u32)
                }
            };
            args.push(ast::SpawnArg {
                field,
                value: a.value.clone(),
            });
        }
        let specialized = ast::Spawn {
            kind: ast::Spawned::Kind(kind),
            into: ast::SpawnTarget::Pool(pool),
            args,
        };
        self.spawn_at(o, &specialized, ok, at)
    }
}
