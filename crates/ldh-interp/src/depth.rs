//! The nesting guard: how deep the interpreter's recursion may go before
//! the run stops with `Limit::Depth`, sized so that the programs measured
//! below stop before they overflow a 2 MiB thread (review rv22 M11, rv25
//! F1 and F8). It is a measured bound, not a proof: a frame that grows
//! past its weight, or a recursion path that charges nothing, breaks it.
//!
//! Nesting is counted in units of `UNIT_BYTES` of a debug build's stack.
//! Every host recursion charges its weight for each level, at one place on
//! the cycle: `eval` (with `binary`'s right operand, the nesting forms, and
//! user and built-in calls), a callable's body run (from an expression or a
//! statement), a race branch's run, a `finally` run, an `emit`'s handler
//! entries, a spawn's defaults and arguments, an abort of races nested
//! in branches, and a stored text's hole shown in turn (text.rs ▸
//! show_hole). Blocks and loops are frames in a trail's `Vec`, not host
//! recursion, and a left-nested chain of operators is folded in a loop
//! (arith.rs ▸ left_chain). One recursion charges nothing: race.rs ▸
//! freeze_waits (a few dozen bytes a level, run from phase 3's top level).
//! (A constant's first read through a `fn` charged nothing either until
//! the typed-AST port, leaf 52Pfen; it charges `CONST_WEIGHT` now.)
//!
//! A walk over a type or a value goes as deep as the type nests, which
//! the checker does not bound: a chain of 2,500 records checks clean.
//! `check_nesting` stops a type nested past `MAX_NESTING` before power-on,
//! and the walks that run at any call depth are worklists, costing heap,
//! not stack (leaf iwIdHS, 2026-11-15): value.rs ▸ `Storage::of_type`,
//! `Storage::zero`, `holds` and `same_type`, start.rs ▸ start_image and
//! reaches_a_default, arith.rs ▸ stored_equal, wlog.rs ▸ leaves and
//! trace.rs ▸ flatten. (This said start_image was bounded by how deep
//! `Storage::of_type` went when the model was read, which was wrong: that
//! bounded nothing, since `of_type` recursed without limit and start_image
//! ran on top of whatever the guard had charged, so a 109-deep spawn chain
//! starting a 250-deep record overflowed, review rv105 F1.) What is still
//! recursive is the derived `Clone`, `Drop` and `PartialEq` of `Val` and
//! `Storage` (a manual `Drop` would forbid moving a value out of its
//! variant), and a test's harness_show.rs ▸ show; `MAX_NESTING` bounds
//! them. Measured 2026-11-15 with `rv28::stack::measure` to 2 KiB: a
//! `var` of a record nested 251 deep with no default, started, traced and
//! dropped, needs 263,224 bytes and 51 levels 51,064, 1,061 bytes a level
//! (`nest_zero_250`, `nest_zero_50`), which by elimination is the derived
//! walks (not measured one by one); a copy and a comparison of one add 16,320
//! (`nest_copy_250`). 256 levels of them take 272 KB, inside the 312 KB a
//! 2 MiB thread has past `BUDGET_BYTES` and the tick's 16,496, and every
//! case of deep_types.rs runs at the top of a 109-deep spawn chain (110
//! stops at the guard). Before the worklists a start took 3,274 bytes a
//! level (`nest_start_*`: 820,144 at 251 levels, 165,304 at 51) and a zero
//! 1,632 (410,104 and 83,704). `spawn_300` needs 1,540,264 bytes with
//! these worklists (to 2 KiB), past the 1,492,187 of leaf gmzbwX's
//! paragraph below (to 4 KiB); no base build was compared, so whether this change or the
//! commits between grew it is not known, but the spawn path's frames
//! (lifecycle.rs ▸ start_fields, start.rs ▸ start_of) changed only in
//! start_image's arguments.
//!
//! Measured 2026-11-11 (Apple M1, cargo 1.99.1, debug build) with a
//! temporary probe: the address of a local at `eval`, `run`, `stmt`,
//! `emit` and `deeper`, against one taken in `trace`, recording the
//! largest excess of the stack used over the units charged, over programs
//! that nest each path (tests/it/rv25/stack.rs, rv25_probes.rs,
//! rv22/limits.rs), run with `RUST_MIN_STACK=268435456 cargo test -p
//! ldh-interp --test it -- <filter> --nocapture --test-threads 1`. The
//! excess stayed at the tick's own frames, at most 16,496 bytes, for every
//! path and depth, so the walk never takes more than `BUDGET_BYTES` plus
//! that. Re-measure after adding to any frame on these paths: the tests in
//! stack.rs and the `the_deepest_*` tests abort if a frame grows past its
//! weight.
//!
//! Re-measured 2026-11-13 after the interpreter began evaluating the typed
//! AST (leaf 52Pfen), with `rv28::stack::measure` (smallest passing stack,
//! one process a try): a `fn` chain through `return f(v)` takes 10,966
//! bytes a level (charged 13 units, 11,050), a constant chain 15,721
//! (`CONST_WEIGHT`), a chain of procs called as statements 9,197 once they
//! ran their typed calls (leaf YiU7Z2; charged 11 units, 9,350), and the
//! deepest cases stay under 2 MiB: 1,934,630 bytes for
//! `stop_chain_expr_300`, 1,769,652 for `spawn_300`, 1,754,125 for
//! `stop_chain_stmt_300`, 1,573,619 for `races_256`, 1,263,072 for
//! `scene_emit_casts`, 1,115,563 for `scene_emit_calls`, 1,098,095 for
//! `scene_emit_min` and 1,034,045 for `scene_emit_rsum`. The other figures
//! below are from before the port.
//!
//! Re-measured 2026-11-13 once statements ran from the typed AST too (leaf
//! YiU7Z2: no CST walk, no bridge, locals keyed by slot), the same way to
//! 2 KiB (a scratch bisection over `RV28_STACK`): every frame shrank, so
//! the weights are kept and over-charge. A statement proc chain takes
//! 6,799 bytes a level (`stop_chain_stmt` 50 and 180), a chain through an
//! expression 8,514 (`stop_chain_expr` 50 and 150), a `fn` chain 8,351
//! (`fn_chain` 50 and 150), a constant chain 12,110 (`const` 50 and 100);
//! the deepest cases need 1,359,920 bytes (`stop_chain_expr_300`),
//! 1,327,408 (`races_256`), 1,311,152 (`spawn_300`) and 1,278,640
//! (`stop_chain_stmt_300`).
//!
//! Measured 2026-11-15 (leaf gmzbwX, a place's start at its type's
//! defaults, start.rs) with the same bisection to 4 KiB: `spawn_300`
//! needs 1,492,187 bytes with a field's start evaluated through
//! `Exec::start_of`, and 1,507,812 with the default called directly from
//! `start_fields` as before, so the change grew no frame; both are past
//! the 1,311,152 above, which work since 2026-11-13 grew.

use ldh_ir::ast::{Program, Type};

use crate::error::{Fault, Limit, R, RunError};
use crate::exec::Exec;

/// The stack one unit stands for.
pub const UNIT_BYTES: usize = 850;

/// How many units may nest: 1,768,000 bytes. 255 nested calls, one short
/// of `ldh check`'s limit for those, take 2,045.
pub const MAX_DEPTH: u32 = 2_080;

/// Every `eval` level: 1,668 bytes at most when it goes through `binary`,
/// `paren` or `unary` (a unary minus).
pub const EVAL_WEIGHT: u32 = 2;

/// A `fn` or `proc` call, past its `eval` (or, called as a statement, past
/// `stmt`): nested calls take about 6,240 bytes a level in all.
pub const CALL_WEIGHT: u32 = 6;

/// A built-in call, past its `eval`: 4,372 bytes a level in all.
pub const BUILTIN_WEIGHT: u32 = 4;

/// A constant's first read (consts.rs ▸ evaluate_constant), past the
/// `value`, call and body around it: a chain of constants each defined by
/// a `fn` returning the next (`let K0: u8 = f0()`, `f0` returning `K1`)
/// takes 15,721 bytes a level, charged 19 units (16,150) with this.
/// Measured 2026-11-13 (leaf 52Pfen) as `BODY_WEIGHT`'s figures are: the
/// smallest passing thread stack for 50 and 100 levels.
pub const CONST_WEIGHT: u32 = 4;

/// A cast, index, `if` or tuple, past its `eval`: 3,780 bytes a level in
/// all (a cast).
pub const FORM_WEIGHT: u32 = 3;

/// A stored text's hole shown in turn (text.rs ▸ show_hole, render_into
/// and render_hole on the stack, with resolve's and read's frames below
/// them): a chain of texts each naming the one before as an element of a
/// top-level array takes 2,948 bytes a level, charged 4 units (3,400).
/// Measured 2026-11-15 (leaf 1D14qx) as `BODY_WEIGHT`'s figures are, the
/// smallest passing thread stack for 100 and 500 levels (312,764 and
/// 1,492,152 bytes; `rv28::stack::measure`, `text_chain_100` and
/// `text_chain_500`); before this weight it was 2,915 (100 and 600 levels,
/// 1,770,136 at 600). Weighed as a cast (`FORM_WEIGHT`, 2,550), the guard
/// let some 690 levels nest, within about 50 KB of a 2 MiB thread, and a
/// copied text, cloned again at every level, overflowed one at 713 (review
/// rv115 F1).
pub const TEXT_WEIGHT: u32 = 4;

/// A binary operator's right operand: 2,651 bytes a level in all.
pub const RHS_WEIGHT: u32 = 2;

/// A callable's body run (`run`, `step`, `block_step`, `stmt` and the
/// statement's helper on the stack), past the call's own weight. A chain of
/// calls, each from its callee's body, charges 13 units (11,050 bytes) a
/// level from an expression and 11 (9,350) as statements, and takes: 9,995
/// bytes a level through `return f(v)` (a `fn` chain), 11,140 through an
/// assignment `v = p()` (a `proc` chain: `assign`'s frame on top), and
/// 7,940 as statements. The assignment chain is 90 bytes a level past its
/// charge (it was before rv28's fixes too, at 11,303), so at the guard,
/// 160 levels, it is some 14 KB past `BUDGET_BYTES`: the deepest such chain
/// needs 1,770,136 bytes, 327 KB short of 2 MiB, so the guard still stops
/// it. Charging it 14 units would stop a 150-level chain the tests run.
/// (This said 9,984 bytes a level "from an expression", true only of the
/// `return f(v)` chain.) Measured 2026-11-11 (leaf TYlzXN) as the rest of
/// this file's figures since rv28: the smallest passing thread stack for 50
/// and 150 (or 180) levels, one process a try (`rv28::stack::measure`).
pub const BODY_WEIGHT: u32 = 5;

/// A `race` or `par` branch's run (`race_turn` and `run`): races nested in
/// branches take 8,196 bytes a level (rv28; 8,523 before leaf TYlzXN), so
/// the guard stops them at about 189 levels, where `ldh check` accepts 256.
pub const RACE_WEIGHT: u32 = 11;

/// An `emit`'s handler entries (`emit` through `enter`, `resume` and the
/// handler's `run` to the next `emit`): 10,792 bytes a level (rv28; first
/// measured as 10,592). 63 nested
/// `emit`s, one short of the run-time bound, take 882 units.
pub const EMIT_WEIGHT: u32 = 14;

/// A `finally` run (`run_finally` and `run`, through the race it ends):
/// races nested in `finally` bodies, each ended by a branch, take 9,014
/// bytes a level (rv28, after leaf TYlzXN's `finally` stop; 8,640 when
/// first measured), under the 9,350 charged.
pub const FINALLY_WEIGHT: u32 = 11;

/// A spawn (`spawn` and `start_fields`), past the call in a default that
/// spawns again: 14,832 bytes a level in all with its `eval`, call and
/// body (19 units).
pub const SPAWN_WEIGHT: u32 = 6;

/// An abort of the races nested in a branch (`abort` and
/// `abort_branches`). Not measured on its own: such an abort runs no
/// deeper than the races it ends ran when they started, each charged
/// `RACE_WEIGHT`; this is a margin.
pub const ABORT_WEIGHT: u32 = 3;

/// How deep the types the interpreter runs may nest, each record, union,
/// array or ring a level, as their values nest: an optional is no level,
/// since the only optionals a value holds (an actor reference `K?` or
/// `P?`, an actor's `anim`) are flat leaves (value.rs ▸ Storage::of_type),
/// and an optional of anything else is never stored. The value walks no
/// guard charges
/// (`Clone`, `Drop` and `PartialEq` on a value, `Storage::zero` and
/// `reaches_a_default`, the trace's `flatten`, a test's `show`) recurse as
/// deep as a value's type, so this bounds them. 256 matches the nesting
/// 02 ▸ Nesting limits lets one written type reach.
pub const MAX_NESTING: u32 = 256;

/// The bytes the guard lets the walk take.
pub const BUDGET_BYTES: usize = MAX_DEPTH as usize * UNIT_BYTES;

// At most 85% of a spawned thread's default 2 MiB.
const _: () = assert!(BUDGET_BYTES <= 2 * 1024 * 1024 * 85 / 100);

/// Stops a program one of whose types nests past [`MAX_NESTING`] before
/// it runs, with `Limit::Depth` naming the declaration: every record and
/// union, and the declared type of every `var`, field, parameter, result,
/// local and event payload. The checker bounds no nesting through named
/// types (02 ▸ Nesting limits bounds a written type), and a chain of 2,500
/// records overflowed the model's build. Its walk is a worklist, so a type
/// of any depth costs heap, not stack.
pub(crate) fn check_nesting(typed: &Program) -> Result<(), RunError> {
    let mut depths = Depths {
        typed,
        records: vec![Memo::New; typed.records.len()],
        unions: vec![Memo::New; typed.unions.len()],
    };
    let too_deep = |at: &str| RunError::Limit {
        tick: 0,
        limit: Limit::Depth,
        at: at.to_owned(),
    };
    for (i, r) in typed.records.iter().enumerate() {
        if depths.nominal(Nominal::Record(i)) > MAX_NESTING {
            return Err(too_deep(&r.name));
        }
    }
    for (i, u) in typed.unions.iter().enumerate() {
        if depths.nominal(Nominal::Union(i)) > MAX_NESTING {
            return Err(too_deep(&u.name));
        }
    }
    let mut places: Vec<(&str, &Type)> = Vec::new();
    for g in &typed.globals {
        places.push((&g.name, &g.ty));
    }
    for k in &typed.kinds {
        places.extend(k.fields.iter().map(|f| (f.decl.name.as_str(), &f.decl.ty)));
        body_locals(&k.script, &k.name, &mut places);
        for h in &k.handlers {
            body_locals(&h.body, &k.name, &mut places);
        }
    }
    for s in &typed.scenes {
        places.extend(s.fields.iter().map(|f| (f.name.as_str(), &f.ty)));
        body_locals(&s.script, &s.name, &mut places);
        for h in &s.handlers {
            body_locals(&h.body, &s.name, &mut places);
        }
    }
    for p in &typed.protocols {
        places.extend(p.fields.iter().map(|f| (f.name.as_str(), &f.ty)));
    }
    for c in &typed.callables {
        places.extend(c.params.iter().map(|p| (p.name.as_str(), &p.ty)));
        places.push((&c.name, &c.returns));
        body_locals(&c.body, &c.name, &mut places);
    }
    for e in &typed.events {
        places.extend(e.payload.iter().map(|t| (e.name.as_str(), t)));
    }
    for t in &typed.tests {
        body_locals(&t.body, &t.name, &mut places);
    }
    for (at, ty) in places {
        if depths.of(ty) > MAX_NESTING {
            return Err(too_deep(at));
        }
    }
    Ok(())
}

/// Each of `body`'s locals, named by its own name or, hidden, by `at`.
fn body_locals<'p>(body: &'p ldh_ir::ast::Body, at: &'p str, out: &mut Vec<(&'p str, &'p Type)>) {
    out.extend(
        body.locals
            .iter()
            .map(|l| (l.name.as_deref().unwrap_or(at), &l.ty)),
    );
}

/// A record or union, by its index in the typed program.
#[derive(Clone, Copy)]
enum Nominal {
    Record(usize),
    Union(usize),
}

/// A nominal type's nesting: not yet visited, being visited (a type that
/// holds itself, which the checker refuses, reads as 0 there, and
/// value.rs ▸ HOLDS_ITSELF stops it), or known.
#[derive(Clone, Copy)]
enum Memo {
    New,
    Open,
    Done(u32),
}

struct Depths<'p> {
    typed: &'p Program,
    records: Vec<Memo>,
    unions: Vec<Memo>,
}

/// The levels a type's own wrappers add (arrays and rings; an optional
/// adds none, [`MAX_NESTING`]) and the record or union inside them, if
/// any.
fn peel(mut ty: &Type) -> (u32, Option<Nominal>) {
    let mut levels = 0;
    loop {
        match ty {
            Type::Array(inner, _) | Type::Ring(inner, _) => {
                levels += 1;
                ty = inner;
            }
            Type::Optional(inner) => ty = inner,
            Type::Record(id) => return (levels, Some(Nominal::Record(id.index()))),
            Type::Union(id) => return (levels, Some(Nominal::Union(id.index()))),
            _ => return (levels, None),
        }
    }
}

impl<'p> Depths<'p> {
    fn memo(&mut self, n: Nominal) -> &mut Memo {
        match n {
            Nominal::Record(i) => &mut self.records[i],
            Nominal::Union(i) => &mut self.unions[i],
        }
    }

    /// The types of `n`'s fields, every variant's payload for a union.
    fn fields(&self, n: Nominal) -> Vec<&'p Type> {
        let typed = self.typed;
        match n {
            Nominal::Record(i) => typed.records[i].fields.iter().map(|f| &f.ty).collect(),
            Nominal::Union(i) => typed.unions[i]
                .variants
                .iter()
                .flat_map(|v| v.fields.iter().map(|f| &f.ty))
                .collect(),
        }
    }

    /// How deep `ty` nests.
    fn of(&mut self, ty: &Type) -> u32 {
        let (levels, inner) = peel(ty);
        levels + inner.map_or(0, |n| self.nominal(n))
    }

    /// How deep record or union `n` nests: one level, over its deepest
    /// field's. A worklist in post-order, each type's fields known before
    /// it is.
    fn nominal(&mut self, n: Nominal) -> u32 {
        let mut stack = vec![(n, false)];
        while let Some((m, expanded)) = stack.pop() {
            match (*self.memo(m), expanded) {
                (Memo::Done(_), _) | (Memo::Open, false) => {}
                (_, true) => {
                    let mut deepest = 0;
                    for ty in self.fields(m) {
                        let (levels, inner) = peel(ty);
                        let below = match inner.map(|c| *self.memo(c)) {
                            Some(Memo::Done(d)) => d,
                            _ => 0,
                        };
                        deepest = deepest.max(levels + below);
                    }
                    *self.memo(m) = Memo::Done(deepest + 1);
                }
                (Memo::New, false) => {
                    *self.memo(m) = Memo::Open;
                    stack.push((m, true));
                    for ty in self.fields(m) {
                        if let (_, Some(c)) = peel(ty)
                            && matches!(self.memo(c), Memo::New)
                        {
                            stack.push((c, false));
                        }
                    }
                }
            }
        }
        match *self.memo(n) {
            Memo::Done(d) => d,
            _ => 0,
        }
    }
}

impl Exec<'_, '_> {
    /// Enters `units` more nesting at `at`, or stops past `MAX_DEPTH`.
    pub(crate) fn deeper(&mut self, units: u32, at: &str) -> R<()> {
        if self.world.depth + units > MAX_DEPTH {
            return Err(Fault::limit(Limit::Depth, at));
        }
        self.world.depth += units;
        Ok(())
    }

    /// Leaves `units` of nesting entered with `deeper`.
    pub(crate) fn shallower(&mut self, units: u32) {
        self.world.depth -= units;
    }
}
