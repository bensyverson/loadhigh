//! One trail's code: its idle value and end action, then its body as
//! blocks from an entry that tests its trigger's edge or `when` first
//! (program.rs lowers every trail through it).

use ldh_ir::lir::{self, EndAction, Idle, ScriptOwner, Term, Trigger};
use ldh_ir::{Button, ast};

use crate::LowerError;
use crate::code::{Lower, ScriptCode, Turn};
use crate::model::{Model, TrailSrc};
use crate::statics::Statics;

/// The idle value and end action a trail's trigger gives, its entry being
/// block 0 (patterns.md §8 ▸ Idle trail values; T10, T11). An `every N`
/// whose body waits (`phase`) idles at its entry, which counts its phase.
fn idle_and_end(t: &TrailSrc<'_>, phase: bool) -> (Idle, EndAction) {
    if t.is_d() {
        return (Idle::None, EndAction::Ret);
    }
    match t.trigger {
        Trigger::Every(_) if phase => (Idle::Block(0), EndAction::Idle(0)),
        Trigger::Main => (Idle::Block(0), EndAction::Null),
        Trigger::Event(_) | Trigger::Hit(_) | Trigger::Branch => (Idle::Null, EndAction::Null),
        Trigger::Every(n) => {
            // Model::trigger refuses an `every` past 65,534. The walk counts
            // the timer at the owner's first turn, and `every N` first fires
            // N ticks after it (04 §3), so the first count is N + 1; each
            // rearm, counted from the firing's own turn, is N (rv114 F1).
            let n = n.min(u32::from(u16::MAX - 1)) as u16;
            (Idle::Timer(n + 1), EndAction::Rearm(n))
        }
        Trigger::Press(_) | Trigger::Release(_) | Trigger::EveryFrame | Trigger::When => {
            (Idle::Block(0), EndAction::Idle(0))
        }
    }
}

/// A `when c` handler's edge (04 ▸ 3; ldh-interp scheduler.rs ▸ edge):
/// `c` now, kept in its owner's byte; with `fire`, on to its first block
/// if `c` rose from false, else to its second; without, the block
/// returns.
fn when_edge(
    l: &mut Lower<'_>,
    o: &ast::Origin,
    c: &ast::Expr,
    fire: Option<(lir::BlockId, lir::BlockId)>,
) -> Result<(), LowerError> {
    let lir::Operand::Base { offset, .. } = l.repeat_counter(&c.origin)? else {
        return Err(l.unsupported("a `when` handler's edge outside its owner", o));
    };
    let now = l.temp(&c.ty, o)?;
    // Outside any statement, so pinned here as `Lower::stmt` pins one
    // (pinned.rs; review rv159).
    let pin = l.m.effectful_defaults && crate::pinned::effectful(l.m.p, c, crate::pinned::DEPTH);
    let was = std::mem::replace(&mut l.pin_reads, pin);
    let out = l.expr_into(c, now.clone());
    l.pin_reads = was;
    out?;
    let prev = lir::Operand::Base {
        offset,
        ty: now.ty(),
    };
    let keep = lir::Op::Copy {
        dst: prev.clone(),
        src: now.clone(),
    };
    let Some((body, ret)) = fire else {
        l.op(o, keep);
        l.finish(o, Term::Return);
        return Ok(());
    };
    let (was, fresh) = (l.new_block(o), l.new_block(o));
    l.finish(
        o,
        Term::If {
            cond: lir::Cond::Truthy(prev),
            then: was,
            otherwise: fresh,
        },
    );
    l.enter(was);
    l.op(o, keep.clone());
    l.finish(o, Term::Goto(ret));
    l.enter(fresh);
    l.op(o, keep);
    l.finish(
        o,
        Term::If {
            cond: lir::Cond::Truthy(now),
            then: body,
            otherwise: ret,
        },
    );
    Ok(())
}

/// An `every N` whose body waits keeps its phase in its owner's counter
/// (repeats.rs ▸ Phase; question 809 (a)), where its trail's timer would
/// count it were its body not to wait: taken down at each of the trail's
/// turns, the entry's while idle and the track block's (which the walk
/// calls after the resume, ldh-gb walk.rs) while busy, and reloaded with
/// N as it reaches 0, the firing (04 §3: phase 2's count, a busy
/// handler dropping its firing). With `fire`, a firing goes on to its
/// first block, else to its second; without, the block returns.
fn every_phase(
    l: &mut Lower<'_>,
    o: &ast::Origin,
    ph: crate::repeats::Phase,
    fire: Option<(lir::BlockId, lir::BlockId)>,
) {
    let cell = lir::Operand::Base {
        offset: ph.offset,
        ty: ph.ty,
    };
    let imm = |value: i64| lir::Operand::Imm { value, ty: ph.ty };
    l.op(
        o,
        lir::Op::Bin {
            op: lir::Arith::Sub,
            dst: cell.clone(),
            a: cell.clone(),
            b: imm(1),
        },
    );
    let due = l.new_block(o);
    let skip = match fire {
        Some((_, ret)) => ret,
        None => l.ret_block(o),
    };
    l.finish(
        o,
        Term::If {
            cond: lir::Cond::Truthy(cell.clone()),
            then: skip,
            otherwise: due,
        },
    );
    l.enter(due);
    l.op(
        o,
        lir::Op::Copy {
            dst: cell,
            src: imm(i64::from(ph.n)),
        },
    );
    match fire {
        Some((body, _)) => l.finish(o, Term::Goto(body)),
        None => l.finish(o, Term::Return),
    }
}

pub(crate) fn lower_trail(
    m: &Model<'_>,
    statics: &Statics,
    (owner, trail): (ScriptOwner, usize),
    t: &TrailSrc<'_>,
    site_count: &mut usize,
    site_pooled: &mut Vec<bool>,
    literals: &mut crate::text::Literals,
) -> Result<(ScriptCode, Idle), LowerError> {
    let o = t.origin;
    let phase = statics.repeats(owner).phases.get(o).copied();
    // A cut's corrections of the `every N` timers it freezes (ldh-gb
    // cut_timers.rs) adjust a record's timer, not a phase counter.
    if phase.is_some() && crate::repeats::any_cut(m.p) {
        return Err(LowerError::Unsupported {
            what: "an `every N` whose body waits in a program with a `cut`".into(),
            at: m.at(o),
        });
    }
    let (idle, end) = idle_and_end(t, phase.is_some());
    let mut l = Lower::new(m, statics, owner, end, site_count, site_pooled, literals);
    l.keeps_locals = true;
    l.own_trail = trail;
    l.null_is_idle = idle == Idle::Null;
    l.cur_trail = trail;
    l.binders = t.binders.iter().map(|b| b.0).collect();
    if let Trigger::Hit(k) = t.trigger {
        l.hit_kind = Some(k);
    }
    if matches!(t.trigger, Trigger::Event(_) | Trigger::Hit(_)) {
        l.turn = Turn::NESTED;
    }
    let entry = l.new_block(o);
    l.enter(entry);
    // An `on E(x, …)`'s binders, before its `when` reads them.
    if let Some((e, binders)) = crate::payloads::handler_binders(m.p, o) {
        l.bind_payload(o, e, binders)?;
    }
    // A waiting `on press`'s idle resume is its edge block (T9).
    let edge: Option<(ast::ButtonSet, Button)> = match t.trigger {
        Trigger::Press(b) if !t.is_d() => Some((ast::ButtonSet::Pressed, b)),
        Trigger::Release(b) if !t.is_d() => Some((ast::ButtonSet::Released, b)),
        _ => None,
    };
    if let Some((set, button)) = edge {
        let body = l.new_block(o);
        let ret = l.ret_block(o);
        let cond = lir::Cond::Button { set, button };
        l.finish(
            o,
            Term::If {
                cond,
                then: body,
                otherwise: ret,
            },
        );
        l.enter(body);
    }
    if let Some(ph) = phase {
        let body = l.new_block(o);
        let ret = l.ret_block(o);
        every_phase(&mut l, o, ph, Some((body, ret)));
        l.enter(body);
    }
    let edge = match (&t.trigger, t.when) {
        (Trigger::When, Some(c)) => Some(c),
        _ => None,
    };
    if let Some(c) = edge {
        let body = l.new_block(o);
        let ret = l.ret_block(o);
        when_edge(&mut l, o, c, Some((body, ret)))?;
        l.enter(body);
    } else if let Some(when) = t.when {
        let body = l.new_block(o);
        let ret = l.ret_block(o);
        l.branch(when, body, ret)?;
        l.enter(body);
    }
    let payload = crate::payloads::handler_binders(m.p, o).map_or(&[][..], |(_, b)| b);
    l.final_scopes = crate::finals::scopes(t.block, payload);
    l.block(t.block)?;
    if l.reached() {
        l.finish(o, Term::End(end));
    }
    // The bodies of the tasks this trail shares (shares.rs), once each.
    l.lower_shared_bodies()?;
    // Phase 5's abort of the trail (a kill freeing its slot, a scene
    // change): each `finally` whose statement has not ended runs, in the
    // order an abort pops them (finals.rs), and the block returns.
    let finals = l.nested_finals([t.block])?;
    let abort = if finals.is_empty() {
        None
    } else {
        l.cur_trail = trail;
        l.waited(false);
        let b = l.new_block(o);
        // The runtime enters it when the trail is aborted; no terminator
        // names it.
        l.reach(b);
        l.enter(b);
        for f in &finals {
            l.run_final(o, f, true)?;
        }
        if l.reached() {
            l.finish(o, Term::Return);
        }
        Some(b)
    };
    // A busy `when` handler's turn keeps its condition's value after
    // the resume runs (walk.rs in ldh-gb calls this block).
    let track = match edge {
        Some(c) => {
            l.cur_trail = trail;
            l.waited(false);
            let b = l.new_block(o);
            // The walk calls it; no terminator names it.
            l.reach(b);
            l.enter(b);
            when_edge(&mut l, o, c, None)?;
            Some(b)
        }
        None => phase.map(|ph| {
            l.cur_trail = trail;
            l.waited(false);
            let b = l.new_block(o);
            l.reach(b);
            l.enter(b);
            every_phase(&mut l, o, ph, None);
            b
        }),
    };
    let mut code = l.finish_script(entry);
    code.abort = abort;
    code.track = track;
    Ok((code, idle))
}
