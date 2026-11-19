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
/// block 0 (patterns.md §8 ▸ Idle trail values; T10, T11).
fn idle_and_end(t: &TrailSrc<'_>) -> (Idle, EndAction) {
    if t.is_d() {
        return (Idle::None, EndAction::Ret);
    }
    match t.trigger {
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

pub(crate) fn lower_trail(
    m: &Model<'_>,
    statics: &Statics,
    (owner, trail): (ScriptOwner, usize),
    t: &TrailSrc<'_>,
    site_count: &mut usize,
    site_pooled: &mut Vec<bool>,
    literals: &mut crate::text::Literals,
) -> Result<(ScriptCode, Idle), LowerError> {
    let (idle, end) = idle_and_end(t);
    let o = t.origin;
    let mut l = Lower::new(m, statics, owner, end, site_count, site_pooled, literals);
    l.own_trail = trail;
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
    if let Some(when) = t.when {
        let body = l.new_block(o);
        let ret = l.ret_block(o);
        l.branch(when, body, ret)?;
        l.enter(body);
    }
    l.block(t.block)?;
    if l.is_open() {
        l.finish(o, Term::End(end));
    }
    Ok((l.finish_script(entry), idle))
}
