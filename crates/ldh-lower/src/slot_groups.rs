//! The slot groups (split from statics.rs): each pool and single actor's
//! slots, in walk order, with the scenes whose code can spawn into it.

use ldh_ir::ast::{self, StmtKind};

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
/// scripts of every kind spawned there, each through every call it makes:
/// reach.rs).
pub(crate) fn groups(m: &Model<'_>) -> Result<Vec<GroupSrc>, LowerError> {
    // (kind, pool) → scenes.
    let mut found: Vec<(GroupKey, Vec<usize>)> = Vec::new();
    // The groups some code's spawn (not a legend's) fills.
    let mut coded: Vec<GroupKey> = Vec::new();
    for si in 0..m.scenes.len() {
        let mut kinds_seen: Vec<usize> = Vec::new();
        let mut work: Vec<&ast::Block> = m.scene_trails[si]
            .iter()
            .filter(|t| !t.is_branch())
            .map(|t| t.block)
            .collect();
        // The scene's legend spawns first, then every spawn its code and
        // its actors' code can make.
        let mut spawned = crate::scene_maps::legend_keys(m, si);
        loop {
            for key in spawned.drain(..) {
                match found.iter_mut().find(|(k, _)| *k == key) {
                    Some((_, scenes)) if !scenes.contains(&si) => scenes.push(si),
                    Some(_) => {}
                    None => found.push((key, vec![si])),
                }
                if !kinds_seen.contains(&key.0) {
                    kinds_seen.push(key.0);
                    work.extend(
                        m.kind_trails[key.0]
                            .iter()
                            .filter(|t| !t.is_branch())
                            .map(|t| t.block),
                    );
                }
            }
            let Some(b) = work.pop() else {
                break;
            };
            crate::reach::visit_reach(m.p, b, &mut |s| {
                if let Some(spawn) = spawn_in(s)
                    && let ast::Spawned::Kind(k) = spawn.kind
                {
                    let pool = match spawn.into {
                        ast::SpawnTarget::Pool(p) => Some(p),
                        _ => None,
                    };
                    let key = (m.kind_ix(k), pool);
                    if !coded.contains(&key) {
                        coded.push(key);
                    }
                    spawned.push(key);
                }
            });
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
