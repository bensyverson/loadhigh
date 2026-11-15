//! A script's blocks by patterns.md's rows: §3's loads and stores, §4's
//! arithmetic, §5's comparisons, §6's terminators and §7's calls, with
//! `DE` the owner's base throughout (§1).

use ldh_ir::Button;
use ldh_ir::ast::ButtonSet;
use ldh_ir::lir::{
    Arith, Block, BlockId, EmitVia, EndAction, Op, Operand, Program, Script, Shape, Term, Trail,
};

use crate::asm::{Asm, hex};
use crate::{EmitError, label};

/// The script's trail, whose record its waits store to.
pub fn trail_of<'p>(p: &'p Program, s: &Script) -> &'p Trail {
    match s.owner {
        ldh_ir::lir::ScriptOwner::Kind(k) => &p.kinds[k].trails[s.trail],
        ldh_ir::lir::ScriptOwner::Scene(sc) => &p.scenes[sc].trails[s.trail],
    }
}

/// A trail's resume-hi offset in its owner's record (T7, T10).
pub fn resume_at(t: &Trail) -> Option<u16> {
    let r = t.record?;
    Some(if t.shape == Shape::T { r + 2 } else { r })
}

pub fn button_mask(b: Button) -> u8 {
    1 << match b {
        Button::A => 0,
        Button::B => 1,
        Button::Select => 2,
        Button::Start => 3,
        Button::Right => 4,
        Button::Left => 5,
        Button::Up => 6,
        Button::Down => 7,
    }
}

pub fn latch(set: ButtonSet) -> &'static str {
    match set {
        ButtonSet::Held => "hHeld",
        ButtonSet::Pressed => "hPressed",
        ButtonSet::Released => "hReleased",
    }
}

/// A1: `HL` = the base plus `k`.
pub fn a1(a: &mut Asm, k: u16) {
    a.op("ld h, d");
    a.op("ld a, e");
    a.op(format!("add {k}"));
    a.op("ld l, a");
}

pub(crate) fn width(o: &Operand) -> u16 {
    o.ty().bytes() as u16
}

pub(crate) fn byte_of(value: i64, i: u16) -> u8 {
    ((value >> (8 * i)) & 0xFF) as u8
}

/// Byte `i` of `o` into `A` (L1–L5); `HL` and `A` die.
pub(crate) fn load_byte(a: &mut Asm, o: &Operand, i: u16) {
    match o {
        Operand::Imm { value, .. } => a.op(format!("ld a, {}", byte_of(*value, i))),
        Operand::Abs { address, .. } => a.op(format!("ld a, [{}]", hex(address + i))),
        Operand::Base { offset, .. } => {
            a1(a, offset + i);
            a.op("ld a, [hl]");
        }
        Operand::Saved { offset, .. } => {
            saved_hl(a, offset + i);
            a.op("ld a, [hl]");
        }
        Operand::Tmp { index, .. } => a.op(format!("ldh a, [hT0 + {}]", u16::from(*index) + i)),
    }
}

/// F1's owner field through the saved base: `pop hl` / `push hl` + A4.
fn saved_hl(a: &mut Asm, k: u16) {
    a.op("pop hl");
    a.op("push hl");
    a.op("ld a, l");
    a.op(format!("add {k}"));
    a.op("ld l, a");
}

/// `A` into byte `i` of `o` (S1–S4); `C` and `HL` die.
fn store_byte(a: &mut Asm, o: &Operand, i: u16) -> Result<(), EmitError> {
    match o {
        Operand::Imm { .. } => return Err(EmitError::Lir("a store to a constant".into())),
        Operand::Abs { address, .. } => a.op(format!("ld [{}], a", hex(address + i))),
        Operand::Base { offset, .. } => {
            a.op("ld c, a");
            a1(a, offset + i);
            a.op("ld [hl], c");
        }
        Operand::Saved { offset, .. } => {
            a.op("ld c, a");
            saved_hl(a, offset + i);
            a.op("ld [hl], c");
        }
        Operand::Tmp { index, .. } => a.op(format!("ldh [hT0 + {}], a", u16::from(*index) + i)),
    }
    Ok(())
}

/// The emission context of one script.
pub struct ScriptCx<'p> {
    pub p: &'p Program,
    pub sid: usize,
    pub script: &'p Script,
    pub trail: &'p Trail,
    /// Whether some raise compares the emitter's slot (K8 raise's pooled
    /// compare), so a position store saves the base too.
    pub saves_emitter: bool,
}

pub fn script(a: &mut Asm, cx: &ScriptCx<'_>) -> Result<(), EmitError> {
    for (bid, b) in cx.script.blocks.iter().enumerate() {
        a.label(label(cx.sid, bid));
        for op in &b.ops {
            self::op(a, cx, op)?;
        }
        term(a, cx, bid, b)?;
    }
    Ok(())
}

fn op(a: &mut Asm, cx: &ScriptCx<'_>, op: &Op) -> Result<(), EmitError> {
    match op {
        Op::Copy { dst, src } | Op::Cast { dst, src } if width(dst) == width(src) => {
            for i in 0..width(dst) {
                load_byte(a, src, i);
                store_byte(a, dst, i)?;
            }
        }
        Op::Bin { op, dst, a: x, b } => bin(a, *op, dst, x, b)?,
        Op::Kill => {
            a.op("ld a, [de]");
            a.op("or $40");
            a.op("ld [de], a");
        }
        Op::EmitPlace(place) => {
            a.op(format!("ld a, {place}"));
            a.op("ld [wEmitPos], a");
            if cx.saves_emitter {
                a.op("ld a, e");
                a.op("ld [wEmitter], a");
                a.op("ld a, d");
                a.op("ld [wEmitter + 1], a");
            }
        }
        Op::Emit { event, via } => match via {
            EmitVia::Direct(s) => a.op(format!("call {}", crate::dispatch_label(*s, *event))),
            EmitVia::Vector => {
                let name = format!("wEv_{}", cx.p.events[*event]);
                if cx.p.memory.symbol(&name).is_none() {
                    return Err(EmitError::Lir(format!("no vector {name}")));
                }
                a.op(format!("call {name}"));
            }
        },
        Op::SuspendSet(site) => {
            let s = &cx.p.suspend_sites[*site];
            if !s.others {
                return Err(EmitError::NoRow(
                    "T16 for `suspend <pools or kinds>`: LIR carries no activation count".into(),
                ));
            }
            if s.pooled {
                a.op("ld hl, wSuspOwner");
                a.op("ld [hl], e");
                a.op("inc l");
                a.op("ld [hl], d");
            }
            a.op(format!("ld hl, wSuspend + {}", s.bit / 8));
            a.op(format!("set {}, [hl]", s.bit % 8));
        }
        Op::SuspendClear(site) => {
            let s = &cx.p.suspend_sites[*site];
            a.op(format!("ld hl, wSuspend + {}", s.bit / 8));
            a.op(format!("res {}, [hl]", s.bit % 8));
        }
        Op::Spawn { group, args, .. } => spawn(a, *group, args)?,
        other => return Err(EmitError::NoRow(format!("{other:?}"))),
    }
    Ok(())
}

/// K3: the group's spawn routine leaves `HL` the slot, or 0 when full;
/// each argument is then stored by `ref.f` rows, the base kept on the
/// stack across the operand's load.
fn spawn(a: &mut Asm, group: usize, args: &[(u16, Operand)]) -> Result<(), EmitError> {
    a.op(format!("call Spawn_G{group}"));
    if args.is_empty() {
        return Ok(());
    }
    let full = a.fresh();
    a.op("ld a, h");
    a.op("or l");
    a.op(format!("jr z, {full}"));
    for (k, o) in args {
        for i in 0..width(o) {
            a.op("push hl");
            load_byte(a, o, i);
            a.op("pop hl");
            a.op("push hl");
            a.op("ld c, a");
            a.op("ld a, l");
            a.op(format!("add {}", k + i));
            a.op("ld l, a");
            a.op("ld [hl], c");
            a.op("pop hl");
        }
    }
    a.label(full);
    Ok(())
}

fn arith_mnemonic(op: Arith, first: bool) -> Option<&'static str> {
    Some(match (op, first) {
        (Arith::Add, true) => "add",
        (Arith::Add, false) => "adc",
        (Arith::Sub, true) => "sub",
        (Arith::Sub, false) => "sbc",
        (Arith::And, _) => "and",
        (Arith::Or, _) => "or",
        (Arith::Xor, _) => "xor",
        _ => return None,
    })
}

/// §4: B1–B6 for one byte; W1, W2 and W7 for a wider value in place.
fn bin(a: &mut Asm, op: Arith, dst: &Operand, x: &Operand, b: &Operand) -> Result<(), EmitError> {
    let no_row = || EmitError::NoRow(format!("Bin {op:?} {dst:?} = {x:?}, {b:?}"));
    let m = arith_mnemonic(op, true).ok_or_else(no_row)?;
    let in_place = dst == x;
    if width(dst) > 1 {
        let Operand::Imm { value, .. } = b else {
            return Err(no_row());
        };
        if !in_place || !matches!(op, Arith::Add | Arith::Sub) {
            return Err(no_row());
        }
        match dst {
            Operand::Base { offset, .. } => a1(a, *offset),
            Operand::Abs { address, .. } => a.op(format!("ld hl, {}", hex(*address))),
            _ => return Err(no_row()),
        }
        let n = width(dst);
        for i in 0..n {
            let m = arith_mnemonic(op, i == 0).ok_or_else(no_row)?;
            a.op("ld a, [hl]");
            a.op(format!("{m} {}", byte_of(*value, i)));
            a.op(if i + 1 < n {
                "ld [hl+], a"
            } else {
                "ld [hl], a"
            });
        }
        return Ok(());
    }
    match (b, dst) {
        (Operand::Imm { value: 1, .. }, Operand::Abs { address, .. })
            if in_place && op == Arith::Add =>
        {
            a.op(format!("ld hl, {}", hex(*address)));
            a.op("inc [hl]");
        }
        (Operand::Imm { value: 1, .. }, Operand::Base { offset, .. })
            if in_place && op == Arith::Add =>
        {
            a1(a, *offset);
            a.op("inc [hl]");
        }
        (Operand::Imm { value, .. }, Operand::Base { offset, .. }) if in_place => {
            a1(a, *offset);
            a.op("ld a, [hl]");
            a.op(format!("{m} {}", byte_of(*value, 0)));
            a.op("ld [hl], a");
        }
        (Operand::Imm { value, .. }, _) => {
            load_byte(a, x, 0);
            a.op(format!("{m} {}", byte_of(*value, 0)));
            store_byte(a, dst, 0)?;
        }
        (Operand::Abs { address, .. }, _) => {
            load_byte(a, x, 0);
            a.op("ld b, a");
            a.op(format!("ld a, [{}]", hex(*address)));
            a.op("ld c, a");
            a.op("ld a, b");
            a.op(format!("{m} c"));
            store_byte(a, dst, 0)?;
        }
        (Operand::Base { .. } | Operand::Saved { .. } | Operand::Tmp { .. }, _) => {
            load_byte(a, b, 0);
            a.op("ldh [hT0 + 7], a");
            load_byte(a, x, 0);
            a.op("ld b, a");
            a.op("ldh a, [hT0 + 7]");
            a.op("ld c, a");
            a.op("ld a, b");
            a.op(format!("{m} c"));
            store_byte(a, dst, 0)?;
        }
    }
    Ok(())
}

/// T7's stores of `resume` into the trail's record, without the `ret`.
fn store_resume(a: &mut Asm, cx: &ScriptCx<'_>, resume: &str) -> Result<(), EmitError> {
    let at = resume_at(cx.trail).ok_or_else(|| {
        EmitError::Lir(format!(
            "{}: a wait in a trail with no record",
            cx.script.name
        ))
    })?;
    a1(a, at);
    a.op(format!("ld [hl], HIGH({resume})"));
    a.op("inc l");
    a.op(format!("ld [hl], LOW({resume})"));
    Ok(())
}

/// T6's stores: the timer at the record, then the resume.
fn store_timer(a: &mut Asm, cx: &ScriptCx<'_>, n: u16, resume: &str) -> Result<(), EmitError> {
    let (Some(rec), Shape::T) = (cx.trail.record, cx.trail.shape) else {
        return Err(EmitError::Lir(format!(
            "{}: a timed wait in a trail with no T record",
            cx.script.name
        )));
    };
    a1(a, rec);
    a.op(format!("ld [hl], LOW({n})"));
    a.op("inc l");
    a.op(format!("ld [hl], HIGH({n})"));
    a.op("inc l");
    a.op(format!("ld [hl], HIGH({resume})"));
    a.op("inc l");
    a.op(format!("ld [hl], LOW({resume})"));
    Ok(())
}

fn goto(a: &mut Asm, cx: &ScriptCx<'_>, bid: BlockId, to: BlockId) {
    if to != bid + 1 {
        a.op(format!("jp {}", label(cx.sid, to)));
    }
}

/// T10, T11: what the end of the script stores.
fn end(a: &mut Asm, cx: &ScriptCx<'_>, action: EndAction) -> Result<(), EmitError> {
    match action {
        EndAction::Ret => {}
        EndAction::Null => {
            let at = resume_at(cx.trail)
                .ok_or_else(|| EmitError::Lir(format!("{}: End(Null) on D", cx.script.name)))?;
            a1(a, at);
            a.op("ld [hl], 0");
        }
        EndAction::Idle(b) => store_resume(a, cx, &label(cx.sid, b))?,
        EndAction::Rearm(n) => store_timer(a, cx, n, &label(cx.sid, cx.script.entry))?,
    }
    a.op("ret");
    Ok(())
}

fn term(a: &mut Asm, cx: &ScriptCx<'_>, bid: BlockId, b: &Block) -> Result<(), EmitError> {
    let l = |x: BlockId| label(cx.sid, x);
    match &b.term {
        Term::Goto(to) => goto(a, cx, bid, *to),
        Term::If {
            cond,
            then,
            otherwise,
        } => {
            crate::cond::cond_jump(a, cond, false, &l(*otherwise))?;
            goto(a, cx, bid, *then);
        }
        Term::WaitTicks { n, resume } => {
            store_timer(a, cx, *n, &l(*resume))?;
            a.op("ret");
        }
        Term::WaitUntil { cond, .. } => {
            store_resume(a, cx, &l(*cond))?;
            a.op(format!("jp {}", l(*cond)));
        }
        Term::WaitEdge { edge, .. } => {
            store_resume(a, cx, &l(*edge))?;
            a.op("ret");
        }
        Term::Yield { resume } => {
            store_resume(a, cx, &l(*resume))?;
            a.op("ret");
        }
        Term::Return => a.op("ret"),
        Term::End(action) => end(a, cx, *action)?,
        Term::GotoScene { scene, end: action } => {
            a.op(format!("ld a, {}", scene + 1));
            a.op("ld [wNextScene], a");
            end(a, cx, *action)?;
        }
        Term::ForPool { group, body, .. } => for_pool(a, cx, bid, *group, *body, b)?,
        Term::ForNext { body, done, .. } => {
            let start = cx
                .script
                .blocks
                .iter()
                .position(|x| matches!(x.term, Term::ForPool { body: bb, done: dd, .. } if bb == *body && dd == *done))
                .ok_or_else(|| EmitError::Lir("ForNext with no ForPool".into()))?;
            a.op(format!("jp {}_step", l(start)));
        }
    }
    Ok(())
}

/// F1: FOR_INIT, the slot test and FOR_STEP, emitted with the loop's
/// first block; each `ForNext` jumps to the step.
fn for_pool(
    a: &mut Asm,
    cx: &ScriptCx<'_>,
    bid: BlockId,
    group: usize,
    body: BlockId,
    b: &Block,
) -> Result<(), EmitError> {
    let Term::ForPool { done, .. } = b.term else {
        unreachable!()
    };
    let slots = &cx.p.groups[group].slots;
    let stride = match slots.as_slice() {
        [_] => 0,
        [s0, s1, ..] => s1 - s0,
        [] => return Err(EmitError::Lir("an empty slot group".into())),
    };
    if slots.windows(2).any(|w| w[1] - w[0] != stride) || stride > 255 {
        return Err(EmitError::Lir(format!(
            "group {group}: slots not one stride"
        )));
    }
    let me = label(cx.sid, bid);
    let count = format!("{me}_count");
    a.op("push de");
    a.op(format!("ld de, {}", hex(slots[0])));
    a.op(format!("ld a, {}", slots.len()));
    a.op(format!("ld [{count}], a"));
    a.label(format!("{me}_test"));
    a.op("ld a, [de]");
    a.op("dec a");
    a.op("cp $3F");
    a.op(format!("jp c, {}", label(cx.sid, body)));
    a.label(format!("{me}_step"));
    a.op("ld a, e");
    a.op(format!("add {stride}"));
    a.op("ld e, a");
    let nc = a.fresh();
    a.op(format!("jr nc, {nc}"));
    a.op("inc d");
    a.label(nc);
    a.op(format!("ld hl, {count}"));
    a.op("dec [hl]");
    a.op(format!("jp nz, {me}_test"));
    a.op("pop de");
    a.op(format!("jp {}", label(cx.sid, done)));
    a.counters.push(count);
    Ok(())
}
