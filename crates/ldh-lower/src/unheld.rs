//! A spawn into a pool, or a single kind's slot, that no scene holds
//! (leaf 2YA2NC). Statics lays a group out only in the scenes whose code
//! can spawn into it (statics.rs ▸ groups), so a spawn that only a kind
//! no scene ever spawns can reach has no group, and its code never runs.
//! The checker accepts such a program (question 810); the lowering
//! refuses it by name before any code, where the spawn's lowering met it
//! as an internal error.

use ldh_ir::ast::{self, ExprKind, StmtKind};

use crate::LowerError;
use crate::model::Model;
use crate::statics::Statics;

/// Refuses the first spawn the lowered code can reach whose pool or
/// single slot no scene holds.
pub(crate) fn refuse_unheld_spawns(m: &Model<'_>, statics: &Statics) -> Result<(), LowerError> {
    let p = m.p;
    let mut found: Option<(&'static str, ast::Origin)> = None;
    let mut see = |s: &ast::Stmt| {
        if found.is_some() {
            return;
        }
        // The spawns the code lowering builds: a statement's, and a `guard
        // let`'s (stmts.rs ▸ guard); a spawn as another value is refused.
        let mut spawns: Vec<&ast::Spawn> = Vec::new();
        match &s.kind {
            StmtKind::Spawn { spawn, .. } => spawns.push(spawn),
            StmtKind::Guard { clauses, .. } => {
                for c in clauses {
                    if let ast::Clause::Let { value, .. } = c
                        && let ExprKind::Spawn(spawn) = &value.kind
                    {
                        spawns.push(spawn);
                    }
                }
            }
            _ => {}
        }
        for spawn in spawns {
            let ast::Spawned::Kind(k) = spawn.kind else {
                continue;
            };
            let what = match spawn.into {
                ast::SpawnTarget::Pool(pool) if statics.pool_group(pool).is_none() => {
                    "a spawn into a pool no scene holds (the code holding it runs in no scene; question 810)"
                }
                ast::SpawnTarget::Single if statics.single_group(m.kind_ix(k)).is_none() => {
                    "a spawn into a single slot no scene holds (the code holding it runs in no scene; question 810)"
                }
                _ => continue,
            };
            found = Some((what, s.origin));
            return;
        }
    };
    for k in &m.kinds {
        let kind = &p.kinds[k.index()];
        for h in &kind.handlers {
            crate::reach::visit_reach(p, &h.body.block, &mut see);
        }
        crate::reach::visit_reach(p, &kind.script.block, &mut see);
    }
    for s in &m.scenes {
        let scene = &p.scenes[s.index()];
        for h in &scene.handlers {
            crate::reach::visit_reach(p, &h.body.block, &mut see);
        }
        crate::reach::visit_reach(p, &scene.script.block, &mut see);
    }
    match found {
        Some((what, o)) => Err(LowerError::Unsupported {
            what: what.into(),
            at: m.at(&o),
        }),
        None => Ok(()),
    }
}
