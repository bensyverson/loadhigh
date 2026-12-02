//! A builder of packed songs for focused tests: the layout gbcli's blob has
//! (descriptor, order list, patterns, subpatterns, instruments, routines,
//! waves; every pointer an offset), with the cells and instruments a test
//! names and everything else blank.

use ldh_music::Song;

pub const NO_NOTE: u8 = 90;

/// One pattern cell: note index (or [`NO_NOTE`]), instrument 0 to 15, and the
/// 12-bit effect.
#[derive(Clone, Copy)]
pub struct Cell {
    pub note: u8,
    pub instrument: u8,
    pub effect: u16,
}

pub const BLANK: Cell = Cell {
    note: NO_NOTE,
    instrument: 0,
    effect: 0,
};

pub fn note(note: u8, instrument: u8) -> Cell {
    Cell {
        note,
        instrument,
        effect: 0,
    }
}

pub fn fx(effect: u16) -> Cell {
    Cell { effect, ..BLANK }
}

/// An instrument record: six bytes, the subpattern (an index into the
/// builder's subpatterns) named by its pointer. A noise instrument uses
/// `bytes[0]` (envelope) and `bytes[3]` (its mask).
#[derive(Clone, Copy)]
pub struct Instrument {
    pub bytes: [u8; 6],
    pub subpattern: Option<usize>,
}

/// A duty instrument: sweep off, duty 50%, envelope 15, high mask 0x80.
pub fn duty() -> Instrument {
    Instrument {
        bytes: [0x08, 0x80, 0xF0, 0, 0, 0x80],
        subpattern: None,
    }
}

pub struct Builder {
    pub ticks_per_row: u8,
    /// Each order's four pattern indexes.
    pub orders: Vec<[usize; 4]>,
    /// Patterns by index: row to cell.
    pub patterns: Vec<Vec<(usize, Cell)>>,
    pub duty: Vec<Instrument>,
    pub wave: Vec<Instrument>,
    pub noise: Vec<Instrument>,
    /// Subpatterns: 32 rows each, as `dn note,jump,effect` cells with the
    /// jump in `instrument`.
    pub subpatterns: Vec<Vec<(usize, Cell)>>,
    /// Each routine's bytes; empty is the one `ret`.
    pub routines: [Vec<u8>; 16],
    pub waves: Vec<[u8; 16]>,
}

impl Builder {
    pub fn new() -> Builder {
        Builder {
            ticks_per_row: 6,
            orders: vec![[0, 1, 2, 3]],
            patterns: vec![Vec::new(); 4],
            duty: vec![duty()],
            wave: Vec::new(),
            noise: Vec::new(),
            subpatterns: Vec::new(),
            routines: Default::default(),
            waves: Vec::new(),
        }
    }

    /// Puts `cell` at `row` of channel `ch`'s first pattern.
    pub fn at(mut self, ch: usize, row: usize, cell: Cell) -> Builder {
        self.patterns[ch].push((row, cell));
        self
    }

    pub fn blob(&self) -> Vec<u8> {
        let mut b: Vec<u8> = Vec::new();
        let mut fixups: Vec<(usize, String)> = Vec::new();
        let mut labels: Vec<(String, usize)> = Vec::new();
        fn dw(b: &mut Vec<u8>, fixups: &mut Vec<(usize, String)>, label: String) {
            fixups.push((b.len(), label));
            b.extend_from_slice(&[0, 0]);
        }
        b.push(self.ticks_per_row);
        for l in [
            "order_cnt",
            "o1",
            "o2",
            "o3",
            "o4",
            "duty",
            "wave",
            "noise",
            "routines",
            "waves",
        ] {
            dw(&mut b, &mut fixups, l.into());
        }
        labels.push(("order_cnt".into(), b.len()));
        b.push((self.orders.len() * 2) as u8);
        for ch in 0..4 {
            labels.push((format!("o{}", ch + 1), b.len()));
            for o in &self.orders {
                dw(&mut b, &mut fixups, format!("p{}", o[ch]));
            }
        }
        for (i, rows) in self.patterns.iter().enumerate() {
            labels.push((format!("p{i}"), b.len()));
            for row in 0..64 {
                let c = rows
                    .iter()
                    .rev()
                    .find(|(r, _)| *r == row)
                    .map_or(BLANK, |(_, c)| *c);
                b.extend_from_slice(&dn(c.note, c.instrument, c.effect));
            }
        }
        for (i, rows) in self.subpatterns.iter().enumerate() {
            labels.push((format!("sp{i}"), b.len()));
            for row in 0..32 {
                let c = rows
                    .iter()
                    .rev()
                    .find(|(r, _)| *r == row)
                    .map_or(BLANK, |(_, c)| *c);
                b.extend_from_slice(&dn(c.note, c.instrument, c.effect));
            }
        }
        for (label, set) in [
            ("duty", &self.duty),
            ("wave", &self.wave),
            ("noise", &self.noise),
        ] {
            labels.push((label.into(), b.len()));
            for ins in set {
                // The noise instrument is its envelope, the subpattern, its
                // mask and two spare bytes; the others three register bytes,
                // the subpattern and the high mask.
                let noise = label == "noise";
                b.extend_from_slice(&ins.bytes[..if noise { 1 } else { 3 }]);
                match ins.subpattern {
                    Some(sp) => dw(&mut b, &mut fixups, format!("sp{sp}")),
                    None => b.extend_from_slice(&[0, 0]),
                }
                if noise {
                    b.extend_from_slice(&[ins.bytes[3], 0, 0]);
                } else {
                    b.push(ins.bytes[5]);
                }
            }
        }
        let mut starts = Vec::new();
        for r in &self.routines {
            starts.push(b.len());
            b.extend_from_slice(r);
            b.push(0xC9);
        }
        labels.push(("routines".into(), b.len()));
        for s in starts {
            b.extend_from_slice(&(s as u16).to_le_bytes());
        }
        labels.push(("waves".into(), b.len()));
        for w in &self.waves {
            b.extend_from_slice(w);
        }
        for (at, label) in fixups {
            let to = labels.iter().find(|(l, _)| *l == label).unwrap().1 as u16;
            b[at..at + 2].copy_from_slice(&to.to_le_bytes());
        }
        b
    }

    pub fn song(&self) -> Song {
        Song::from_blob(&self.blob()).expect("the builder's blob is a song")
    }
}

/// hUGE.inc's `dn`: the note with instrument bit 4 above it, then the
/// instrument's low nibble over the effect's high nibble, then its low byte.
pub fn dn(note: u8, instrument: u8, effect: u16) -> [u8; 3] {
    [
        note | ((instrument & 0x10) << 3),
        (instrument << 4) | (effect >> 8) as u8,
        effect as u8,
    ]
}
