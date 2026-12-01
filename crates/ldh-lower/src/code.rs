//! A script's statements to LIR blocks (06 ▸ LIR; patterns.md §6, §7):
//! every wait a terminator naming its resume block, conditions as
//! branches, `for` over a pool as F1. A construct with no row here is
//! refused by name (stage 4 plan ▸ What binds every leaf).
//!
//! The lowering also knows which blocks a path reaches ([`Lower::reached`]
//! over a `live` flag each block carries): a terminator's targets, a
//! fork's branch entries and the blocks the runtime enters itself. So code
//! after a construct that leaves in every path still lowers, but no block
//! it lands in is reached, and the checks that ask whether a block falls
//! through — a `guard let`'s `else` above all — see the fact the
//! interpreter acts on.

use std::collections::{HashMap, HashSet};

use ldh_ir::ast::{self, ExprKind, Name, Origin, StmtKind};
use ldh_ir::lir::{Block, BlockId, EmitVia, EndAction, Op, Operand, ScriptOwner, Term};

use crate::LowerError;
use crate::code_flow::LoopExits;
use crate::model::Model;
use crate::statics::Statics;
use crate::stmts::stmt_name;

/// Which turns code can run at, over every path to it: inside the entry of
/// an event or `on hit` handler before any wait (`nested`: at its
/// enterer's turn, or in phase 4), at the trail's own turn (`own`), and
/// whether an own path came through a `wait until`'s test (`unstored`),
/// which runs at once as well as at the own turn (T8), so no block on that
/// path runs at the own turn alone to store `wEmitPos` in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Turn {
    pub nested: bool,
    pub own: bool,
    pub unstored: bool,
}

impl Turn {
    pub const NESTED: Turn = Turn {
        nested: true,
        own: false,
        unstored: false,
    };
    pub const OWN: Turn = Turn {
        nested: false,
        own: true,
        unstored: false,
    };

    pub(crate) fn join(self, o: Turn) -> Turn {
        Turn {
            nested: self.nested || o.nested,
            own: self.own || o.own,
            unstored: self.unstored || o.unstored,
        }
    }
}

/// An `emit` in a script: its event, its block, and the turns it can run
/// at (an `emit` in a loop of a handler's entry runs nested on the first
/// pass and at the trail's own turn after the loop's wait).
#[derive(Clone, Copy, Debug)]
pub(crate) struct EmitSite {
    pub event: usize,
    /// The block holding it, or for one in a `for` body (`in_loop`), the
    /// block that starts the loop, where its place is stored.
    pub block: BlockId,
    pub in_loop: bool,
    pub nested: bool,
    pub own: bool,
}

/// A K1 call's first site: `(caller, callee, origin)`, the caller None in
/// a trail.
pub(crate) type CallSite = (Option<usize>, usize, Origin);

/// A lowered script and what the analysis needs to know of it.
pub(crate) struct ScriptCode {
    pub blocks: Vec<Block>,
    pub entry: BlockId,
    pub emits: Vec<EmitSite>,
    /// The suspend sites the script holds, as indexes of the program's.
    pub sites: Vec<usize>,
    /// Those a `race` branch's own code holds, by its trail (branch_sites.rs).
    pub branch_sites: Vec<(usize, usize)>,
    /// Its named `suspend`s' sites, each with the kinds it freezes
    /// (named_sites.rs).
    pub named_sites: Vec<(usize, Vec<usize>)>,
    pub kills: bool,
    pub until_blocks: Vec<BlockId>,
    /// Every `wait N`'s N, for the raise's bound (patterns.md §8).
    pub wait_ns: Vec<u32>,
    /// The callables it calls through K1.
    pub called: Vec<usize>,
    /// Where each was first called from (routines.rs).
    pub call_sites: Vec<CallSite>,
    /// Its K1 calls, each with whether it is inside an `allow tear`
    /// block (tear.rs).
    pub tear_calls: Vec<(usize, bool)>,
    /// Its K1 calls, each with the staging values in use at the call
    /// (routines.rs ▸ stage_bases).
    pub stage_calls: Vec<(usize, u16)>,
    /// The scenes it can run in (run_scenes.rs); None for a routine
    /// lowered only to find what it calls.
    pub run_scenes: Option<Vec<usize>>,
    /// Its K1 calls' map arguments (map_args.rs).
    pub map_calls: Vec<crate::map_args::MapCall>,
    /// The block phase 5 calls to run the trail's `finally` bodies when
    /// it is aborted (finals.rs; trail_code.rs).
    pub abort: Option<BlockId>,
    /// A `when` handler's block that keeps its condition's value
    /// (trail_code.rs ▸ when_edge).
    pub track: Option<BlockId>,
}

/// One script being lowered.
pub(crate) struct Lower<'a> {
    pub m: &'a Model<'a>,
    pub statics: &'a Statics,
    pub owner: ScriptOwner,
    pub end: EndAction,
    /// The turns the code being lowered can run at.
    pub turn: Turn,
    pub blocks: Vec<Block>,
    cur: Option<BlockId>,
    /// The blocks some path reaches, by index: a block is reached when a
    /// terminator [`Lower::finish`] set in a reached block names it, and
    /// the block a lowering starts at (the first [`Lower::enter`]). A
    /// block [`Lower::here`] opens for code after one that ended is not
    /// reached, and neither is a construct's join when no path falls into
    /// it ([`Lower::reached`]).
    live: Vec<bool>,
    /// Whether any block has been entered yet: the first one is where the
    /// lowering starts, which every path begins at.
    started: bool,
    /// The enclosing loops' heads and exits, innermost last.
    pub loops: Vec<LoopExits>,
    /// Each enclosing `for` walk's `break` jumps, innermost last: the
    /// blocks whose `Goto` is aimed at the walk's end when it is lowered.
    pub(crate) walk_breaks: Vec<Vec<BlockId>>,
    /// The `suspend others` bodies being lowered, innermost last: each
    /// one's site, and how many loops enclosed it.
    pub(crate) suspends: Vec<(usize, usize)>,
    /// The trail this script lowers, as an index in its owner's trails.
    pub own_trail: usize,
    /// Whether an `emit` or phase 4 takes a null record of this trail for
    /// idle: an `on E` or `on hit` handler's (races.rs ▸
    /// end_with_others_left).
    pub null_is_idle: bool,
    /// The trail whose record the code being lowered stores to: a `race`
    /// branch's after the first (races.rs).
    pub cur_trail: usize,
    /// The `race` and `par` statements whose branches are being lowered,
    /// innermost last (finals.rs).
    pub in_race: Vec<crate::finals::RaceScope>,
    /// The locals each `race` or `par` with a `finally` in this trail
    /// sees, by the statement's origin (finals.rs ▸ scopes).
    pub final_scopes: HashMap<Origin, Vec<crate::finals::Bound>>,
    /// The block after each `finally` body being lowered, innermost last:
    /// where a `return` in it goes (finally_stmts.rs).
    pub final_exits: Vec<BlockId>,
    pub locals: HashMap<u32, Operand>,
    /// Record- and vector-typed locals, as their leaves (parts.rs).
    pub local_parts: HashMap<u32, Vec<Operand>>,
    /// The locals some statement of a block being lowered writes
    /// (written.rs), gathered as each block is entered: each a local's
    /// slot, which no other local of the code shares.
    pub written: HashSet<u32>,
    /// Locals whose temporary a wait ended.
    pub dead: Vec<u32>,
    /// Locals bound to their owner's storage, which a wait keeps
    /// (trail_frames.rs).
    pub stored: HashSet<u32>,
    /// Each local's binder, for one to be given storage (held.rs).
    pub binder_origins: HashMap<u32, Origin>,
    /// Whether this code runs with its owner's record at the base, so a
    /// local can be kept there (held.rs): a trail's.
    pub keeps_locals: bool,
    pub next_temp: u8,
    /// Whether a place read becomes a temporary at once (pinned.rs).
    pub pin_reads: bool,
    /// The `for` item's slot and kind while lowering its body, and the
    /// block that starts the loop (ends in [`Term::ForPool`]).
    pub item: Option<(u32, usize)>,
    pub for_head: Option<BlockId>,
    /// The `for` item's generation as its iteration began (recycle_refs.rs).
    pub item_gen: Option<Operand>,
    pub binders: Vec<u32>,
    /// `on hit` binders a wait ended: phase 4 keeps the other slot in
    /// `hOther` only while it enters the handler (patterns.md Errata 12),
    /// so a read after a wait would see whatever pair it entered last.
    pub dead_binders: Vec<u32>,
    /// The kind an `on hit` handler's binder names.
    pub hit_kind: Option<usize>,
    /// Locals bound to a spawn of a single kind, by slot: each names that
    /// kind's one slot (patterns.md K7).
    pub single_refs: HashMap<u32, usize>,
    /// The procs being inlined, innermost last.
    pub inlining: Vec<usize>,
    /// Statements copied into this script by calls in place so far.
    pub copied: usize,
    /// Each inlined proc's exit block, innermost last, and whether its
    /// call was inside a `for` body (its `return` leaves only the loops
    /// the proc opened); for an awaited task's, how many races were
    /// being lowered at its `await`, whose trail its exit runs at: a
    /// `return` in it leaves the races the task entered (tasks.rs).
    pub inline_exits: Vec<(BlockId, bool, Option<usize>)>,
    /// Per entry of `inline_exits`, the staging values in use at that
    /// call's entry: its caller's, which its statements may still read
    /// (a text argument passed by its staging value's address).
    stage_floors: Vec<u16>,
    /// The staging values in use when a statement outside any body lowered
    /// in place begins: 0 in a trail; in a K1 routine, the most any of its
    /// callers has in use at a call, which its text parameters may point
    /// at (routines.rs ▸ stage_bases; review rv247 F1).
    pub stage_base: u16,
    /// Its K1 calls, each with the staging values in use at the call.
    pub stage_calls: Vec<(usize, u16)>,
    /// How many task `return`s have rejoined their task's trail from a
    /// later branch (races.rs ▸ task_return).
    pub task_rejoins: usize,
    /// While a walk whose body waits is lowered, where its cursor is
    /// parked across a wait (repeats.rs ▸ WalkBytes).
    pub walk_park: Option<u16>,
    /// The callable whose routine this is (K1), None for a trail's code.
    pub routine: Option<usize>,
    /// The callables this code calls through K1, first call first.
    pub called: Vec<usize>,
    /// The first call of each, where from.
    pub call_sites: Vec<CallSite>,
    /// Its K1 calls' map arguments, and in a routine what each map
    /// parameter can name by scene (map_args.rs); None while unknown.
    pub map_calls: Vec<crate::map_args::MapCall>,
    pub param_maps: Option<HashMap<usize, crate::map_args::Names>>,
    /// The frames of the tasks being lowered inline (T18), innermost
    /// last, and the `await`s that reached each (frames.rs ▸ TaskPath).
    pub tasks: Vec<crate::frames::Frame>,
    pub task_path: crate::frames::TaskPath,
    /// An awaited task's value, by its `await`'s origin, from the task's
    /// end until its statement reads it (tasks.rs ▸ await_value).
    pub awaited: Option<(Origin, Vec<Operand>)>,
    /// The shared bodies this trail's `await`s jump into, each lowered
    /// once its sites are all known (shares.rs; tasks.rs ▸ lower_shared).
    pub(crate) shared: Vec<crate::tasks::SharedBody>,
    /// The scenes this code can run in (run_scenes.rs); None while a
    /// routine is lowered only to find what it calls.
    pub run_scenes: Option<Vec<usize>>,
    pub emits: Vec<EmitSite>,
    pub sites: Vec<usize>,
    /// Each site lowered on a `race` branch's trail, as (trail, site).
    pub branch_sites: Vec<(usize, usize)>,
    /// The sites given out ahead to the `suspend`s in the branches of the
    /// races being lowered, by statement (branch_sites.rs).
    pub reserved_sites: HashMap<Origin, usize>,
    pub named_sites: Vec<(usize, Vec<usize>)>,
    /// Each wait to issue's test of a byte of `wSuspend`, as (block, op,
    /// byte): its mask, every site but this script's own, is known once
    /// the script is lowered (named_sites.rs).
    pub issue_masks: Vec<(BlockId, usize, u16)>,
    pub kills: bool,
    pub until_blocks: Vec<BlockId>,
    pub wait_ns: Vec<u32>,
    /// The program's suspend sites, which this script's add to.
    pub site_count: &'a mut usize,
    pub site_pooled: &'a mut Vec<bool>,
    /// The program's text literals, which this script's add to.
    pub literals: &'a mut crate::text::Literals,
    /// The `allow tear` blocks around the code (tear.rs).
    pub tear: crate::tear::Tear,
    /// What a stop on the owner's own kill involves (kills.rs).
    pub stops: crate::kills::StopState,
    /// `line`'s word while a raster band's fill runs (raster.rs).
    pub band_line: Option<Operand>,
    /// An array's `any` or `all` counter while its predicate is lowered
    /// (any_arrays.rs).
    pub(crate) counter: crate::any_arrays::Counter,
    /// Set by a `guard let` whose value no program can have: the rest of
    /// the block is unreachable and is not lowered (03 ▸ Protocols,
    /// Revision 1366).
    pub(crate) dead_after: bool,
}

/// The bytes of HRAM temporaries the backend has (patterns.md §1:
/// `hT0`…`hT7`); the lowering numbers more on into a spill area (spills.rs).
pub(crate) const TEMPS: u8 = ldh_ir::lir::TEMP_BYTES;

impl<'a> Lower<'a> {
    pub fn new(
        m: &'a Model<'a>,
        statics: &'a Statics,
        owner: ScriptOwner,
        end: EndAction,
        site_count: &'a mut usize,
        site_pooled: &'a mut Vec<bool>,
        literals: &'a mut crate::text::Literals,
    ) -> Self {
        Lower {
            m,
            statics,
            owner,
            end,
            turn: Turn::OWN,
            blocks: Vec::new(),
            cur: None,
            live: Vec::new(),
            started: false,
            loops: Vec::new(),
            walk_breaks: Vec::new(),
            suspends: Vec::new(),
            own_trail: 0,
            null_is_idle: false,
            cur_trail: 0,
            in_race: Vec::new(),
            final_scopes: HashMap::new(),
            final_exits: Vec::new(),
            locals: HashMap::new(),
            local_parts: HashMap::new(),
            written: HashSet::new(),
            dead: Vec::new(),
            stored: HashSet::new(),
            binder_origins: HashMap::new(),
            keeps_locals: false,
            next_temp: 0,
            pin_reads: false,
            item: None,
            for_head: None,
            item_gen: None,
            binders: Vec::new(),
            dead_binders: Vec::new(),
            hit_kind: None,
            single_refs: HashMap::new(),
            inlining: Vec::new(),
            copied: 0,
            inline_exits: Vec::new(),
            stage_floors: Vec::new(),
            stage_base: 0,
            stage_calls: Vec::new(),
            task_rejoins: 0,
            walk_park: None,
            routine: None,
            called: Vec::new(),
            call_sites: Vec::new(),
            map_calls: Vec::new(),
            param_maps: None,
            tasks: Vec::new(),
            task_path: Vec::new(),
            awaited: None,
            shared: Vec::new(),
            run_scenes: Some(crate::run_scenes::of_owner(statics, owner)),
            emits: Vec::new(),
            sites: Vec::new(),
            branch_sites: Vec::new(),
            reserved_sites: HashMap::new(),
            named_sites: Vec::new(),
            issue_masks: Vec::new(),
            kills: false,
            until_blocks: Vec::new(),
            wait_ns: Vec::new(),
            site_count,
            site_pooled,
            literals,
            tear: crate::tear::Tear::default(),
            stops: crate::kills::StopState::default(),
            band_line: None,
            counter: None,
            dead_after: false,
        }
    }

    pub fn finish_script(mut self, entry: BlockId) -> ScriptCode {
        self.fill_issue_masks();
        ScriptCode {
            blocks: self.blocks,
            entry,
            emits: self.emits,
            sites: self.sites,
            branch_sites: self.branch_sites,
            named_sites: self.named_sites,
            kills: self.kills,
            until_blocks: self.until_blocks,
            wait_ns: self.wait_ns,
            called: self.called,
            call_sites: self.call_sites,
            tear_calls: self.tear.calls,
            stage_calls: self.stage_calls,
            run_scenes: self.run_scenes,
            map_calls: self.map_calls,
            abort: None,
            track: None,
        }
    }

    pub fn unsupported(&self, what: &str, o: &Origin) -> LowerError {
        LowerError::Unsupported {
            what: what.to_owned(),
            at: self.m.at(o),
        }
    }

    /// A new, open-ended block at `o`'s line.
    pub fn new_block(&mut self, o: &Origin) -> BlockId {
        let (file, line) = self.m.position(o);
        self.blocks.push(Block {
            file,
            line,
            ops: Vec::new(),
            term: Term::Return,
            trail: (self.cur_trail != self.own_trail).then_some(self.cur_trail),
        });
        self.live.push(false);
        self.blocks.len() - 1
    }

    pub fn enter(&mut self, b: BlockId) {
        // The block a lowering starts at is reached whatever its edges: a
        // script's first block has no terminator naming it.
        if !self.started {
            self.live[b] = true;
            self.started = true;
        }
        self.cur = Some(b);
    }

    /// Whether there is a block to append to: `here` makes one if the
    /// code before it ended. A question about whether a path falls out of
    /// what was just lowered is [`Lower::reached`]'s.
    pub fn has_block(&self) -> bool {
        self.cur.is_some()
    }

    /// Whether a path reaches the code being lowered: the block it is in
    /// is one some terminator (or the start) leads to. Code after a
    /// construct that leaves in every path is dead — `here` opens a block
    /// for it, which no edge names — so a block's end is no fall-through
    /// however much dead code follows it.
    pub(crate) fn reached(&self) -> bool {
        self.cur.is_some_and(|b| self.live[b])
    }

    /// Ends the path being lowered where no terminator does: a construct
    /// whose every pass leaves has no fall-through, so what follows it is
    /// dead, and `here` opens a block for it that no edge names.
    pub(crate) fn no_fall_through(&mut self) {
        self.cur = None;
    }

    /// Where the code lowered from here on starts: the block count and the
    /// current block's ops ([`Lower::emitted_since`]).
    pub(crate) fn mark(&self) -> (usize, Option<(BlockId, usize)>) {
        (
            self.blocks.len(),
            self.cur.map(|b| (b, self.blocks[b].ops.len())),
        )
    }

    /// The ops and blocks lowered since `mark`: a task copy's size in the
    /// units the share threshold counts (shares.rs).
    pub(crate) fn emitted_since(&self, mark: (usize, Option<(BlockId, usize)>)) -> usize {
        let (blocks, cur) = mark;
        let mut n = self.blocks.len() - blocks;
        n += self.blocks[blocks..]
            .iter()
            .map(|b| b.ops.len())
            .sum::<usize>();
        if let Some((b, ops)) = cur {
            n += self.blocks[b].ops.len() - ops;
        }
        n
    }

    /// Marks `b` reached where no terminator does: a block the runtime
    /// enters itself (a trail's abort entry, a `when` handler's track
    /// block). A fork's branch entries are marked where its op is emitted
    /// ([`Lower::op`]).
    pub(crate) fn reach(&mut self, b: BlockId) {
        self.live[b] = true;
    }

    /// The current block, made if the one before ended (code after a
    /// `kill` or a `goto` is never reached, but still lowers).
    pub(crate) fn here(&mut self, o: &Origin) -> BlockId {
        match self.cur {
            Some(b) => b,
            None => {
                let b = self.new_block(o);
                self.cur = Some(b);
                b
            }
        }
    }

    pub fn op(&mut self, o: &Origin, op: Op) {
        let b = self.here(o);
        // A fork is the one op that jumps: each later branch's record
        // resumes at its entry block (races.rs), so that block is reached
        // where the fork is.
        if self.live[b]
            && let Op::Fork { branches } = &op
        {
            for &(_, entry) in branches {
                self.live[entry] = true;
            }
        }
        self.blocks[b].ops.push(op);
    }

    pub fn finish(&mut self, o: &Origin, term: Term) {
        let b = self.here(o);
        // The blocks a reached terminator names are reached too; one set
        // in a block no path reaches names nothing, so the dead code after
        // a leaving construct stays dead however far it runs on.
        if self.live[b] {
            self.mark_reached(&term);
        }
        self.blocks[b].term = term;
        self.cur = None;
    }

    /// Marks every block `term` can pass control to as reached.
    fn mark_reached(&mut self, term: &Term) {
        let live = &mut self.live;
        let mut mark = |b: BlockId| {
            if let Some(slot) = live.get_mut(b) {
                *slot = true;
            }
        };
        match term {
            Term::Goto(b) | Term::Yield { resume: b } | Term::Rejoin { join: b, .. } => mark(*b),
            // A wait's resume is the block its return runs at, so it is
            // reached whenever the wait is; a `wait until`'s or a press's
            // test block too (it runs at once or at the edge).
            Term::WaitTicks { resume, .. }
            | Term::WaitTicksOf { resume, .. }
            | Term::WaitBetween { resume, .. } => mark(*resume),
            Term::WaitUntil { cond, resume } => {
                mark(*cond);
                mark(*resume);
            }
            Term::WaitEdge { edge, resume } => {
                mark(*edge);
                mark(*resume);
            }
            Term::If {
                then, otherwise, ..
            } => {
                mark(*then);
                mark(*otherwise);
            }
            Term::ForPool { body, done, .. } | Term::ForNext { body, done, .. } => {
                mark(*body);
                mark(*done);
            }
            Term::Return | Term::End(_) | Term::GotoScene { .. } => {}
        }
    }

    /// A block that returns, for an untaken guard or edge.
    pub fn ret_block(&mut self, o: &Origin) -> BlockId {
        self.new_block(o)
    }

    pub fn block(&mut self, stmts: &ast::Block) -> Result<(), LowerError> {
        // A local's scope is the rest of its block, so its writes are
        // known once the block that declares it is entered.
        self.written.extend(crate::written::written_locals(stmts));
        self.dead_after = false;
        for s in stmts {
            let keep = self.next_temp;
            self.enter_stmt(&s.origin)?;
            self.stmt(s)?;
            self.leave_stmt(&s.origin)?;
            // A `let` keeps its temporaries, which hold its local, unless
            // the local is a frame's or its owner's storage's (a union's
            // `guard let` and a destructuring `let` too).
            let held = match &s.kind {
                StmtKind::Let { binder, .. } => {
                    !self.framed() && !self.stored.contains(&binder.slot.0)
                }
                StmtKind::Destructure { .. } => !self.framed(),
                _ => crate::unions::binds_locals(s) && !self.framed(),
            };
            if self.next_temp > keep && !held {
                self.next_temp = keep;
            }
            // A `guard let` of a value no program can have leaves the rest
            // of this block unreachable (03 ▸ Protocols, Revision 1366).
            if std::mem::take(&mut self.dead_after) {
                break;
            }
        }
        Ok(())
    }

    /// After a wait: no temporary survives (patterns.md §1), and the code
    /// runs at the trail's own turn; after a `wait until`, also wherever
    /// it ran before, since a true condition costs no tick (T8).
    pub(crate) fn waited(&mut self, until: bool) {
        self.kill_locals();
        self.next_temp = 0;
        self.stops_waited();
        self.turn = if until {
            Turn {
                own: true,
                unstored: true,
                ..self.turn
            }
        } else {
            Turn::OWN
        };
    }

    /// Ends every local's temporary, and every `on hit` binder: a read of
    /// one after this is a local, or the other slot, live across a wait.
    pub(crate) fn kill_locals(&mut self) {
        // A local in its owner's storage outlives the wait.
        let stored = &self.stored;
        let (keep, gone): (HashMap<_, _>, HashMap<_, _>) =
            self.locals.drain().partition(|(k, _)| stored.contains(k));
        self.locals = keep;
        self.dead.extend(gone.into_keys());
        let (keep, gone): (HashMap<_, _>, HashMap<_, _>) = self
            .local_parts
            .drain()
            .partition(|(k, _)| stored.contains(k));
        self.local_parts = keep;
        self.dead.extend(gone.into_keys());
        self.dead_binders.append(&mut self.binders);
    }

    /// Enters a body lowered in place (an inlined proc's, an awaited
    /// task's, a `cut`'s), leaving by `exit` (see `inline_exits`).
    pub(crate) fn enter_inline(&mut self, exit: BlockId, in_for: bool, races: Option<usize>) {
        self.inline_exits.push((exit, in_for, races));
        self.stage_floors.push(self.literals.stage);
    }

    /// Leaves the innermost body [`Self::enter_inline`] entered.
    pub(crate) fn leave_inline(&mut self) {
        self.inline_exits.pop();
        self.stage_floors.pop();
    }

    pub(crate) fn stmt_unpinned(&mut self, s: &ast::Stmt) -> Result<(), LowerError> {
        let o = &s.origin;
        // Each statement's stored texts stage afresh (text_store.rs), but
        // not over a value an inlined call's caller, or a routine's, staged,
        // which its statements may still read: no value a statement stages
        // outlives it, so sibling statements share theirs (review rv244 F2,
        // rv247 F1).
        self.literals.stage = self.stage_floors.last().copied().unwrap_or(self.stage_base);
        // A proc holding an `emit`, `goto`, `kill`, spawn or `suspend` is
        // placed in its caller (placed.rs), so no K1 routine holds one.
        if self.routine.is_some()
            && matches!(
                s.kind,
                StmtKind::Emit { .. }
                    | StmtKind::Kill(ast::KillTarget::SelfActor)
                    | StmtKind::Goto { .. }
                    | StmtKind::Suspend { .. }
                    | StmtKind::Spawn { .. }
            )
        {
            return Err(LowerError::Internal(format!(
                "{} in a K1 routine at {}",
                stmt_name(&s.kind),
                self.m.at(o)
            )));
        }
        if self.routine.is_some() && matches!(s.kind, StmtKind::Wait(_) | StmtKind::Cut { .. }) {
            return Err(self.unsupported(
                &format!(
                    "{} in a proc or fn (K1's callees never wait)",
                    stmt_name(&s.kind)
                ),
                o,
            ));
        }
        // A task's value: the task first, then the statement as any
        // `let` or assignment, reading it from the site's frame.
        if let Some((value, call)) = crate::tasks::task_value(s) {
            self.await_value(o, value, call)?;
        }
        let done = self.stmt_kind(s);
        self.awaited = None;
        done
    }

    fn stmt_kind(&mut self, s: &ast::Stmt) -> Result<(), LowerError> {
        let o = &s.origin;
        if let StmtKind::Let { binder, .. } = &s.kind {
            self.binder_origins.insert(binder.slot.0, binder.origin);
        }
        match &s.kind {
            StmtKind::Let { value, .. } | StmtKind::Assign { value, .. }
                if crate::text_waits::kept_choice(value) =>
            {
                self.keep_choice(o, s)?;
            }
            StmtKind::Let { binder, value } if self.framed() => {
                self.let_in_frame(o, binder.slot, value)?;
            }
            StmtKind::Let { binder, value } if crate::for_arrays::is_snapshot(binder) => {
                self.let_snapshot(o, binder, value)?;
            }
            StmtKind::Let { binder, value } if self.trail_local(binder).is_some() => {
                let cells = self.trail_local(binder).unwrap_or_default();
                self.let_trail_local(o, binder, value, cells)?;
            }
            StmtKind::Return(None)
                if self.inline_exits.is_empty()
                    && self.routine.is_none()
                    && self.tasks.is_empty() =>
            {
                self.trail_return(o)?;
            }
            StmtKind::Return(v) => self.return_stmt(o, v.as_ref())?,
            StmtKind::Race { .. } => self.race_stmt(s, false)?,
            StmtKind::Par { .. } => self.race_stmt(s, true)?,
            StmtKind::Suspend { body, .. } if !self.final_exits.is_empty() => {
                self.final_suspend(body)?;
            }
            StmtKind::Emit { .. } if !self.in_race.is_empty() => {
                return Err(
                    self.unsupported(&format!("{} in a `race` branch", stmt_name(&s.kind)), o)
                );
            }
            StmtKind::Let { binder, value }
                if crate::composite::is_composite(&value.ty)
                    || crate::composite::is_array(&value.ty)
                    || self.checked_ref(&value.ty) =>
            {
                self.let_parts(o, binder.slot, value)?;
            }
            StmtKind::Let { binder, value } => {
                let t = self.temp(&value.ty, o)?;
                self.expr_into(value, t.clone())?;
                self.locals.insert(binder.slot.0, t);
            }
            StmtKind::Assign { place, value } if crate::bg_pal::is_bg_pal(place) => {
                let palette = match &value.kind {
                    ExprKind::Name(Name::Asset(a)) => crate::bg_pal::index(self.m.p, *a),
                    _ => None,
                };
                let Some(i) = palette else {
                    return Err(self.unsupported(
                        "`bg.pal` set to a palette value that is not a palette's name",
                        o,
                    ));
                };
                self.op(o, Op::BgPal(i));
            }
            StmtKind::Assign { place, value } => {
                self.assign(o, place, value)?;
                // The interpreter holds the camera after each write to it.
                if crate::camera::is_camera(place) {
                    self.op(o, Op::CameraClamp);
                }
            }
            StmtKind::If {
                clauses,
                then,
                otherwise,
            } => self.if_stmt(o, clauses, then, otherwise.as_ref())?,
            StmtKind::Match { scrutinee, arms } => self.match_stmt(o, scrutinee, arms)?,
            StmtKind::While { cond, body, .. } => self.while_stmt(o, cond, body)?,
            StmtKind::For { source, body } => self.for_stmt(o, source, body)?,
            StmtKind::Repeat { count, body } => self.repeat_stmt(o, count, body)?,
            StmtKind::Break | StmtKind::Continue => {
                self.break_stmt(o, matches!(s.kind, StmtKind::Break))?;
            }
            StmtKind::Wait(w) => self.wait(o, w)?,
            StmtKind::Cut { fade, body } => self.cut_stmt(o, fade.unwrap_or(0), body)?,
            StmtKind::Emit { event, args } => {
                let tear = self.emit_tears(o)?;
                if !args.is_empty() {
                    self.store_payload(o, *event, args)?;
                }
                let turn = self.turn;
                if turn.nested && turn.own && turn.unstored {
                    return Err(self.unsupported(
                        "an `emit` that can run both in an entry and after a `wait until`",
                        o,
                    ));
                }
                let event = self.m.event_ix(*event);
                let via = match self.owner {
                    ScriptOwner::Scene(sc) => EmitVia::Direct(sc),
                    ScriptOwner::Kind(_) => EmitVia::Vector,
                };
                let here = self.here(o);
                // The `let`s before it hold the temporaries from 0 up to
                // `next_temp` (block ▸ only a `let` keeps its temporary).
                self.op(
                    o,
                    Op::Emit {
                        event,
                        via,
                        live_temps: self.next_temp.min(TEMPS),
                        tear,
                    },
                );
                self.emits.push(EmitSite {
                    event,
                    block: self.for_head.unwrap_or(here),
                    in_loop: self.for_head.is_some(),
                    nested: turn.nested,
                    own: turn.own,
                });
                self.stop_if_emit_killed(o)?;
            }
            StmtKind::Kill(ast::KillTarget::SelfActor) => {
                if matches!(self.owner, ScriptOwner::Scene(_)) || self.item.is_some() {
                    return Err(self.unsupported("this `kill`", o));
                }
                // Its own `kill` marks the slot, then stops the trail at the
                // statement, running the `finally` bodies of what it is in
                // (04 ▸ 4): a walk of its pool there skips this actor.
                self.op(o, Op::Kill);
                self.leave_races(o, 0, true)?;
                self.zero_for_kill(o);
                self.kills = true;
                self.finish(o, Term::End(self.end));
            }
            StmtKind::Kill(ast::KillTarget::Actor(e)) => self.kill_other(o, e)?,
            // Each value is copied into its local's own temporaries before
            // the next is evaluated, and no value can name a binder of its
            // own statement, so binding one at a time binds after every
            // value, as 04 §5 has it.
            StmtKind::Destructure { bindings } => {
                for (binder, value) in bindings {
                    let one = ast::Stmt {
                        origin: *o,
                        kind: StmtKind::Let {
                            binder: *binder,
                            value: value.clone(),
                        },
                    };
                    self.stmt_unpinned(&one)?;
                }
            }
            StmtKind::Goto { scene, seamless } => self.goto_stmt(o, *scene, *seamless)?,
            StmtKind::Suspend { which, body } => self.suspend_stmt(o, which, body)?,
            StmtKind::Spawn {
                spawn,
                otherwise: None,
            } => self.spawn(o, spawn, None)?,
            StmtKind::Spawn {
                spawn,
                otherwise: Some(b),
            } => self.spawn_else(o, spawn, b)?,
            StmtKind::Guard { clauses, otherwise } => self.guard(o, clauses, otherwise)?,
            StmtKind::Play(e) => self.play(o, e)?,
            StmtKind::Music(m) => self.music_stmt(o, m)?,
            StmtKind::Call(c) => self.call_stmt(o, c)?,
            StmtKind::Text(t) => self.text_stmt(o, t)?,
            StmtKind::Anim(a) => self.anim_stmt(o, *a)?,
            StmtKind::Await(ast::Wait::Task(call)) => {
                self.await_task(o, call)?;
            }
            StmtKind::Await(w) => self.await_builtin(o, w)?,
            StmtKind::AllowTear(body) => self.allow_tear_stmt(body)?,
            other => return Err(self.unsupported(stmt_name(other), o)),
        }
        Ok(())
    }
}
