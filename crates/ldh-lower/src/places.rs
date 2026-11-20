//! Where each block stores `wEmitPos` (06 ▸ Resume; patterns.md K8 raise).

use ldh_ir::lir::{BlockId, Op, Term};

use crate::code::ScriptCode;

/// `wEmitPos` = the turn's place before the first `emit` of each block
/// that runs at its trail's own turn, or in phase 4 (06 ▸ Resume). An
/// `emit` that runs nested on one path and at the own turn on another
/// (in a loop of an entry, or after a branch that waits on one path) has
/// no one place in its block: the own turn's is stored at the start of
/// every resume block instead, which each own path passes in this turn,
/// and phase 4's at an `on hit` handler's entry. An `emit` in a `for`
/// body stores at the end of the block that starts the loop, where the
/// base is still the owner's (K8 raise's slot compare reads it), since in
/// the body it is the item.
pub(crate) fn store_places(code: &mut ScriptCode, place: u8, phase4: Option<u8>) {
    let store_at = |code: &mut ScriptCode, b: BlockId, p: u8, at: At| {
        let ops = &mut code.blocks[b].ops;
        let at = match at {
            At::Start => 0,
            At::End => ops.len(),
            At::BeforeEmit => match ops.iter().position(|op| matches!(op, Op::Emit { .. })) {
                Some(i) => i,
                None => return,
            },
        };
        if !ops[..at].contains(&Op::EmitPlace(p)) {
            ops.insert(at, Op::EmitPlace(p));
        }
    };
    if code.emits.iter().any(|s| s.nested && s.own) {
        let resumes: Vec<BlockId> = code
            .blocks
            .iter()
            .filter_map(|b| match b.term {
                Term::WaitTicks { resume, .. }
                | Term::WaitTicksOf { resume, .. }
                | Term::Yield { resume }
                | Term::WaitEdge { resume, .. }
                | Term::WaitBetween { resume, .. }
                | Term::Rejoin { join: resume, .. } => Some(resume),
                _ => None,
            })
            .collect();
        for b in resumes {
            store_at(code, b, place, At::Start);
        }
        if let Some(p4) = phase4 {
            store_at(code, code.entry, p4, At::Start);
        }
    }
    for site in code.emits.clone() {
        let p = match (site.nested, site.own, phase4) {
            (false, _, _) => place,
            (true, false, Some(p4)) => p4,
            (true, _, _) => continue,
        };
        let at = if site.in_loop {
            At::End
        } else {
            At::BeforeEmit
        };
        store_at(code, site.block, p, at);
    }
}

/// Where in a block a place store goes.
#[derive(Clone, Copy)]
enum At {
    Start,
    BeforeEmit,
    End,
}
