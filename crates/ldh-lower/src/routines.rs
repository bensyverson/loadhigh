//! K1's routines: every `proc` and `fn` the trails call through a frame
//! (frames.rs), each lowered once, after the trails' code, in first-call
//! order, and each `Op::Call` renumbered from its callable to its routine.

use std::collections::HashMap;

use ldh_ir::ast::Origin;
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
            let first_ptr = statics
                .frames
                .get(id)
                .and_then(|f| f.as_ref().ok())
                .and_then(|f| match f.params.first() {
                    Some(crate::frames::Param::Ptr { at, .. }) => Some(*at),
                    _ => None,
                });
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
                first_ptr,
            }
        })
        .collect()
}

/// Lowers every routine the code calls, appending each to `code`; the
/// callables' ids in routine order. Twice: first to find the call graph,
/// each routine lowered with its scenes unknown, then each lowered for
/// the scenes its callers run in (run_scenes.rs), above the staging
/// values its callers keep live (`stage_bases`), the program's suspend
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
    let mut from: HashMap<usize, (Option<usize>, Origin)> = HashMap::new();
    let mut next = 0;
    loop {
        for c in &code[next..] {
            for &(caller, callee, o) in &c.call_sites {
                from.entry(callee).or_insert((caller, o));
            }
        }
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
            code.push(
                lower_routine(m, statics, id, None, site_count, site_pooled, literals)
                    .map_err(|e| called_from(m, &from, id, e))?,
            );
        }
    }
    let scenes = routine_scenes(code, trails, &routine_ids);
    let callers = crate::tear::routine_callers(code, trails, &routine_ids);
    let maps = crate::map_args::routine_maps(m, code, trails, &routine_ids, &scenes);
    let bases = stage_bases(code, trails, &routine_ids);
    code.truncate(trails);
    (*site_count, *site_pooled) = sites;
    for (((&id, scenes), callers), stage_base) in
        routine_ids.iter().zip(scenes).zip(callers).zip(bases)
    {
        let params = maps
            .iter()
            .filter(|((r, _), _)| *r == id)
            .map(|((_, i), n)| (*i, n.clone()))
            .collect();
        code.push(
            lower_routine(
                m,
                statics,
                id,
                Some(Known {
                    scenes,
                    params,
                    callers,
                    stage_base,
                }),
                site_count,
                site_pooled,
                literals,
            )
            .map_err(|e| called_from(m, &from, id, e))?,
        );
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

/// `e`, where a refusal in routine `id` names a place in another file than
/// the program's call of it (a std module's lines have no `.ldh` name at
/// all), with that call: the first call of `id` made from the program's own
/// files, found through the std routines that call it in turn.
fn called_from(
    m: &Model<'_>,
    from: &HashMap<usize, (Option<usize>, Origin)>,
    id: usize,
    e: LowerError,
) -> LowerError {
    let (LowerError::Unsupported { what, at } | LowerError::Unbuilt { what, at }) = &e else {
        return e;
    };
    let own = |o: &Origin| (o.file.0 as usize) < m.own_files();
    let mut cur = id;
    let site = loop {
        match from.get(&cur) {
            Some(&(_, o)) if own(&o) => break Some(o),
            Some(&(Some(caller), _)) => cur = caller,
            _ => break None,
        }
    };
    let Some(o) = site else { return e };
    let call = m.at(&o);
    let file = |s: &str| {
        s.rsplit_once(':')
            .map_or(s.to_owned(), |(f, _)| f.to_owned())
    };
    if file(at) == file(&call) {
        return e;
    }
    let (what, at) = (what.clone(), format!("{at} (called from {call})"));
    match e {
        LowerError::Unbuilt { .. } => LowerError::Unbuilt { what, at },
        _ => LowerError::Unsupported { what, at },
    }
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

/// Each routine's staging base (in `routine_ids`' order): the most
/// staging values any call of it has in use, which its text parameters
/// may point at (a text argument is passed by its staging value's
/// address), so its own statements stage above them (review rv247 F1).
/// A routine's calls count from its own base. `code` is the first
/// lowering's, every routine's with base 0, so a routine's calls are
/// counted from 0 there. The call graph is acyclic (04 §5), so this
/// settles within as many rounds as routines.
fn stage_bases(code: &[ScriptCode], trails: usize, routine_ids: &[usize]) -> Vec<u16> {
    let mut bases = vec![0u16; routine_ids.len()];
    let at = |id: usize| routine_ids.iter().position(|&r| r == id);
    loop {
        let mut changed = false;
        for (i, c) in code.iter().enumerate() {
            let from = if i < trails { 0 } else { bases[i - trails] };
            for &(id, live) in &c.stage_calls {
                let Some(r) = at(id) else { continue };
                if from + live > bases[r] {
                    bases[r] = from + live;
                    changed = true;
                }
            }
        }
        if !changed {
            return bases;
        }
    }
}

/// What a routine's callers tell its second lowering.
struct Known {
    /// The scenes its callers run in.
    scenes: Vec<usize>,
    /// What each map parameter can name in each (map_args.rs).
    params: HashMap<usize, crate::map_args::Names>,
    /// Whether its callers are inside an `allow tear` block (tear.rs).
    callers: crate::tear::Callers,
    /// Its staging base (`stage_bases`).
    stage_base: u16,
}

/// A `proc` or `fn` as K1's routine: its body, ending in `ret` (T5);
/// `known` None while the call graph is being found.
fn lower_routine(
    m: &Model<'_>,
    statics: &Statics,
    id: usize,
    known: Option<Known>,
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
    if let Some(k) = known {
        l.stage_base = k.stage_base;
        l.run_scenes = Some(k.scenes);
        l.param_maps = Some(k.params);
        l.tear.callers = Some(k.callers);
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
