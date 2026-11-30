//! A script's blocks by patterns.md's rows: §3's loads and stores, §4's
//! arithmetic, §5's comparisons, §6's terminators and §7's calls, with
//! `DE` the owner's base throughout (§1).

use ldh_ir::Button;
use ldh_ir::ast::ButtonSet;
use ldh_ir::lir::{
    Block, BlockId, EmitVia, EndAction, Fading, Op, Operand, Program, Script, Shape, Term, Trail,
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

/// The trails of the script's owner.
pub fn owner_trails<'p>(p: &'p Program, s: &Script) -> &'p [Trail] {
    match s.owner {
        ldh_ir::lir::ScriptOwner::Kind(k) => &p.kinds[k].trails,
        ldh_ir::lir::ScriptOwner::Scene(sc) => &p.scenes[sc].trails,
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
        Operand::Other { offset, .. } => {
            other_hl(a, offset + i);
            a.op("ld a, [hl]");
        }
        Operand::Ind { ptr, offset, .. } => {
            ind_hl(a, *ptr, offset + i);
            a.op("ld a, [hl]");
        }
        // ldh-lower resolves every one to `Abs`.
        Operand::Single { .. } => a.op("FAIL \"an unresolved single-kind operand\""),
    }
}

/// `HL` = the hit's other slot + `k` (A4 from `hOther`; Errata 12): its
/// fields never cross a page, so the offset adds to the low byte alone.
pub(crate) fn other_hl(a: &mut Asm, k: u16) {
    a.op("ldh a, [hOther + 1]");
    a.op("ld h, a");
    a.op("ldh a, [hOther]");
    a.op(format!("add {k}"));
    a.op("ld l, a");
}

/// `HL` = byte `i` of a place (for a row that works on `[hl]`); `A` dies.
pub(crate) fn hl_at(a: &mut Asm, o: &Operand, i: u16) -> Result<(), EmitError> {
    match o {
        Operand::Abs { address, .. } => a.op(format!("ld hl, {}", hex(address + i))),
        Operand::Base { offset, .. } => a1(a, offset + i),
        Operand::Saved { offset, .. } => saved_hl(a, offset + i),
        Operand::Tmp { index, .. } => a.op(format!("ld hl, hT0 + {}", u16::from(*index) + i)),
        Operand::Other { offset, .. } => other_hl(a, offset + i),
        Operand::Ind { ptr, offset, .. } => ind_hl(a, *ptr, offset + i),
        Operand::Imm { .. } | Operand::Single { .. } => {
            return Err(EmitError::Lir(format!("no address for {o:?}")));
        }
    }
    Ok(())
}

/// `rarg` (patterns.md §1): `HL` = the address held at `ptr` + `k`. What
/// most pointers point at never crosses a page (a pool slot, a ROM
/// record), so the offset adds to the low byte alone; through a pointer
/// that may hold a value across one (an element of a `var` past 256
/// bytes, a field of one, or a place in a frame past a page or a snapshot
/// buffer: [`ldh_ir::lir::Program::crossing`]; patterns.md Errata 172 and
/// 418) the sum carries into the high byte.
pub(crate) fn ind_hl(a: &mut Asm, ptr: u16, k: u16) {
    a.op(format!("ld hl, {}", hex(ptr)));
    a.op("ld a, [hl+]");
    a.op("ld h, [hl]");
    if k == 0 {
        a.op("ld l, a");
    } else if !a.crossing.contains(&ptr) {
        a.op(format!("add {k}"));
        a.op("ld l, a");
    } else if k > 0xFF {
        a.op(format!("add {}", k & 0xFF));
        a.op("ld l, a");
        a.op("ld a, h");
        a.op(format!("adc {}", k >> 8));
        a.op("ld h, a");
    } else {
        a.op(format!("add {k}"));
        a.op("ld l, a");
        a.op("jr nc, @+3");
        a.op("inc h");
    }
}

/// HL's step to the next byte of `o`, which [`hl_at`] or
/// [`crate::wide::addressed`] pointed it at: `inc l` where its bytes lie on
/// one page, `inc hl` where they may cross (an absolute place that does,
/// a frame slot across a page among them, or a place through a pointer
/// that may: patterns.md Errata 172 and 418). Neither touches carry.
pub(crate) fn step_hl(a: &Asm, o: &Operand, up: bool) -> &'static str {
    let crosses = match o {
        Operand::Ind { ptr, .. } => a.crossing.contains(ptr),
        Operand::Abs { address, ty } => (address & 0xFF) + ty.bytes() as u16 > 0x100,
        _ => false,
    };
    match (crosses, up) {
        (true, true) => "inc hl",
        (true, false) => "dec hl",
        (false, true) => "inc l",
        (false, false) => "dec l",
    }
}

/// F1's owner field through the saved base: `pop hl` / `push hl` + A4.
pub(crate) fn saved_hl(a: &mut Asm, k: u16) {
    a.op("pop hl");
    a.op("push hl");
    a.op("ld a, l");
    a.op(format!("add {k}"));
    a.op("ld l, a");
}

/// `A` into byte `i` of `o` (S1–S4); `C` and `HL` die.
pub(crate) fn store_byte(a: &mut Asm, o: &Operand, i: u16) -> Result<(), EmitError> {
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
        Operand::Other { offset, .. } => {
            a.op("ld c, a");
            other_hl(a, offset + i);
            a.op("ld [hl], c");
        }
        Operand::Ind { ptr, offset, .. } => {
            a.op("ld c, a");
            ind_hl(a, *ptr, offset + i);
            a.op("ld [hl], c");
        }
        Operand::Single { .. } => {
            return Err(EmitError::Lir("an unresolved single-kind operand".into()));
        }
    }
    Ok(())
}

/// The constant `n` into byte `i` of `o`. Through `HL` it is `ld [hl], n`
/// after the place's prologue (Switches::const_store), which leaves `A`,
/// `HL` and the flags as [`store_byte`]'s `ld a, n` / `ld c, a` / … /
/// `ld [hl], c` does and `C` as it was; elsewhere it is `ld a, n` and
/// [`store_byte`].
pub(crate) fn store_const(a: &mut Asm, o: &Operand, i: u16, n: u8) -> Result<(), EmitError> {
    let through_hl = matches!(
        o,
        Operand::Base { .. } | Operand::Saved { .. } | Operand::Other { .. } | Operand::Ind { .. }
    );
    if through_hl && crate::track::switches().const_store {
        hl_at(a, o, i)?;
        a.op(format!("ld [hl], {n}"));
        return Ok(());
    }
    a.op(format!("ld a, {n}"));
    store_byte(a, o, i)
}

/// The emission context of one script.
pub struct ScriptCx<'p> {
    pub p: &'p Program,
    /// The index the block labels carry (label ▸ lib.rs): a script's, or
    /// for a routine the script count plus its own.
    pub sid: usize,
    pub name: &'p str,
    pub entry: BlockId,
    pub blocks: &'p [Block],
    /// The trail whose record the waits store to; None in a routine,
    /// which never waits.
    pub trail: Option<&'p Trail>,
    /// The owner's trails, which a `race`'s blocks name (patterns.md T12,
    /// T13): empty in a routine.
    pub owner_trails: &'p [Trail],
    /// Whether some raise compares the emitter's slot (K8 raise's pooled
    /// compare), so a position store saves the base too.
    pub saves_emitter: bool,
}

pub fn script(a: &mut Asm, cx: &ScriptCx<'_>) -> Result<(), EmitError> {
    for (bid, b) in cx.blocks.iter().enumerate() {
        a.label(label(cx.sid, bid));
        // A later `race` branch's blocks store to its own record.
        let trail = match b.trail {
            Some(j) => Some(cx.owner_trails.get(j).ok_or_else(|| {
                EmitError::Lir(format!("{}: block {bid} names no trail {j}", cx.name))
            })?),
            None => cx.trail,
        };
        let cx = &ScriptCx { trail, ..*cx };
        let mut i = 0;
        while let Some(op) = b.ops.get(i) {
            if a.marks {
                a.comment(format!("@op {} {bid} {i}", cx.sid));
            }
            // A long run of copies is one loop (copy_runs.rs).
            match crate::copy_runs::emit(a, &b.ops[i..]) {
                0 => {
                    self::op(a, cx, op)?;
                    i += 1;
                }
                n => i += n,
            }
        }
        if a.marks {
            a.comment(format!("@term {} {bid}", cx.sid));
        }
        term(a, cx, bid, b)?;
    }
    Ok(())
}

fn op(a: &mut Asm, cx: &ScriptCx<'_>, op: &Op) -> Result<(), EmitError> {
    match op {
        Op::Copy { dst, src } | Op::Cast { dst, src }
            if width(dst) == width(src) && dst.ty().frac() == src.ty().frac() =>
        {
            for i in 0..width(dst) {
                if let Operand::Imm { value, .. } = src {
                    store_const(a, dst, i, byte_of(*value, i))?;
                } else {
                    load_byte(a, src, i);
                    store_byte(a, dst, i)?;
                }
            }
        }
        Op::Cast { dst, src } => crate::wide::cast(a, dst, src)?,
        Op::Bin { op, dst, a: x, b } => crate::arith::bin(a, *op, dst, x, b)?,
        Op::CameraClamp => a.op("call CameraClamp"),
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
        Op::Emit {
            event,
            via,
            live_temps,
            tear,
        } => {
            if *live_temps > crate::TEMP_BYTES {
                return Err(EmitError::Lir(format!(
                    "an emit keeping {live_temps} bytes of {} temporaries",
                    crate::TEMP_BYTES
                )));
            }
            // Inside an `allow tear` block: every append its handlers make
            // opts the tick's group in (queue.asm, QReserve), a nested
            // emit's handlers too, until this dispatch returns.
            if *tear {
                a.op("ldh a, [hEmitTear]");
                a.op("push af");
                a.op("ld a, 1");
                a.op("ldh [hEmitTear], a");
            }
            crate::calls::save_temps(a, *live_temps);
            match via {
                EmitVia::Direct(s) => a.op(format!("call {}", crate::dispatch_label(*s, *event))),
                EmitVia::Vector => {
                    let name = format!("wEv_{}", cx.p.events[*event]);
                    if cx.p.memory.symbol(&name).is_none() {
                        return Err(EmitError::Lir(format!("no vector {name}")));
                    }
                    a.op(format!("call {name}"));
                }
            }
            crate::calls::restore_temps(a, *live_temps);
            if *tear {
                a.op("pop af");
                a.op("ldh [hEmitTear], a");
            }
        }
        Op::LeaveFor => a.op("pop de"),
        Op::ForSnap { group, at } => crate::for_pool::for_snap(a, cx, *group, *at)?,
        Op::ForPark { body, done, at } => crate::for_pool::for_park(a, cx, *body, *done, *at)?,
        Op::ForIndex { dst, body, done } => crate::for_pool::for_index(a, cx, dst, *body, *done)?,
        Op::ForResume { body, done, at } => crate::for_pool::for_resume(a, cx, *body, *done, *at)?,
        Op::SuspendSet(site) => {
            // A named site's bit freezes only the trails whose
            // `frozen_by` holds it (ldh-lower named_sites.rs).
            let s = &cx.p.suspend_sites[*site];
            crate::cuts::issue(a, cx.p, *site);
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
        Op::Spawn {
            group,
            args,
            ok,
            at,
            live_temps,
            ..
        } => {
            let live = live_temps.unwrap_or(0);
            if live > crate::TEMP_BYTES {
                return Err(EmitError::Lir(format!(
                    "a spawn keeping {live} bytes of {} temporaries",
                    crate::TEMP_BYTES
                )));
            }
            crate::calls::spawn(a, *group, args, ok.as_ref(), at.as_ref(), live)?;
        }
        Op::Set { dst, cond } => crate::calls::set(a, dst, cond)?,
        Op::Rand {
            dst,
            lo,
            hi,
            stream: None,
        } => crate::calls::rand(a, dst, *lo, *hi)?,
        Op::Rand {
            dst,
            lo,
            hi,
            stream: Some(s),
        } => crate::rand_streams::rand(a, dst, *lo, *hi, *s)?,
        Op::RandSpan {
            dst,
            lo,
            hi,
            stream,
        } => crate::rand_spans::rand(a, dst, lo, hi, *stream)?,
        Op::Text {
            address,
            pieces,
            allow_tear,
            run,
        } => crate::text::text(a, cx.p, *address, pieces, *allow_tear, run.as_ref())?,
        Op::FillRows {
            address,
            length,
            rows,
            allow_tear,
        } => crate::fill::rows(a, cx.p, *address, *length, *rows, *allow_tear)?,
        Op::Blit {
            picture,
            col,
            row,
            allow_tear,
        } => crate::pictures::blit(a, cx.p, picture, col, row, *allow_tear)?,
        Op::RingPush { ring } => crate::rings::push(a, ring),
        Op::RingPop { ring, ok } => crate::rings::pop(a, ring, ok)?,
        Op::Recycle { group } => a.op(format!("call Recycle_G{group}")),
        Op::SlotOf { dst, group, index } => crate::slots::slot_of(a, cx.p, dst, *group, index)?,
        Op::Play(id) => {
            a.op(format!("ld a, {id}"));
            a.op("ld [wSfxReq], a");
        }
        Op::Music(m) => match m {
            ldh_ir::lir::MusicOp::Play(song) => {
                load_byte(a, song, 0);
                a.op("call MusicPlay");
            }
            ldh_ir::lir::MusicOp::Pause => a.op("call MusicPause"),
            ldh_ir::lir::MusicOp::Rewind => a.op("call MusicRewind"),
            ldh_ir::lir::MusicOp::Stop => a.op("call MusicStop"),
        },
        Op::Addr { dst, of } => crate::calls::addr(a, *dst, of)?,
        Op::LoadAt { dst, array, index } => crate::arrays::load(a, dst, *array, index)?,
        Op::StoreAt { array, index, src } => crate::arrays::store(a, *array, index, src)?,
        Op::CopyTable {
            table,
            from,
            to,
            bytes,
        } => crate::block_copy::copy(a, *table, from, to, *bytes)?,
        Op::BandStore { axis, line, src } => crate::raster::store(a, cx.p, *axis, line, src)?,
        Op::Shift { dst, left, n } => crate::arith::shift(a, dst, *left, *n)?,
        Op::ShiftBy { dst, left, count } => crate::arith::shift_by(a, dst, *left, count)?,
        Op::AddrData { dst, bytes } => {
            let n = match a.data.iter().position(|d| d == bytes) {
                Some(n) => n,
                None => {
                    a.data.push(bytes.clone());
                    a.data.len() - 1
                }
            };
            for (i, half) in ["LOW", "HIGH"].iter().enumerate() {
                a.op(format!("ld a, {half}(K2Data{n})"));
                a.op(format!("ld [{}], a", hex(dst + i as u16)));
            }
        }
        Op::TableAddr { dst, table } => {
            if cx.p.tables.get(*table).is_none() {
                return Err(EmitError::Lir(format!("no table {table}")));
            }
            for (i, half) in ["LOW", "HIGH"].iter().enumerate() {
                a.op(format!("ld a, {half}(Table{table})"));
                a.op(format!("ld [{}], a", hex(dst + i as u16)));
            }
        }
        Op::Call {
            routine,
            live_temps,
        } => {
            if cx.p.routines.get(*routine).is_none() {
                return Err(EmitError::Lir(format!("no routine {routine}")));
            }
            if *live_temps > crate::TEMP_BYTES {
                return Err(EmitError::Lir(format!(
                    "a call keeping {live_temps} bytes of {} temporaries",
                    crate::TEMP_BYTES
                )));
            }
            crate::calls::save_temps(a, *live_temps);
            // A banked routine outside ROM0 through its trampoline
            // (patterns.md Errata 100).
            a.op(format!(
                "call {}",
                crate::banks::routine_target(a, cx.p, *routine)
            ));
            crate::calls::restore_temps(a, *live_temps);
        }
        Op::PropsAt {
            dst,
            map,
            cx: col,
            cy: row,
        } => crate::maps::read(a, cx.p, true, dst, map, col, row)?,
        Op::TileAt {
            dst,
            map,
            cx: col,
            cy: row,
        } => crate::maps::read(a, cx.p, false, dst, map, col, row)?,
        Op::SetTile {
            map,
            cx: col,
            cy: row,
            tile,
            allow_tear,
        } => crate::map_settile::settile(a, cx.p, map, col, row, tile, *allow_tear)?,
        Op::ClearEdits { map, allow_tear } => crate::maps::clear_edits(a, map, *allow_tear),
        Op::Save { slot } => crate::saves::save(a, slot),
        Op::Restore { slot, ok } => crate::saves::restore(a, slot, ok.as_ref())?,
        Op::HasSave { slot, dst } => crate::saves::has_save(a, slot, dst)?,
        Op::PartSet {
            sprite,
            part,
            look,
            value,
        } => crate::parts::set(a, cx.p, *sprite, *part, *look, value)?,
        Op::PartPending { sprite, dst } => crate::parts::pending(a, cx.p, *sprite, dst)?,
        Op::Fade {
            way: Fading::Out,
            n,
        } if crate::cuts::any(cx.p) => crate::cuts::fade_out(a, *n),
        Op::Fade { way, n } => crate::fade::start(a, *way, *n),
        Op::Shade(s) => crate::text_waits::shade(a, *s)?,
        Op::BgPal(i) => crate::bg_pal::write(a, cx.p, *i)?,
        Op::CanvasDraw { draw, canvas, args } => crate::canvases::draw(a, *draw, canvas, args),
        Op::CanvasRead {
            read,
            canvas,
            args,
            dst,
        } => crate::canvases::read(a, *read, canvas, args, dst)?,
        Op::TextWaitStart(site) => crate::text_waits::start(a, cx.p, *site)?,
        Op::TextCopy { dst, src } => crate::text_store::copy(a, cx.p, *dst, *src),
        Op::TextWaitFormat { site, pieces } => crate::text_waits::format(a, cx.p, *site, pieces)?,
        Op::TextWaitStep { site, done } => crate::text_waits::step(a, cx.p, *site, done)?,
        Op::TextWaitResult { site, tag, index } => {
            crate::text_waits::result(a, cx.p, *site, tag, index)?
        }
        Op::Fork { branches } => crate::races::fork(a, cx, branches)?,
        Op::Abort { trails } => crate::races::abort(a, cx, trails)?,
        other => return Err(EmitError::NoRow(format!("{other:?}"))),
    }
    Ok(())
}

/// T7's stores of `resume` into the trail's record, without the `ret`.
pub(crate) fn store_resume(a: &mut Asm, cx: &ScriptCx<'_>, resume: &str) -> Result<(), EmitError> {
    let at = cx
        .trail
        .and_then(resume_at)
        .ok_or_else(|| EmitError::Lir(format!("{}: a wait in a trail with no record", cx.name)))?;
    a1(a, at);
    a.op(format!("ld [hl], HIGH({resume})"));
    a.op("inc l");
    a.op(format!("ld [hl], LOW({resume})"));
    Ok(())
}

/// T6's stores: the timer at the record, then the resume.
fn store_timer(a: &mut Asm, cx: &ScriptCx<'_>, n: u16, resume: &str) -> Result<(), EmitError> {
    let Some(Trail {
        record: Some(rec),
        shape: Shape::T,
        ..
    }) = cx.trail
    else {
        return Err(EmitError::Lir(format!(
            "{}: a timed wait in a trail with no T record",
            cx.name
        )));
    };
    let rec = *rec;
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

/// T6 for a computed count (patterns.md Errata 156): the count's bytes
/// (a `u8`'s high byte 0) where [`store_timer`] stores its constant, then
/// the resume.
fn store_timer_of(
    a: &mut Asm,
    cx: &ScriptCx<'_>,
    n: &Operand,
    resume: &str,
) -> Result<(), EmitError> {
    let Some(Trail {
        record: Some(rec),
        shape: Shape::T,
        ..
    }) = cx.trail
    else {
        return Err(EmitError::Lir(format!(
            "{}: a timed wait in a trail with no T record",
            cx.name
        )));
    };
    let rec = *rec;
    if width(n) > 2 {
        return Err(EmitError::Lir(format!(
            "{}: a wait count of {n:?}",
            cx.name
        )));
    }
    for i in 0..2 {
        // `a1` takes `A`, so the byte waits in `C`.
        if let (true, Operand::Imm { value, .. }) = (i < width(n), n)
            && crate::track::switches().const_store
        {
            a1(a, rec + i);
            a.op(format!("ld [hl], {}", byte_of(*value, i)));
        } else if i < width(n) {
            load_byte(a, n, i);
            a.op("ld c, a");
            a1(a, rec + i);
            a.op("ld [hl], c");
        } else {
            a1(a, rec + i);
            a.op("ld [hl], 0");
        }
    }
    store_resume_after_timer(a, rec, resume);
    Ok(())
}

/// The resume's two bytes past a T record's timer at `rec`.
fn store_resume_after_timer(a: &mut Asm, rec: u16, resume: &str) {
    a1(a, rec + 2);
    a.op(format!("ld [hl], HIGH({resume})"));
    a.op("inc l");
    a.op(format!("ld [hl], LOW({resume})"));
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
            let at = cx
                .trail
                .and_then(resume_at)
                .ok_or_else(|| EmitError::Lir(format!("{}: End(Null) on D", cx.name)))?;
            a1(a, at);
            a.op("ld [hl], 0");
        }
        EndAction::Idle(b) => store_resume(a, cx, &label(cx.sid, b))?,
        EndAction::Rearm(n) => store_timer(a, cx, n, &label(cx.sid, cx.entry))?,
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
        Term::WaitTicksOf { n, resume } => {
            store_timer_of(a, cx, n, &l(*resume))?;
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
        Term::WaitBetween { site, fade, resume } => {
            crate::cuts::arm(a, cx, *site, *fade, &l(*resume))?
        }
        Term::Return => a.op("ret"),
        Term::End(action) => end(a, cx, *action)?,
        Term::Rejoin { trail, join } => crate::races::rejoin(a, cx, *trail, &l(*join))?,
        Term::GotoScene {
            scene,
            end: action,
            seamless,
        } => {
            crate::seamless::goto(a, cx.p, *scene, *seamless);
            end(a, cx, *action)?;
        }
        Term::ForPool { group, body, .. } => {
            crate::for_pool::for_pool(a, cx, bid, *group, *body, b)?
        }
        Term::ForNext { body, done, .. } => {
            let me = crate::for_pool::walk_label(cx, *body, *done)?;
            a.op(format!("jp {me}_step"));
        }
    }
    Ok(())
}
