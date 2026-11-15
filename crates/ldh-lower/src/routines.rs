//! K1's routines: every `proc` and `fn` the trails call through a frame
//! (frames.rs), each lowered once, after the trails' code, in first-call
//! order, and each `Op::Call` renumbered from its callable to its routine.

use ldh_ir::lir::{self, EndAction, Op, ScriptOwner, Term};

use crate::LowerError;
use crate::code::{Lower, ScriptCode, Turn};
use crate::model::Model;
use crate::statics::Statics;

/// The routines' code, split off the trails', as LIR.
pub(crate) fn finish(m: &Model<'_>, code: Vec<ScriptCode>, ids: &[usize]) -> Vec<lir::Routine> {
    code.into_iter()
        .zip(ids)
        .map(|(c, &id)| lir::Routine {
            name: m.p.callables[id].name.clone(),
            entry: c.entry,
            blocks: c.blocks,
        })
        .collect()
}

/// Lowers every routine the code calls, appending each to `code`; the
/// callables' ids in routine order.
pub(crate) fn lower_all(
    m: &Model<'_>,
    statics: &Statics,
    code: &mut Vec<ScriptCode>,
    site_count: &mut usize,
    site_pooled: &mut Vec<bool>,
    literals: &mut crate::text::Literals,
) -> Result<Vec<usize>, LowerError> {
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
                site_count,
                site_pooled,
                literals,
            )?);
        }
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

/// A `proc` or `fn` as K1's routine: its body, ending in `ret` (T5).
fn lower_routine(
    m: &Model<'_>,
    statics: &Statics,
    id: usize,
    site_count: &mut usize,
    site_pooled: &mut Vec<bool>,
    literals: &mut crate::text::Literals,
) -> Result<ScriptCode, LowerError> {
    let decl = &m.p.callables[id];
    let o = &decl.origin;
    // The owner is never read: a routine's names are its frame's, and a
    // scene field is at its absolute address (calls.rs).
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
    l.turn = Turn::NESTED;
    let entry = l.new_block(o);
    l.enter(entry);
    l.block(&decl.body.block)?;
    if l.is_open() {
        l.finish(o, Term::Return);
    }
    Ok(l.finish_script(entry))
}
