//! Background tile animation as both executors run it (04 §7 ▸ Background
//! tile animation, Revision 5, 6, 7; 06 ▸ Memory layout ▸ Tile animation,
//! Revision 1771): the one reading the interpreter and the lowering share,
//! so a declaration's offset, the tick each frame lands on and the writes
//! a step makes cannot drift between them.
//!
//! - **Which declarations a scene runs**: those whose frames are kinds of
//!   its map's tileset, in source order ([`declarations`]). Their offsets
//!   come from one rule, numbering them by rate, smallest first, source
//!   order breaking ties ([`offsets`]).
//! - **A scene's tick 0** writes each base's frame 0 ([`Runner::reset`]);
//!   **declaration k steps** in every tick s >= 1 with (s + o_k) mod N_k =
//!   0, to frame ⌊(s + o_k) / N_k⌋ mod n ([`Runner::step`]). The runner
//!   keeps the ticks to the next step and the frame as two bytes a
//!   declaration rather than s, which would wrap on the cartridge; they
//!   are the same schedule.
//! - **A step's writes** are one per base whose frame is another kind than
//!   the frame before, declarations in source order and a declaration's
//!   bases in list order; a reset writes every base.

use crate::ast::{AssetData, AssetId, Program};

/// One `animtiles` declaration of a tileset as a scene runs it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Decl {
    /// The declaration's own asset.
    pub asset: AssetId,
    /// The tileset its frames are kinds of.
    pub tileset: AssetId,
    /// `every N`, 1 to 255 (D-COUNT-RANGE).
    pub every: u8,
    /// The offset (04 §7 ▸ Rate and offset): the first step is at tick
    /// `every - offset`.
    pub offset: u8,
    /// Each base's frames, as kinds of the tileset, a list's first the
    /// base; every list as long as the first.
    pub lists: Vec<Vec<u16>>,
}

impl Decl {
    /// The frames each list holds.
    pub fn frames(&self) -> usize {
        self.lists.first().map_or(0, Vec::len)
    }
}

/// One write of a tick: base kind `base` of `tileset` (the kind a map
/// places) takes the pixels of kind `frame`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FrameWrite {
    pub tileset: AssetId,
    pub base: u16,
    pub frame: u16,
}

/// The declarations of tileset `tileset`, in source order, each with its
/// offset. A declaration that is no `animtiles`, or has no frame, is not
/// one.
pub fn declarations(program: &Program, tileset: AssetId) -> Vec<Decl> {
    let mut order: Vec<usize> = (0..program.assets.len()).collect();
    order.sort_by_key(|&i| {
        (
            program.assets[i].origin.file,
            program.assets[i].origin.span.start,
        )
    });
    let mut decls: Vec<Decl> = Vec::new();
    for i in order {
        let AssetData::AnimTiles(t) = &program.assets[i].data else {
            continue;
        };
        if t.tileset != tileset || t.lists.is_empty() || t.lists.iter().any(Vec::is_empty) {
            continue;
        }
        decls.push(Decl {
            asset: AssetId(i as u32),
            tileset,
            every: t.every.clamp(1, 255) as u8,
            offset: 0,
            lists: t.lists.clone(),
        });
    }
    let rates: Vec<u8> = decls.iter().map(|d| d.every).collect();
    for (d, o) in decls.iter_mut().zip(offsets(&rates)) {
        d.offset = o;
    }
    decls
}

/// Each declaration's offset, `rates` its rates in source order (04 §7 ▸
/// Rate and offset): declarations numbered k = 0, 1, … by rate, smallest
/// first, source order breaking ties; o_0 = 0, and o_k the smallest o in 0
/// … N_k - 1 with o ≢ o_j (mod gcd(N_j, N_k)) for every j < k, or, where
/// no o satisfies them all, the smallest that fails the fewest.
pub fn offsets(rates: &[u8]) -> Vec<u8> {
    let mut order: Vec<usize> = (0..rates.len()).collect();
    order.sort_by_key(|&i| (rates[i], i));
    let mut out = vec![0u8; rates.len()];
    for (k, &i) in order.iter().enumerate() {
        let n = u32::from(rates[i]);
        let fails = |o: u32| {
            order[..k]
                .iter()
                .filter(|&&j| {
                    let g = gcd(u32::from(rates[j]), n);
                    o % g == u32::from(out[j]) % g
                })
                .count()
        };
        let mut best = (usize::MAX, 0u32);
        for o in 0..n.max(1) {
            let f = fails(o);
            if f < best.0 {
                best = (f, o);
                if f == 0 {
                    break;
                }
            }
        }
        out[i] = best.1 as u8;
    }
    out
}

fn gcd(a: u32, b: u32) -> u32 {
    if b == 0 { a.max(1) } else { gcd(b, a % b) }
}

/// A scene's animation: its declarations and, for each, the ticks to its
/// next step and the frame it shows (what the cartridge keeps in two
/// bytes a declaration).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Runner {
    decls: Vec<Decl>,
    state: Vec<(u8, u8)>,
}

impl Runner {
    pub fn new(decls: Vec<Decl>) -> Runner {
        let state = vec![(0, 0); decls.len()];
        Runner { decls, state }
    }

    pub fn is_empty(&self) -> bool {
        self.decls.is_empty()
    }

    pub fn decls(&self) -> &[Decl] {
        &self.decls
    }

    /// The scene's tick 0: every base's frame 0 written, each declaration
    /// timed to its first step.
    pub fn reset(&mut self) -> Vec<FrameWrite> {
        let mut out = Vec::new();
        for (d, s) in self.decls.iter().zip(&mut self.state) {
            *s = (d.every - d.offset, 0);
            for list in &d.lists {
                out.push(FrameWrite {
                    tileset: d.tileset,
                    base: list[0],
                    frame: list[0],
                });
            }
        }
        out
    }

    /// One tick s >= 1: each declaration that steps in it, its bases whose
    /// frame changes written.
    pub fn step(&mut self) -> Vec<FrameWrite> {
        let mut out = Vec::new();
        for (d, s) in self.decls.iter().zip(&mut self.state) {
            s.0 = s.0.saturating_sub(1);
            if s.0 != 0 {
                continue;
            }
            let n = d.frames();
            let before = usize::from(s.1);
            let now = (before + 1) % n;
            *s = (d.every, now as u8);
            for list in &d.lists {
                if list[now] != list[before] {
                    out.push(FrameWrite {
                        tileset: d.tileset,
                        base: list[0],
                        frame: list[now],
                    });
                }
            }
        }
        out
    }
}
