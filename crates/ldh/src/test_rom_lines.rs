//! A line read on the ROM (`scroll_x_at`, `scroll_y_at`, `show_at`; 07 ▸
//! `ldh test`, Revision 1557): the interpreter's answer matched with the
//! entry for that line in gbcli's `drawn` (LCDC, SCX and SCY as the line
//! began drawing), of the frame the read's tick published.
//!
//! Which frame is that: a tick's stop comes after the VBlank handler that
//! preceded the tick, so the tick's frame is published at the first
//! VBlank after the stop, and the picture it makes is the frame drawn
//! after that VBlank, the second visible frame to complete after the stop
//! (the first is the one in progress at the stop, or the one the stop
//! precedes). That holds whether or not a tick lags (a lag frame repeats
//! the last, and publishing is at the first VBlank either way) and for a
//! tick the display was off for: the first frame after the LCD comes on is
//! listed by gbcli, blank, and counts as the first. [`Frames`] puts the
//! entries of the runs after the stop together (a frame split by a
//! stop is two entries) and numbers the frames as they complete.

use gbcli_protocol::RasterFrameScroll;
use ldh_interp::{LineRead, RomOutcome};

/// The screen's height in lines.
const LINES: usize = 144;

/// The visible frames to complete after a tick's stop before its own
/// picture is the one that completes (▸ module doc).
const FRAMES_AFTER_STOP: u64 = 2;

/// What one drawn line began with.
#[derive(Clone, Copy, Debug)]
struct Seen {
    scx: u8,
    scy: u8,
    /// None where gbcli reported no LCDC (a document before protocol 13).
    lcdc: Option<u8>,
}

/// A frame's lines as gbcli listed them, by line.
#[derive(Clone, Debug)]
struct Frame {
    lines: Vec<Option<Seen>>,
    /// The line the next entry of this frame starts at.
    next: usize,
}

/// The frames a stream of runs drew, as they complete.
#[derive(Debug, Default)]
pub struct Frames {
    cur: Option<Frame>,
    /// How many frames have completed.
    done: u64,
    /// The completed frames a read still waits on, by number.
    held: Vec<(u64, Frame)>,
}

/// A line read waiting on the frame its tick published.
#[derive(Clone, Debug)]
pub struct Line {
    /// The tick count when it was read (a divergence names it).
    pub ticks: u32,
    pub read: LineRead,
    pub line: u8,
    /// The interpreter's answer: the scroll byte, or 1 for a shown line.
    pub value: u8,
    /// The number of the frame that holds its answer.
    need: u64,
}

impl Frames {
    /// Starts counting afresh, as the first run drawn after a stop will.
    pub fn reset(&mut self) {
        *self = Frames::default();
    }

    /// A read now: the frame that answers it is the second to complete
    /// after the stop the read was made at, which the frames fed so far
    /// end at.
    pub fn wait(&self, ticks: u32, read: LineRead, line: u8, value: u8) -> Line {
        Line {
            ticks,
            read,
            line,
            value,
            need: self.done + FRAMES_AFTER_STOP,
        }
    }

    /// Takes in the entries a run drew: each starts a frame, or continues
    /// the one a stop split where it left off, and a frame that reaches
    /// the last line is complete.
    pub fn feed(&mut self, drawn: &[RasterFrameScroll], waiting: &[Line]) {
        for f in drawn {
            let first = usize::from(f.first_line);
            let continues = first > 0 && self.cur.as_ref().is_some_and(|c| c.next == first);
            if !continues {
                self.cur = Some(Frame {
                    lines: vec![None; LINES],
                    next: first,
                });
            }
            let Some(c) = self.cur.as_mut() else {
                continue;
            };
            for (i, (&scx, &scy)) in f.scx.iter().zip(&f.scy).enumerate() {
                if let Some(slot) = c.lines.get_mut(first + i) {
                    *slot = Some(Seen {
                        scx,
                        scy,
                        lcdc: f.lcdc.get(i).copied(),
                    });
                }
            }
            c.next = first + f.scx.len();
            if c.next >= LINES {
                self.done += 1;
                if let Some(frame) = self.cur.take()
                    && waiting.iter().any(|l| l.need == self.done)
                {
                    self.held.push((self.done, frame));
                }
            }
        }
    }

    /// Judges each of `waiting` whose frame has completed, removing it;
    /// the rest keep waiting.
    pub fn judge(&mut self, waiting: &mut Vec<Line>) -> Result<(), RomOutcome> {
        let mut still = Vec::new();
        for l in std::mem::take(waiting) {
            let Some((_, frame)) = self.held.iter().find(|(n, _)| *n == l.need) else {
                still.push(l);
                continue;
            };
            let at = usize::from(l.line);
            let seen =
                frame
                    .lines
                    .get(at)
                    .copied()
                    .flatten()
                    .ok_or_else(|| RomOutcome::Skipped {
                        at: None,
                        why: format!(
                            "`{}({})` read on tick {}, whose frame gbcli listed without that line \
                         (the run it was drawn in began after the line)",
                            l.read.word(),
                            l.line,
                            l.ticks
                        ),
                    })?;
            let rom = match l.read {
                LineRead::ScrollX => seen.scx,
                LineRead::ScrollY => seen.scy,
                LineRead::Show => {
                    let lcdc = seen.lcdc.ok_or_else(|| {
                        RomOutcome::Error(
                            "gbcli's raster result lists no LCDC per line (a protocol before 13)"
                                .into(),
                        )
                    })?;
                    lcdc & 1
                }
            };
            if rom != l.value {
                let word = |v: u8| match l.read {
                    LineRead::Show => (v != 0).to_string(),
                    _ => v.to_string(),
                };
                return Err(RomOutcome::Diverged {
                    tick: l.ticks,
                    path: format!("{}({})", l.read.word(), l.line),
                    interpreter: word(l.value),
                    rom: word(rom),
                });
            }
        }
        self.held
            .retain(|(n, _)| still.iter().any(|l| l.need == *n));
        *waiting = still;
        Ok(())
    }
}
