//! The write queue's visible lane as far as the record's `display` needs it
//! (04 §7 ▸ Commit groups; 06 ▸ Trace format ▸ `display`). Each write is
//! shaped into entries by the function the ROM shares (ldh-target's
//! `WriteBudget::shape`: split at a page, charged `length + E`); a tick's
//! entries close as one group behind a header H, and one drain of B per
//! tick applies them, stopping before an item that does not fit. A stop
//! that leaves a group with an entry applied and one pending is a tear,
//! an error outside `allow tear`. A scene start's implicit cut applies
//! everything queued, unbudgeted (04 §7 ▸ Scene start); a `seamless`
//! scene's first tick is one group behind its map draw, which drains over
//! as many ticks as it takes and never tears (04 §7 ▸ Tile data under
//! `seamless` ▸ The order). Each entry carries the cells it writes (a
//! text's glyphs, a map's tiles), or none for tile data, and lands them in
//! the screen's cells as it is applied (screen.rs), so a test's `shown`
//! and the framebuffer read what the drains have landed.
//!
//! Every record is placed in the ROM's ring of whole records as queue.asm
//! places it (ldh-target's `QueueRing`: its size, each record's layout,
//! the wrap; a `clear`'s rows as fill records, 8 bytes however long the
//! run: question 812 (b)), so an append blocks where the ROM's does: it
//! then runs one budgeted drain of the published groups and tries again
//! (04 §7 ▸ A full queue stalls the tick), or, in a tick drained with the
//! display off,
//! lands everything queued and starts the ring over (queue.asm ▸
//! FlushPending). An append with nothing published to drain could wait
//! for ever, a debug error (the ROM's QFull; question 549).
//!
//! A write opts its group in when its scene is declared `allow tear`, or
//! when it is made while the running code is inside an `allow tear { }`
//! block (trail.rs ▸ Opted; question 518).
//!
//! Not built: the `double` lane, its flips and twins (no construct of the
//! typed AST queues a flip: open question 450), so `pending`, `shown` and
//! `backlog.double` stay 0.

use std::collections::VecDeque;

use ldh_ir::animtiles::FrameWrite;
use ldh_target::{Entry, Record, Write, WriteBudget};

use crate::error::DebugCheck;
use crate::screen::{Cell, Screen};

/// One entry as it lands: where, how long, and its cells (one a byte),
/// or None for a write of tile data.
#[derive(Clone, Debug)]
struct Landing {
    entry: Entry,
    cells: Option<Vec<Cell>>,
    /// A variable font's owned tile and its pixels, for a write of one
    /// (vartype.rs).
    owned: Option<(u16, [u8; 8])>,
    /// A background tile animation's step: the base it rewrites and the
    /// frame it lands (animtiles.rs).
    frame: Option<FrameWrite>,
}

impl Landing {
    fn land(&self, screen: &mut Screen) {
        let e = self.entry;
        match (self.owned, self.frame) {
            (Some((n, rows)), _) => screen.land_owned(n, rows),
            (None, Some(f)) => screen.land_frame(f),
            (None, None) => screen.land(e.address, e.length, self.cells.as_deref()),
        }
    }
}

/// What a write lands where it is applied: the cells it writes, one a
/// byte; a variable font's owned tile and its pixels; or a tile
/// animation's frame. A write of plain tile data carries none.
#[derive(Clone, Copy, Debug, Default)]
struct Payload<'a> {
    cells: Option<&'a [Cell]>,
    owned: Option<(u16, [u8; 8])>,
    frame: Option<FrameWrite>,
}

/// A record in the ring: where it starts, what it is charged against B,
/// and what it is.
#[derive(Clone, Debug)]
struct Slot {
    at: u16,
    charge: u32,
    item: Item,
}

#[derive(Clone, Debug)]
enum Item {
    /// A group header, charged H.
    Header,
    /// An entry, charged its length + E.
    Entry(Landing),
    /// The record that sends the drain to the ring's start: no charge.
    Wrap,
}

/// A closed group: its records still to apply, whether an entry of it
/// was applied, and what a drain that stops inside it counts.
#[derive(Clone, Debug)]
struct Group {
    slots: VecDeque<Slot>,
    started: bool,
    tearing: Tearing,
}

/// What a drain stopping inside a group, with its header and an entry
/// applied, counts.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Tearing {
    /// A tear, a debug error (04 §7 ▸ A group over B).
    #[default]
    Refused,
    /// A tear, counted: the group is opted in by `allow tear`.
    Allowed,
    /// Nothing: a `seamless` scene's first tick, map draw and all, drains
    /// over as many ticks as it takes, counting no tear, allowed or not.
    Exempt,
}

/// How a write is appended: whether it opts its group in to tearing
/// (the header has one flag, so a write opted in opts in its whole group:
/// open question 451), whether its tick is drained with the display off,
/// whether it is the camera streamer's column, whose cells the ROM
/// queues as records of their own layout (stream.asm ▸ ColumnRec), and
/// whether it is one byte repeated, queued as fill records (`clear`;
/// question 812 (b)).
#[derive(Clone, Copy, Debug, Default)]
pub struct Append {
    pub allow_tear: bool,
    pub flushed: bool,
    pub column: bool,
    pub fill: bool,
}

/// The visible lane: the groups waiting, the open tick's records, the
/// ring's tail, and the tears so far.
#[derive(Clone, Debug, Default)]
pub struct Queue {
    groups: VecDeque<Group>,
    open: Vec<Slot>,
    /// What the open tick's group will count when a drain stops in it.
    open_tearing: Tearing,
    /// The tears so far, in 16 bits as the ROM's `hTear` (wrapping past
    /// 65,535; review rv170).
    pub tear: u16,
    /// The groups closed so far, a flush's open entries counting as one:
    /// the number the open group takes when it closes.
    closed: u64,
    /// Where the ring's next record goes, from its start.
    tail: u16,
    /// A debug error met while appending (a blocked drain's tear, a full
    /// queue nothing can drain), reported at the tick's drain.
    fault: Option<DebugCheck>,
    /// The drains run for blocked appends so far: the ROM's drains on
    /// request, each in a lag frame; in 16 bits as the ROM's `hBlocked`.
    pub blocked: u16,
    /// The queue as the tick's drain left it, before a `seamless` draw
    /// queued after it can block and drain more: what the trace's
    /// `display` reads (the ROM keeps it at the next tick's start,
    /// queue.asm ▸ QTickBegin, ahead of its SeamTick).
    shown: Shown,
}

/// What the trace's `display` reads of the visible lane: its backlog, the
/// tears so far and the drains blocked appends have asked for so far
/// (question 813 (b)).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Shown {
    pub backlog: u32,
    pub tear: u16,
    pub blocked: u16,
}

impl Queue {
    /// A write in this tick's group, as the entries the shared function
    /// shapes it into, each placed in the ring; `cells` are what it
    /// writes, one a byte, or None for tile data. A blocked append drains
    /// into `screen`.
    pub fn write(
        &mut self,
        b: &WriteBudget,
        w: Write,
        how: Append,
        cells: Option<&[Cell]>,
        screen: &mut Screen,
    ) {
        if how.allow_tear && self.open_tearing == Tearing::Refused {
            self.open_tearing = Tearing::Allowed;
        }
        self.push(
            b,
            w,
            how,
            Payload {
                cells,
                ..Payload::default()
            },
            screen,
        );
    }

    /// A write of owned tile `n`'s data in this tick's group, `w` its one
    /// 16-byte entry, landing `rows` as its pixels (vartype.rs).
    pub fn write_owned(
        &mut self,
        b: &WriteBudget,
        w: Write,
        how: Append,
        (n, rows): (u16, [u8; 8]),
        screen: &mut Screen,
    ) {
        if how.allow_tear && self.open_tearing == Tearing::Refused {
            self.open_tearing = Tearing::Allowed;
        }
        let payload = Payload {
            owned: Some((n, rows)),
            ..Payload::default()
        };
        self.push(b, w, how, payload, screen);
    }

    /// A background tile animation's step in this tick's group: `w` the
    /// base's tile data, landing `frame`'s pixels in it (animtiles.rs).
    pub fn write_frame(
        &mut self,
        b: &WriteBudget,
        w: Write,
        how: Append,
        frame: FrameWrite,
        screen: &mut Screen,
    ) {
        if how.allow_tear && self.open_tearing == Tearing::Refused {
            self.open_tearing = Tearing::Allowed;
        }
        let payload = Payload {
            frame: Some(frame),
            ..Payload::default()
        };
        self.push(b, w, how, payload, screen);
    }

    /// One part unit in this tick's group: `w` its 32 bytes of the sprite
    /// store, which the drain copies into video memory, in a record of its
    /// own that carries no data (04 §7 ▸ Sprite parts; the ring's
    /// `Record::Unit`). The interpreter marks a slot's tiles loaded when
    /// the parts' stream takes them (`parts::take`), the tick they are
    /// queued, so the landing writes nothing known here.
    pub fn write_unit(&mut self, b: &WriteBudget, w: Write, how: Append, screen: &mut Screen) {
        if how.allow_tear && self.open_tearing == Tearing::Refused {
            self.open_tearing = Tearing::Allowed;
        }
        debug_assert!(
            u32::from(w.address) % b.page_bytes + u32::from(w.length) <= b.page_bytes,
            "a part unit crosses a page"
        );
        let landing = Landing {
            entry: Entry {
                address: w.address,
                length: w.length,
            },
            cells: None,
            owned: None,
            frame: None,
        };
        self.append(b, Record::Unit, landing, b.part_charge, how.flushed, screen);
    }

    /// `w`'s entries, each with its share of `cells`.
    fn push(
        &mut self,
        b: &WriteBudget,
        w: Write,
        how: Append,
        payload: Payload<'_>,
        screen: &mut Screen,
    ) {
        let Payload {
            cells,
            owned,
            frame,
        } = payload;
        let entries = if how.fill {
            b.shape_fill(w)
        } else {
            b.shape(w)
        };
        for entry in entries {
            let from = usize::from(entry.address.wrapping_sub(w.address));
            let cells = cells.map(|g| {
                g.iter()
                    .skip(from)
                    .take(usize::from(entry.length))
                    .copied()
                    .collect()
            });
            let record = if how.column {
                Record::Column
            } else if how.fill {
                Record::Fill
            } else {
                Record::Entry(entry.length)
            };
            let landing = Landing {
                entry,
                cells,
                owned,
                frame,
            };
            self.append(b, record, landing, b.charge(entry), how.flushed, screen);
        }
    }

    /// One entry into the ring, behind the tick's header when it is the
    /// group's first (the two reserved together, as queue.asm's QReserve
    /// does), waiting for room as the ROM does. `charge` is what it costs
    /// the drain: `length + E` for an entry, [`WriteBudget::part_charge`]
    /// for a part unit, whose handler costs more than its copy.
    fn append(
        &mut self,
        b: &WriteBudget,
        record: Record,
        landing: Landing,
        charge: u32,
        flushed: bool,
        screen: &mut Screen,
    ) {
        let ring = b.ring;
        let size = ring.size(record);
        let entry = Item::Entry(landing);
        loop {
            let headed = !self.open.is_empty();
            let need = size + if headed { 0 } else { ring.size(Record::Header) };
            if self.fault.is_some() {
                // The run stops at this tick's drain; keep the entry only.
                self.open.push(Slot {
                    at: self.tail,
                    charge,
                    item: entry,
                });
                return;
            }
            if let Some(fit) = ring.fit(self.head(), self.tail, need) {
                if let Some(at) = fit.wrap {
                    self.open.push(Slot {
                        at,
                        charge: 0,
                        item: Item::Wrap,
                    });
                }
                let mut at = fit.at;
                if !headed {
                    self.open.push(Slot {
                        at,
                        charge: b.group_header,
                        item: Item::Header,
                    });
                    at += ring.size(Record::Header);
                }
                self.open.push(Slot {
                    at,
                    charge,
                    item: entry,
                });
                self.tail = at + size;
                return;
            }
            if flushed {
                self.land_all(screen);
            } else if self.groups.is_empty() {
                self.fault = Some(DebugCheck::QueueFull { bytes: need });
            } else {
                self.blocked = self.blocked.wrapping_add(1);
                if let Err(e) = self.drain_budget(b, screen) {
                    self.fault = Some(e);
                }
            }
        }
    }

    /// Where the ring's oldest record still queued starts: the first
    /// waiting group's, else the open tick's first, else the tail (an
    /// empty ring). The ROM's drain leaves its head there.
    fn head(&self) -> u16 {
        self.groups
            .iter()
            .flat_map(|g| g.slots.front())
            .chain(self.open.first())
            .next()
            .map_or(self.tail, |s| s.at)
    }

    /// A `seamless` scene's map draw, queued whole as the start of its
    /// first tick's group, ahead of that tick's own writes, and that group
    /// exempt from tearing (04 §7 ▸ Tile data under `seamless` ▸ The
    /// order). Called between the `goto`'s tick's drain and the new
    /// scene's first tick, so the open group is empty; it blocks behind
    /// the old scene's backlog as any append does.
    pub fn seamless_draw(
        &mut self,
        b: &WriteBudget,
        draw: &[(Write, Vec<Cell>)],
        screen: &mut Screen,
    ) {
        self.open_tearing = Tearing::Exempt;
        for (w, cells) in draw {
            let payload = Payload {
                cells: Some(cells),
                ..Payload::default()
            };
            self.push(b, *w, Append::default(), payload, screen);
        }
    }

    /// Phase 6's end: the tick's group closes and one drain of B runs. A
    /// stop inside a group not opted in is a tear the ROM does not allow,
    /// and an entry charged more than B, which no drain could apply, is an
    /// error here, where the tick is drained against B, and not in a tick
    /// a scene start flushes (question 453 (b)). A queue the drain empties
    /// starts its ring over, as the ROM's next tick does (QTickBegin).
    pub fn drain(&mut self, b: &WriteBudget, screen: &mut Screen) -> Result<(), DebugCheck> {
        self.close(b)?;
        let drained = self.drain_budget(b, screen);
        if self.groups.is_empty() {
            self.tail = 0;
        }
        self.shown = Shown {
            backlog: self.backlog(),
            tear: self.tear,
            blocked: self.blocked,
        };
        drained
    }

    /// What the trace's `display` reads.
    pub fn shown(&self) -> Shown {
        self.shown
    }

    /// The error an append met in this tick, if any, which stops the run
    /// at its drain.
    pub fn take_fault(&mut self) -> Result<(), DebugCheck> {
        self.fault.take().map_or(Ok(()), Err)
    }

    /// Frames of their own between two ticks, for the part stream's forced
    /// unit (04 §7 ▸ Sprite parts): what is queued closes as a group, and
    /// while any group waits one budgeted drain runs, counted in `blocked`
    /// as the ROM's drain on request is. A drain's error stops the run at
    /// the tick's own drain.
    pub fn drain_between_ticks(&mut self, b: &WriteBudget, screen: &mut Screen) {
        if let Err(e) = self.close(b) {
            self.fault = Some(e);
        }
        while self.fault.is_none() && !self.groups.is_empty() {
            self.blocked = self.blocked.wrapping_add(1);
            if let Err(e) = self.drain_budget(b, screen) {
                self.fault = Some(e);
            }
        }
    }

    /// Whether the open group is a `seamless` start's map draw, queued ahead
    /// of the new scene's first tick.
    pub fn draw_open(&self) -> bool {
        self.open_tearing == Tearing::Exempt
    }

    /// One drain of B over the closed groups.
    fn drain_budget(&mut self, b: &WriteBudget, screen: &mut Screen) -> Result<(), DebugCheck> {
        let mut budget = b.budget;
        while let Some(g) = self.groups.front_mut() {
            while let Some(first) = g.slots.front() {
                if first.charge > budget {
                    break;
                }
                budget -= first.charge;
                if let Some(Slot {
                    item: Item::Entry(landing),
                    ..
                }) = g.slots.pop_front()
                {
                    landing.land(screen);
                    g.started = true;
                }
            }
            if !g.slots.is_empty() {
                // The header and at least one entry applied; a group not
                // yet started, or only its header, is lag, not a tear.
                if g.started {
                    match g.tearing {
                        Tearing::Refused => {
                            self.tear = self.tear.wrapping_add(1);
                            return Err(DebugCheck::UnallowedTear);
                        }
                        Tearing::Allowed => self.tear = self.tear.wrapping_add(1),
                        Tearing::Exempt => {}
                    }
                }
                return Ok(());
            }
            self.groups.pop_front();
        }
        Ok(())
    }

    /// The display-off drain of a scene start's implicit cut: the tick's
    /// group closes and everything queued is applied, unbudgeted, so the
    /// backlog empties and nothing tears (04 §7 ▸ Scene start; 05 ▸ Cuts).
    /// Each entry lands in order, the waiting groups' before the open
    /// tick's.
    pub fn flush(&mut self, screen: &mut Screen) {
        self.land_all(screen);
        self.open_tearing = Tearing::Refused;
        self.shown = Shown {
            backlog: 0,
            tear: self.tear,
            blocked: self.blocked,
        };
    }

    /// Everything queued lands, the open tick's records a group of their
    /// own, and the ring starts over (queue.asm ▸ FlushPending).
    fn land_all(&mut self, screen: &mut Screen) {
        if !self.open.is_empty() {
            self.closed += 1;
        }
        let groups = self.groups.drain(..).flat_map(|g| g.slots);
        for s in groups.chain(self.open.drain(..)) {
            if let Item::Entry(landing) = s.item {
                landing.land(screen);
            }
        }
        self.tail = 0;
    }

    fn close(&mut self, b: &WriteBudget) -> Result<(), DebugCheck> {
        let tearing = std::mem::take(&mut self.open_tearing);
        if let Some(charge) = self.open_entries().find(|&c| c > b.budget) {
            return Err(DebugCheck::WriteOverBudget { charge });
        }
        if self.open.is_empty() {
            return Ok(());
        }
        self.groups.push_back(Group {
            slots: self.open.drain(..).collect(),
            started: false,
            tearing,
        });
        self.closed += 1;
        Ok(())
    }

    /// The open tick's entries' charges.
    fn open_entries(&self) -> impl Iterator<Item = u32> + '_ {
        self.open
            .iter()
            .filter(|s| matches!(s.item, Item::Entry(_)))
            .map(|s| s.charge)
    }

    /// The number of the open tick's group, which a write queued now
    /// joins, for [`Queue::landed`].
    pub fn open_group(&self) -> u64 {
        self.closed
    }

    /// Whether group `n` (an [`Queue::open_group`] of an earlier moment)
    /// has landed whole: closed, and drained or flushed.
    pub fn landed(&self, n: u64) -> bool {
        n < self.closed - self.groups.len() as u64
    }

    /// A mark for [`Queue::landed_through`]: the count of groups that hold
    /// every write queued so far, the open tick's counting if it holds any.
    /// A tick that queued nothing adds no group (`close`), so the mark of a
    /// moment with nothing open is the groups closed already.
    pub fn mark(&self) -> u64 {
        self.closed + u64::from(!self.open.is_empty())
    }

    /// Whether every write queued at the moment `mark` was taken has
    /// landed: its groups closed, and drained or flushed.
    pub fn landed_through(&self, mark: u64) -> bool {
        mark <= self.closed - self.groups.len() as u64
    }

    /// What the queue is charged now: the closed groups' items still
    /// waiting and the open tick's entries, its header not counted.
    pub fn charged(&self) -> u32 {
        self.backlog() + self.open_charge()
    }

    /// What the open tick's entries are charged so far, its header not
    /// counted.
    pub fn open_charge(&self) -> u32 {
        self.open_entries().sum()
    }

    /// Whether a `seamless` scene's map draw has not all landed: its
    /// group, exempt from tearing, is still open or waiting.
    pub fn drawing(&self) -> bool {
        self.open_tearing == Tearing::Exempt
            || self.groups.iter().any(|g| g.tearing == Tearing::Exempt)
    }

    /// The visible lane's backlog: the charges still queued.
    pub fn backlog(&self) -> u32 {
        self.groups
            .iter()
            .flat_map(|g| &g.slots)
            .map(|s| s.charge)
            .sum()
    }
}
