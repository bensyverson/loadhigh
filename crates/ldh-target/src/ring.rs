//! The write queue as bytes: the ROM keeps its visible lane in a ring of
//! whole records (ldh-gb queue.asm ▸ QFits), and an append that finds no
//! room blocks until a drain makes some (04 §7 ▸ A full queue stalls the
//! tick). Both executors place every record through [`QueueRing::fit`],
//! so the same append blocks on both, and the shaping function's charges
//! ([`crate::WriteBudget::shape`]) stay the semantics of the drain while
//! these sizes decide only when the queue is full.

/// The ring's size and each record's layout in it (queue.asm's header):
/// what the shared function gives as each item's physical size.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct QueueRing {
    /// The ring's bytes: the visible lane's capacity, fixed for every
    /// program until the checker's drain model sizes it (question 549).
    pub bytes: u16,
    /// A group header: `dw GroupRec; db charge, flags`.
    pub header: u16,
    /// An entry before its data: `dw EntryCheck; db charge, padlen; dw
    /// dest; dw copier`, the data then padded to even.
    pub entry: u16,
    /// One cell of the camera streamer's column: `dw ColumnRec; db charge,
    /// tile; dw dest` (stream.asm).
    pub column: u16,
    /// A part unit, 32 bytes of a parted sprite's art copied from the ROM
    /// by the drain: `dw UnitCheck; db charge, bank; dw dest, src`, its
    /// data in the store, not in the ring (04 §7 ▸ Sprite parts).
    pub unit: u16,
    /// A fill, one byte repeated: an entry's layout with the byte where a
    /// copy has its pad length and no data, `dw EntryCheck; db charge,
    /// byte; dw dest; dw copier`, however long the run (question 812).
    pub fill: u16,
    /// The longest run one fill writes: the fill copier's unrolled stores
    /// (queue.asm ▸ FillTop), a hardware map's row.
    pub fill_max: u16,
    /// The record that sends the drain back to the ring's start, kept
    /// free past every record so the next one may wrap.
    pub wrap: u16,
}

/// A record a write appends, by layout.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Record {
    /// A tick's group header, reserved with its first entry.
    Header,
    /// An entry of this many bytes (1 to 128, within a page).
    Entry(u16),
    /// One cell of the camera streamer's column, an entry of one byte.
    Column,
    /// A part unit: the drain copies 32 bytes from ROM art into its
    /// destination; the record carries no data of its own.
    Unit,
    /// A fill of 1 to `fill_max` bytes of one value, within a page.
    Fill,
}

/// Where [`QueueRing::fit`] puts a record: at `at`, after a wrap record
/// written at `wrap` when the record would not fit before the end.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Fit {
    pub at: u16,
    pub wrap: Option<u16>,
}

impl QueueRing {
    /// The bytes `r` takes in the ring.
    pub fn size(&self, r: Record) -> u16 {
        match r {
            Record::Header => self.header,
            Record::Entry(length) => self.entry + length.div_ceil(2) * 2,
            Record::Column => self.column,
            Record::Unit => self.unit,
            Record::Fill => self.fill,
        }
    }

    /// Where `need` bytes go with the ring's head and tail at these
    /// offsets, head equal to tail being an empty ring (QFits): with the
    /// tail at or past the head, at the tail when they end `wrap` bytes
    /// short of the ring's end, else at the start behind a wrap record
    /// when they end short of the head there; with the tail below the
    /// head, at the tail when they end short of it. None when they do not
    /// fit, so the append blocks.
    pub fn fit(&self, head: u16, tail: u16, need: u16) -> Option<Fit> {
        let (head, tail, need) = (u32::from(head), u32::from(tail), u32::from(need));
        if tail >= head {
            if tail + need + u32::from(self.wrap) <= u32::from(self.bytes) {
                return Some(Fit {
                    at: tail as u16,
                    wrap: None,
                });
            }
            return (need < head).then_some(Fit {
                at: 0,
                wrap: Some(tail as u16),
            });
        }
        (tail + need < head).then_some(Fit {
            at: tail as u16,
            wrap: None,
        })
    }

    /// Whether a group of `group` bytes, whose largest reservation (one
    /// record, or a header with its first entry) is `largest`, fits the
    /// ring from wherever an empty ring's head is: what the records before
    /// a wrap can leave unused is at most `largest + wrap - 1`, and the
    /// records after it must end short of the head.
    pub fn holds(&self, group: u32, largest: u16) -> bool {
        group + u32::from(largest) + u32::from(self.wrap) <= u32::from(self.bytes)
    }
}
