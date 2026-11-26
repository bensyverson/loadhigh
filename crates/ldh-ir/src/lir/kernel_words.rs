//! The kernels' working words that live in WRAM, not HRAM (patterns.md
//! Errata 402). HRAM holds 127 bytes, and every kernel's words at once took
//! 188 in a measuring build, so the words no hot path leans on moved out:
//! ldh-lower places each linked kernel's words as memory symbols past
//! everything else it placed, in this order and with no block crossing a
//! page (math32.asm steps through its eight-byte shift with `inc l`), and
//! ldh-gb's kernels read them by name with `ld`, a cycle a read or write
//! more than `ldh`. Whether a kernel is linked is decided here, once, for
//! the lowering that places its words and the emitter that embeds it.

use super::{Arith, DescPiece, Op, Program, Term, TextPiece};

/// A kernel that keeps working words in WRAM.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kernel {
    /// queue.asm: the backlog, tear and blocked count the trace's
    /// `display` reads, kept at the tick's start (QTickBegin).
    Queue,
    /// cut.asm: a cut's record, base, N, lift and fade-in freeze.
    Cut,
    /// textfixed.asm: a fixed-point or integer hole's value and digits.
    TextFixed,
    /// text16.asm: a `u16` hole's width and digits.
    Text16,
    /// textstore.asm: a shown stored text's end, depth and parked tail.
    TextStore,
    /// textwait.asm: whether a state was left with a mark to set.
    TextWait,
    /// math32.asm: four-byte `*`, `/` and `%`'s operands and result.
    Math32,
    /// music (ldh-gb music.rs): the music's state, as its statements leave
    /// it and as the driver holds it, linked in a program with a `song`.
    Music,
    /// canvas.asm: a canvas built-in's arguments and working state,
    /// linked in a program with a canvas.
    Canvas,
    /// animtiles.asm: which scene's declarations the state is of, the
    /// declaration counters and the step's working bytes, linked in a
    /// program whose scenes run a tile animation.
    AnimTiles,
    /// canvas_stamp.asm: `stamp`'s walk of a frame's objects and rows,
    /// linked in a program that stamps.
    Stamp,
}

impl Kernel {
    /// Every kernel, in the order the lowering places their words.
    pub const ALL: [Kernel; 11] = [
        Kernel::Queue,
        Kernel::Cut,
        Kernel::TextFixed,
        Kernel::Text16,
        Kernel::TextStore,
        Kernel::TextWait,
        Kernel::Math32,
        Kernel::Music,
        Kernel::Canvas,
        Kernel::AnimTiles,
        Kernel::Stamp,
    ];

    /// The kernel's words, in address order, and their bytes; each asm
    /// file says what each holds.
    pub fn words(self) -> &'static [(&'static str, u16)] {
        match self {
            Kernel::Queue => &[
                ("wShownBacklog", 2),
                ("wShownTear", 2),
                ("wShownBlocked", 2),
            ],
            Kernel::Cut => &[
                ("wCutBody", 1),
                ("wCutRec", 2),
                ("wCutBase", 2),
                ("wCutN", 2),
                ("wCutLiftAt", 2),
                ("wCutLift", 2),
                ("wFadeIn", 2),
                ("wFadeNext", 2),
            ],
            Kernel::TextFixed => &[
                ("wFixRaw", 4),
                ("wFixInt", 1),
                ("wIntN", 1),
                ("wIntD", 1),
                ("wFixKind", 1),
                ("wFixW", 1),
                ("wFixN", 1),
                ("wFixFlag", 1),
                ("wFixFrac", 8),
            ],
            Kernel::Text16 => &[("wTextW", 1), ("wTextDig", 5)],
            Kernel::TextStore => &[("wTextEnd", 2), ("wTextDepth", 1), ("wTextTail", 1)],
            Kernel::TextWait => &[("wTwMarked", 1)],
            // The remainder just above the dividend: one shift moves both.
            Kernel::Math32 => &[("wM32A", 4), ("wM32R", 4), ("wM32B", 4)],
            // canvas.asm: a built-in's arguments, the canvas's descriptor
            // (CanvasDesc_<i>, CV_DESC bytes), the ink, two bytes of
            // scratch, whether a scene started in this tick, and the
            // handle whose descriptor wCvDesc holds, plus one (0: none).
            Kernel::Canvas => &[
                ("wCvArgs", 4),
                ("wCvDesc", 19),
                ("wCvInk", 1),
                ("wCvTile", 2),
                ("wCvFresh", 1),
                ("wCvLoaded", 1),
            ],
            // animtiles.asm: the scene (plus one; 0 none) whose
            // declarations tick, the scene a start made (plus one) to
            // take over at the next tick, whether the tick's phase 5
            // started a scene, whether the ticking scene's frame 0 is
            // written; each declaration's ticks to its next step and its
            // frame; then the step's working bytes (the declaration, the
            // base and the frame it looks at, the bytes and bank of a
            // write, the base's frames and the record's end).
            Kernel::AnimTiles => &[
                ("wAnimScene", 1),
                ("wAnimPend", 1),
                ("wAnimFresh", 1),
                ("wAnimRun", 1),
                ("wAnimLeft", super::MAX_ANIM_DECLS as u16),
                ("wAnimShow", super::MAX_ANIM_DECLS as u16),
                ("wAnimI", 1),
                ("wAnimN", 1),
                ("wAnimMode", 1),
                ("wAnimEvery", 1),
                ("wAnimFirst", 1),
                ("wAnimNF", 1),
                ("wAnimBn", 1),
                ("wAnimNow", 1),
                ("wAnimPrev", 1),
                ("wAnimBytes", 1),
                ("wAnimBank", 1),
                ("wAnimFrames", 2),
                ("wAnimEnd", 2),
            ],
            // canvas_stamp.asm: the data cursor, the objects left in the
            // frame, the rows left in the object, and the object's x and
            // the row's y on the canvas.
            Kernel::Stamp => &[
                ("wStCur", 2),
                ("wStObjs", 1),
                ("wStRows", 1),
                ("wStX", 1),
                ("wStY", 1),
            ],
            Kernel::Music => &[
                ("wMusicSong", 1),
                ("wMusicState", 1),
                ("wMusicReq", 1),
                ("wMusSong", 1),
                ("wMusState", 1),
                ("wMusBank", 1),
                ("wMusMask", 1),
                ("wMusRun", 1),
                ("wMusKill", 1),
                ("wMusTake", 1),
            ],
        }
    }

    /// The bytes of all its words.
    pub fn bytes(self) -> u16 {
        self.words().iter().map(|(_, b)| b).sum()
    }

    /// Whether program `p` links the kernel.
    pub fn linked(self, p: &Program) -> bool {
        match self {
            Kernel::Queue => p.queue.is_some(),
            Kernel::Cut => cuts(p),
            Kernel::TextFixed => fixed_holes(p),
            Kernel::Text16 => u16_holes(p),
            Kernel::TextStore => shows_stored(p),
            Kernel::TextWait => !p.text_waits.is_empty(),
            Kernel::Music => !p.songs.is_empty(),
            Kernel::Canvas => !p.canvases.is_empty(),
            Kernel::AnimTiles => p.anim_tiles.is_some(),
            Kernel::Stamp => !p.stamps.is_empty(),
            Kernel::Math32 => {
                ops(p).any(|op| matches!(op, Op::Bin { op, dst, .. } if is_wide(*op, dst)))
            }
        }
    }
}

/// Every op of every script and routine.
fn ops(p: &Program) -> impl Iterator<Item = &Op> {
    p.scripts
        .iter()
        .flat_map(|s| &s.blocks)
        .chain(p.routines.iter().flat_map(|r| &r.blocks))
        .flat_map(|b| &b.ops)
}

/// The pieces of every text an op formats.
fn pieces(p: &Program) -> impl Iterator<Item = &TextPiece> {
    ops(p).flat_map(|op| op.text_pieces().unwrap_or(&[]))
}

/// Whether `Bin { op, dst, .. }` is math32.asm's: a fixed-point `*` or
/// `/`, or a `*`, `/` or `%` wider than two bytes.
pub fn is_wide(op: Arith, dst: &super::Operand) -> bool {
    matches!(op, Arith::Mul | Arith::Div | Arith::Rem) && (dst.ty().fixed() || dst.ty().bytes() > 2)
}

/// Whether any script arms a cut (Term::WaitBetween).
fn cuts(p: &Program) -> bool {
    (p.scripts.iter().flat_map(|s| &s.blocks)).any(|b| matches!(b.term, Term::WaitBetween { .. }))
}

/// Whether a fixed-point or integer hole of TextFixed's or TextInt's is
/// shown (textfixed.asm).
fn fixed_holes(p: &Program) -> bool {
    let in_desc = p
        .text_descs
        .iter()
        .flatten()
        .map(DescPiece::shown)
        .any(|d| {
            matches!(
                d,
                DescPiece::Fixed { .. }
                    | DescPiece::CopyFixed { .. }
                    | DescPiece::Int { .. }
                    | DescPiece::CopyInt { .. }
            )
        });
    in_desc || pieces(p).any(|x| matches!(x, TextPiece::Fixed { .. } | TextPiece::Int { .. }))
}

/// Whether a `u16` hole is shown (text16.asm).
fn u16_holes(p: &Program) -> bool {
    let in_desc = (p.text_descs.iter().flatten().map(DescPiece::shown))
        .any(|d| matches!(d, DescPiece::U16 { .. } | DescPiece::CopyU16 { .. }));
    in_desc || pieces(p).any(|x| matches!(x, TextPiece::U16 { .. }))
}

/// Whether the program shows a stored text or a name (textstore.asm).
fn shows_stored(p: &Program) -> bool {
    // A program that draws no text has no queue, and no TextLit for
    // textstore.asm to call: its stored texts are never shown (a table's
    // or a start value's text in a game that only saves them). Nor does
    // one whose code shows none and copies none: a picked say's texts,
    // laid out at compile time, keep no descriptor (06 Revision 1235).
    // A saved var holding text shows one too: the save code reads the
    // place through its descriptor when a stored value sits there
    // (question 996 (a); ldh-gb saves.asm ▸ SavTextIn).
    let saved_text = p.saves.as_ref().is_some_and(super::Saves::holds_text);
    let copies = || ops(p).any(|op| matches!(op, Op::TextCopy { .. }));
    // A `menu targets` shows its entries' names when it opens (ldh-gb
    // targets.asm).
    let targets = p.text_waits.iter().any(|w| match &w.run {
        super::TextWaitRun::Menu(m) => m.targets.is_some(),
        _ => false,
    });
    saved_text
        || targets
        || p.queue.is_some() && !p.text_descs.is_empty() && copies()
        || pieces(p).any(|x| matches!(x, TextPiece::Stored { .. } | TextPiece::Name { .. }))
}
