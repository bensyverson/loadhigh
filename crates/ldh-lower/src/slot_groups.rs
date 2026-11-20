//! The slot groups (split from statics.rs): each pool and single actor's
//! slots, in walk order, with the scenes whose code can spawn into it.

use ldh_ir::ast::{self, StmtKind};
use ldh_ir::spawns::Filled;

use crate::LowerError;
use crate::model::Model;
use crate::statics::GroupSrc;

/// A slot group by kind and pool (None: a single actor).
type GroupKey = (usize, Option<ast::PoolId>);

/// The spawn a statement makes: a spawn statement's, or a `let`'s, an
/// `if let`'s or a `guard let`'s whose value is a spawn.
pub(crate) fn spawn_in(s: &ast::Stmt) -> Option<&ast::Spawn> {
    fn of(e: &ast::Expr) -> Option<&ast::Spawn> {
        match &e.kind {
            ast::ExprKind::Spawn(sp) => Some(sp),
            _ => None,
        }
    }
    match &s.kind {
        StmtKind::Spawn { spawn, .. } => Some(spawn),
        StmtKind::Let { value, .. } => of(value),
        StmtKind::Guard { clauses, .. } | StmtKind::If { clauses, .. } => {
            clauses.iter().find_map(|c| match c {
                ast::Clause::Let { value, .. } => of(value),
                ast::Clause::Test(_) => None,
            })
        }
        _ => None,
    }
}

/// The slot groups in walk order: kinds in declaration order, and within a
/// kind its pools in declaration order, then its single slot; each with the
/// scenes whose code can spawn into it (a scene's own scripts, and the
/// scripts of every kind spawned there, each through every call it makes),
/// or whose map's legend does: ldh-ir spawns.rs ▸ `scene_spawns`, the
/// computation the checker's W-KIND-NEVER-SPAWNED reads (question 810).
/// A pool passed to a callee that spawns into its parameter makes no
/// group: the lowering refuses a spawn into a pool parameter (code_waits.rs
/// ▸ spawn), and a spawn of a kind into one keeps the kind's single slot's
/// key, as it always has.
pub(crate) fn groups(m: &Model<'_>) -> Result<Vec<GroupSrc>, LowerError> {
    // (kind, pool) → scenes.
    let mut found: Vec<(GroupKey, Vec<usize>)> = Vec::new();
    // The groups some code's spawn (not a legend's) fills.
    let mut coded: Vec<GroupKey> = Vec::new();
    for (si, &scene) in m.scenes.iter().enumerate() {
        for s in ldh_ir::spawns::scene_spawns(m.p, scene) {
            let pool = match s.filled {
                Filled::Pool(p) => Some(p),
                Filled::Single | Filled::Param => None,
                Filled::Passed(_) => continue,
            };
            let key = (m.kind_ix(s.kind), pool);
            match found.iter_mut().find(|(k, _)| *k == key) {
                Some((_, scenes)) if !scenes.contains(&si) => scenes.push(si),
                Some(_) => {}
                None => found.push((key, vec![si])),
            }
            if s.by_code && !coded.contains(&key) {
                coded.push(key);
            }
        }
    }
    // A kind's pools in declaration order, then its single slot, as the
    // interpreter walks them (ldh-interp model.rs ▸ groups; 04 ▸ 3).
    let pool_rank = |p: Option<ast::PoolId>| {
        p.map_or(usize::MAX, |p| {
            m.pools.iter().position(|&x| x == p).expect("every pool")
        })
    };
    found.sort_by_key(|((k, p), _)| (*k, pool_rank(*p)));
    let mut out: Vec<GroupSrc> = Vec::new();
    for ((kind, pool), mut scenes) in found {
        scenes.sort();
        let capacity = pool.map_or(1, |p| m.p.pools[p.index()].capacity);
        let first_index = out
            .iter()
            .filter(|g| g.kind == kind)
            .map(|g| g.capacity as usize)
            .sum();
        out.push(GroupSrc {
            kind,
            pool,
            capacity,
            scenes,
            first_index,
            by_code: coded.contains(&(kind, pool)),
            order: None,
        });
    }
    Ok(out)
}
