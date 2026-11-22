//! K1's routines: every `proc` and `fn` the trails call through a frame
//! (frames.rs), each lowered once, after the trails' code, in first-call
//! order, and each `Op::Call` renumbered from its callable to its routine.

use std::collections::HashMap;

use ldh_ir::lir::{self, EndAction, Op, ScriptOwner, Term};

use crate::LowerError;
use crate::code::{Lower, ScriptCode, Turn};
use crate::model::Model;
use crate::statics::Statics;

/// The routines' code, split off the trails', as LIR, each with its
/// static frame's span (frames.rs ▸ frames names it `wFr<id>_<name>`).
pub(crate) fn finish(
    m: &Model<'_>,
    statics: &Statics,
    code: Vec<ScriptCode>,
    ids: &[usize],
) -> Vec<lir::Routine> {
    code.into_iter()
        .zip(ids)
        .map(|(c, &id)| {
            let name = &m.p.callables[id].name;
            let frame = crate::frames::frame_symbol(id, name);
            lir::Routine {
                name: name.clone(),
                entry: c.entry,
                blocks: c.blocks,
                frame: statics
                    .words
                    .iter()
                    .find(|s| s.name == frame)
                    .map(|s| lir::FrameSpan {
                        address: s.address,
                        bytes: s.bytes,
                    }),
            }
        })
        .collect()
}

/// Lowers every routine the code calls, appending each to `code`; the
/// callables' ids in routine order. Twice: first to find the call graph,
/// each routine lowered with its scenes unknown, then each lowered for
/// the scenes its callers run in (run_scenes.rs), the program's suspend
/// sites as the trails left them.
pub(crate) fn lower_all(
    m: &Model<'_>,
    statics: &Statics,
    code: &mut Vec<ScriptCode>,
    site_count: &mut usize,
    site_pooled: &mut Vec<bool>,
    literals: &mut crate::text::Literals,
) -> Result<Vec<usize>, LowerError> {
    let trails = code.len();
    let sites = (*site_count, site_pooled.clone());
    let mut routine_ids: Vec<usize> = Vec::new();
    let mut next = 0;
    loop {
        let fresh: Vec<usize> = code[next..]
            .iter()
            .flat_map(|c| c.called.iter().copied())
            .filter(|id| !routine_ids.contains(id))
            .collect();
        next = code.len();
        if fresh.is_empty() {
            break;
        }
        for id in fresh {
            if routine_ids.contains(&id) {
                continue;
            }
            routine_ids.push(id);
            code.push(lower_routine(
                m,
                statics,
                id,
                None,
                site_count,
                site_pooled,
                literals,
            )?);
        }
    }
    let scenes = routine_scenes(code, trails, &routine_ids);
    let callers = crate::tear::routine_callers(code, trails, &routine_ids);
    let maps = crate::map_args::routine_maps(m, code, trails, &routine_ids, &scenes);
    code.truncate(trails);
    (*site_count, *site_pooled) = sites;
    for ((&id, scenes), callers) in routine_ids.iter().zip(scenes).zip(callers) {
        let params = maps
            .iter()
            .filter(|((r, _), _)| *r == id)
            .map(|((_, i), n)| (*i, n.clone()))
            .collect();
        code.push(lower_routine(
            m,
            statics,
            id,
            Some((scenes, params, callers)),
            site_count,
            site_pooled,
            literals,
        )?);
    }
    for c in code.iter_mut() {
        for b in &mut c.blocks {
            for op in &mut b.ops {
                if let Op::Call { routine, .. } = op {
                    *routine = routine_ids
                        .iter()
                        .position(|id| id == routine)
                        .expect("every called routine is lowered");
                }
            }
        }
    }
    Ok(routine_ids)
}

/// Each routine's scenes (in `routine_ids`' order): every scene a script
/// that calls it can run in, through any chain of calls. The call graph is
/// acyclic (04 §5), so this settles within as many rounds as routines.
fn routine_scenes(code: &[ScriptCode], trails: usize, routine_ids: &[usize]) -> Vec<Vec<usize>> {
    let mut scenes: Vec<Vec<usize>> = vec![Vec::new(); routine_ids.len()];
    let at = |id: usize| routine_ids.iter().position(|&r| r == id);
    loop {
        let mut changed = false;
        for (i, c) in code.iter().enumerate() {
            let from: Vec<usize> = if i < trails {
                c.run_scenes.clone().unwrap_or_default()
            } else {
                scenes[i - trails].clone()
            };
            for r in c.called.iter().filter_map(|&id| at(id)) {
                for &s in &from {
                    if !scenes[r].contains(&s) {
                        scenes[r].push(s);
                        changed = true;
                    }
                }
            }
        }
        if !changed {
            break;
        }
    }
    for s in &mut scenes {
        s.sort_unstable();
    }
    scenes
}

/// A `proc` or `fn` as K1's routine: its body, ending in `ret` (T5);
/// `known`, the scenes its callers run in, what each map parameter can
/// name in each (map_args.rs) and whether its callers are inside an
/// `allow tear` block (tear.rs), None while the call graph is being found.
fn lower_routine(
    m: &Model<'_>,
    statics: &Statics,
    id: usize,
    known: Option<(
        Vec<usize>,
        HashMap<usize, crate::map_args::Names>,
        crate::tear::Callers,
    )>,
    site_count: &mut usize,
    site_pooled: &mut Vec<bool>,
    literals: &mut crate::text::Literals,
) -> Result<ScriptCode, LowerError> {
    let decl = &m.p.callables[id];
    let o = &decl.origin;
    // The owner names no scene: a routine's names are its frame's, a
    // scene field is at its absolute address (calls.rs), and the scenes it
    // runs in are its callers' (`run_scenes`).
    let mut l = Lower::new(
        m,
        statics,
        ScriptOwner::Scene(0),
        EndAction::Ret,
        site_count,
        site_pooled,
        literals,
    );
    l.routine = Some(id);
    if let Some((scenes, params, callers)) = known {
        l.run_scenes = Some(scenes);
        l.param_maps = Some(params);
        l.tear.callers = Some(callers);
    } else {
        l.run_scenes = None;
    }
    l.turn = Turn::NESTED;
    let entry = l.new_block(o);
    l.enter(entry);
    l.block(&decl.body.block)?;
    if l.reached() {
        l.finish(o, Term::Return);
    }
    Ok(l.finish_script(entry))
}
