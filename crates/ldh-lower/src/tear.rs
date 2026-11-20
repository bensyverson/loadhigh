//! `allow tear { }` blocks (04 §7 ▸ A group over B; question 518): a
//! write made while the code runs inside the block opts its tick's group
//! in to tearing, as the scene-level flag does (run_scenes.rs ▸
//! allow_tear). The interpreter's opt-in follows the frames that hold the
//! block's marker (ldh-interp trail.rs ▸ Opted), so on the ROM it is the
//! block's lexical extent: its own statements, a race branch, a `finally`
//! or an inlined proc's or task's body lowered inside it, across any wait
//! there. A K1 routine is lowered once, so its writes opt in when every
//! call that reaches it is inside a block, and are refused by name when
//! some are and some are not (unless every scene it runs in is declared
//! `allow tear`). An `emit` inside the block opts in its handlers' writes
//! until they wait, which their shared code cannot follow statically: the
//! emit is marked (`Op::Emit`'s `tear`), and the ROM opts in every append
//! made while its handlers run (patterns.md Errata 261).

use ldh_ir::ast::Origin;

use crate::LowerError;
use crate::code::{Lower, ScriptCode};

/// What a K1 routine's callers are: inside an `allow tear` block at the
/// call, outside one, or both.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Callers {
    pub inside: bool,
    pub outside: bool,
}

/// The lowering's view of the blocks around the code being lowered.
#[derive(Clone, Debug, Default)]
pub(crate) struct Tear {
    /// How many `allow tear` blocks enclose the statement being lowered.
    pub depth: u32,
    /// A routine's callers (None in a trail's code, or while the call
    /// graph is being found).
    pub callers: Option<Callers>,
    /// Each K1 call this code makes, and whether it is inside a block.
    pub calls: Vec<(usize, bool)>,
}

impl Lower<'_> {
    /// Whether the code being lowered is inside a block: lexically, or as
    /// a routine whose every caller is. Refused by name for a routine
    /// called both inside and outside one, unless `scene_flag` (every
    /// scene it runs in is declared `allow tear`) settles it.
    pub(crate) fn tear_block(
        &self,
        what: &str,
        o: &Origin,
        scene_flag: bool,
    ) -> Result<bool, LowerError> {
        if self.tear.depth > 0 {
            return Ok(true);
        }
        match self.tear.callers {
            Some(Callers {
                inside: true,
                outside: true,
            }) if !scene_flag => Err(self.unsupported(
                &format!(
                    "a {what} in a proc called both inside and outside an `allow tear` block (one routine's flag)"
                ),
                o,
            )),
            Some(Callers { inside, .. }) => Ok(inside),
            None => Ok(false),
        }
    }

    /// `allow tear { body }`.
    pub(crate) fn allow_tear_stmt(&mut self, body: &ldh_ir::ast::Block) -> Result<(), LowerError> {
        self.tear.depth += 1;
        let out = self.block(body);
        self.tear.depth -= 1;
        out
    }

    /// Whether an `emit` opts in its handlers' writes until they wait: it
    /// is inside a block, and not every scene the code runs in is declared
    /// `allow tear` (where those writes opt in anyway). The ROM marks the
    /// emit's dispatch at run time (ldh-gb queue.asm, QReserve), since
    /// the handlers' code is shared with emits outside a block.
    pub(crate) fn emit_tears(&self, o: &Origin) -> Result<bool, LowerError> {
        let every = self.every_scene_tears();
        Ok(!every && self.tear_block("`emit`", o, every)?)
    }

    /// Notes a K1 call of callable `id` at this point.
    pub(crate) fn note_tear_call(&mut self, id: usize) {
        let inside = self.tear.depth > 0;
        if !self.tear.calls.contains(&(id, inside)) {
            self.tear.calls.push((id, inside));
        }
    }
}

/// Each routine's callers (in `routine_ids`' order), through any chain of
/// calls: a call inside a block, or any call from a routine whose callers
/// are inside one, reaches its callee inside. The call graph is acyclic
/// (04 §5), so this settles within as many rounds as routines.
pub(crate) fn routine_callers(
    code: &[ScriptCode],
    trails: usize,
    routine_ids: &[usize],
) -> Vec<Callers> {
    let mut out = vec![Callers::default(); routine_ids.len()];
    let at = |id: usize| routine_ids.iter().position(|&r| r == id);
    loop {
        let mut changed = false;
        for (i, c) in code.iter().enumerate() {
            let from = if i < trails {
                Callers {
                    inside: false,
                    outside: true,
                }
            } else {
                out[i - trails]
            };
            for &id in &c.called {
                let Some(r) = at(id) else { continue };
                let site = |inside: bool| c.tear_calls.contains(&(id, inside));
                // A call this code made without a note (a runtime call,
                // effects.rs, voices.rs) is outside any block.
                let noted = site(true) || site(false);
                let mut add = Callers::default();
                if site(true) {
                    add.inside = from.inside || from.outside;
                }
                if site(false) || !noted {
                    add.inside |= from.inside;
                    add.outside |= from.outside;
                }
                let next = Callers {
                    inside: out[r].inside || add.inside,
                    outside: out[r].outside || add.outside,
                };
                if next != out[r] {
                    out[r] = next;
                    changed = true;
                }
            }
        }
        if !changed {
            break;
        }
    }
    out
}
