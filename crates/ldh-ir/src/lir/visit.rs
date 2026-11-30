//! Every operand of a block, its ops' (text holes included) and its
//! terminator's. The matches name every op, so a new one with an operand
//! must be added here, where the lowering's rewrites (spills, single
//! slots) and the emitter's checks all read them.

use super::{BlitPicture, Block, Cond, MusicOp, Op, Operand, Term, TextCol, TextPiece};

impl Op {
    /// The pieces of a text this op formats: a `Text`'s or a say's.
    pub fn text_pieces(&self) -> Option<&[TextPiece]> {
        match self {
            Op::Text { pieces, .. } | Op::TextWaitFormat { pieces, .. } => Some(pieces),
            _ => None,
        }
    }

    /// Whether this is one of F1's ops on the base a walk saved, which
    /// a pass may not move or treat as the owner's base.
    pub fn walks(&self) -> bool {
        matches!(
            self,
            Op::LeaveFor | Op::ForSnap { .. } | Op::ForPark { .. } | Op::ForResume { .. }
        )
    }
}

macro_rules! visit {
    ($name:ident, $cond:ident, $($m:tt)?) => {
        fn $cond(c: & $($m)? Cond, f: &mut dyn FnMut(& $($m)? Operand)) {
            match c {
                Cond::Truthy(o) => f(o),
                Cond::Compare { a, b, .. } => {
                    f(a);
                    f(b);
                }
                Cond::Button { .. } => {}
                Cond::Not(c) => $cond(c, f),
            }
        }

        impl Block {
            /// Calls `f` on every operand of the block's ops and terminator.
            pub fn $name(& $($m)? self, f: &mut dyn FnMut(& $($m)? Operand)) {
                for op in & $($m)? self.ops {
                    match op {
                        Op::Copy { dst, src } | Op::Cast { dst, src } => {
                            f(dst);
                            f(src);
                        }
                        Op::Bin { dst, a, b, .. } => {
                            f(dst);
                            f(a);
                            f(b);
                        }
                        Op::Set { dst, cond } => {
                            f(dst);
                            $cond(cond, f);
                        }
                        Op::ShiftBy { dst, count, .. } => {
                            f(dst);
                            f(count);
                        }
                        Op::Spawn { args, ok, at, .. } => {
                            for (_, o) in args {
                                f(o);
                            }
                            if let Some(o) = ok {
                                f(o);
                            }
                            if let Some(o) = at {
                                f(o);
                            }
                        }
                        Op::Rand { dst, .. }
                        | Op::ForIndex { dst, .. }
                        | Op::Shift { dst, .. }
                        | Op::RingPop { ok: dst, .. }
                        | Op::TextWaitStep { done: dst, .. } => {
                            f(dst)
                        }
                        Op::TextWaitResult { tag, index, .. } => {
                            f(tag);
                            f(index);
                        }
                        Op::RandSpan { dst, lo, hi, .. } => {
                            f(dst);
                            f(lo);
                            f(hi);
                        }
                        Op::Addr { of, .. } => f(of),
                        Op::Music(MusicOp::Play(o)) => f(o),
                        Op::LoadAt { dst, index, .. } | Op::SlotOf { dst, index, .. } => {
                            f(dst);
                            f(index);
                        }
                        Op::StoreAt { index, src, .. } => {
                            f(index);
                            f(src);
                        }
                        Op::CopyTable { from, to, .. } => {
                            f(from);
                            f(to);
                        }
                        Op::BandStore { line, src, .. } => {
                            f(line);
                            f(src);
                        }
                        Op::SetTile {
                            map, cx, cy, tile, ..
                        } => {
                            f(map);
                            f(cx);
                            f(cy);
                            f(tile);
                        }
                        Op::ClearEdits { map, .. } => f(map),
                        Op::Blit {
                            picture, col, row, ..
                        } => {
                            f(col);
                            f(row);
                            if let BlitPicture::Computed(o) = picture {
                                f(o);
                            }
                        }
                        Op::CanvasDraw { canvas, args, .. } => {
                            f(canvas);
                            for a in args {
                                f(a);
                            }
                        }
                        Op::CanvasRead {
                            canvas, args, dst, ..
                        } => {
                            f(canvas);
                            for a in args {
                                f(a);
                            }
                            f(dst);
                        }
                        Op::Save { slot } => f(slot),
                        Op::Restore { slot, ok } => {
                            f(slot);
                            if let Some(ok) = ok {
                                f(ok);
                            }
                        }
                        Op::HasSave { slot, dst } => {
                            f(slot);
                            f(dst);
                        }
                        Op::PartSet { value, .. } => f(value),
                        Op::PartPending { dst, .. } => f(dst),
                        Op::PropsAt { dst, map, cx, cy } | Op::TileAt { dst, map, cx, cy } => {
                            f(dst);
                            f(map);
                            f(cx);
                            f(cy);
                        }
                        Op::TextWaitFormat { pieces, .. } => {
                            for p in pieces {
                                match p {
                                    TextPiece::Lit(_) | TextPiece::Stored { .. } | TextPiece::Remap { .. } => {}
                                    TextPiece::U8(o)
                                    | TextPiece::U16 { value: o, .. }
                                    | TextPiece::Fixed { value: o, .. }
                                    | TextPiece::Int { value: o, .. }
                                    | TextPiece::Name { value: o, .. } => f(o),
                                }
                            }
                        }
                        Op::Text { pieces, run, .. } => {
                            for p in pieces {
                                match p {
                                    TextPiece::Lit(_) | TextPiece::Stored { .. } | TextPiece::Remap { .. } => {}
                                    TextPiece::U8(o)
                                    | TextPiece::U16 { value: o, .. }
                                    | TextPiece::Fixed { value: o, .. }
                                    | TextPiece::Int { value: o, .. }
                                    | TextPiece::Name { value: o, .. } => f(o),
                                }
                            }
                            if let Some(run) = run {
                                if let TextCol::At(col) = & $($m)? run.col {
                                    f(col);
                                }
                                f(& $($m)? run.row);
                            }
                        }
                        Op::AddrData { .. }
                        | Op::TableAddr { .. }
                        | Op::Call { .. }
                        | Op::Play(_)
                        | Op::Music(
                            MusicOp::Pause | MusicOp::Rewind | MusicOp::Stop,
                        )
                        | Op::Recycle { .. }
                        | Op::RingPush { .. }
                        | Op::Kill
                        | Op::CameraClamp
                        | Op::EmitPlace(_)
                        | Op::Emit { .. }
                        | Op::SuspendSet(_)
                        | Op::SuspendClear(_)
                        | Op::Fade { .. }
                        | Op::Shade(_)
                        | Op::BgPal(_)
                        | Op::TextWaitStart(_)
                        | Op::TextCopy { .. }
                        | Op::Fork { .. }
                        | Op::Abort { .. }
                        | Op::FillRows { .. }
                        | Op::LeaveFor
                        | Op::ForSnap { .. }
                        | Op::ForPark { .. }
                        | Op::ForResume { .. } => {}
                    }
                }
                match & $($m)? self.term {
                    Term::If { cond, .. } => $cond(cond, f),
                    Term::WaitTicksOf { n, .. } => f(n),
                    Term::Goto(_)
                    | Term::WaitTicks { .. }
                    | Term::WaitUntil { .. }
                    | Term::WaitEdge { .. }
                    | Term::Yield { .. }
                    | Term::WaitBetween { .. }
                    | Term::Return
                    | Term::End(_)
                    | Term::Rejoin { .. }
                    | Term::GotoScene { .. }
                    | Term::ForPool { .. }
                    | Term::ForNext { .. } => {}
                }
            }
        }
    };
}

visit!(operands, cond_operands,);
visit!(operands_mut, cond_operands_mut, mut);
