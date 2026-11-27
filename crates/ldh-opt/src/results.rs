//! Forwarding's rewrite of a routine's result in place: a value copied
//! from one private frame place to another, where the two never hold
//! different values anyone reads, becomes one place, and the copy goes.
//! Two shapes (06 ▸ Frames: every frame is static, so a place is one
//! address whoever names it):
//!
//! - **Into the caller's destination.** `call f; d = f.ret`: `f`, called
//!   from that one site, writes `d` where it wrote its `ret`
//!   (std.platformer's `step` copying `touch`'s `Hit` into its own).
//! - **Built where it is returned.** A routine's local copied to the place
//!   it returns in at its one `return` is that place throughout (`touch`'s
//!   `var hit`, built across its loop, then `return hit`).
//!
//! Either renames the source as the destination in one routine, `within`.
//! What makes that unobservable:
//!
//! - only `within` names the source, but for the copy (its caller's reads
//!   of `ret` and stores of arguments, inlined copies of its body and a
//!   callee that names it would all see the renamed place differently);
//! - neither `within` nor anything it calls names the destination, but for
//!   the copy, and no routine the hardware layer calls names it, so no
//!   one reads the destination while `within` runs: before, it kept its
//!   old value until the copy, and that value is overwritten unread;
//! - `within` writes the source on every path before it is read or the
//!   routine returns, so no read sees what the last call left there;
//! - `within`'s code runs no other code but its calls and never waits;
//! - between the call and the copy, or after the copy in the `return`
//!   block, no op names either place;
//! - into a caller: `within` is called from that one site; built in place:
//!   `within` has that one `return`, so every return copies.
//!
//! Both places are private ([`Private`]): no pointer reaches either, so
//! the operands that name them are all there is to rename or check. A
//! routine no running code calls (inlining expanded every call, and
//! `drop_uncalled` removes it at the end) names nothing that matters.
//! Every local built in place goes first, since a callee writing a
//! caller's local would keep that local from being built in place.

use std::cell::OnceCell;
use std::collections::HashMap;

use ldh_ir::lir::{Block, Op, Operand, Program, Term, TextPiece};

use crate::live::{self, Calls, Live};
use crate::ops::{self, Effect, Loc, Private};

/// The most rewrites one run makes, each found afresh.
const MOST: usize = 256;

/// The longest text place a `TextCopy` or a stored text names from its
/// address: a count and 128 glyphs.
const TEXT_BYTES: u16 = 129;

/// Each result written in place; whether anything changed.
pub(crate) fn run(p: &mut Program) -> bool {
    let mut changed = false;
    for _ in 0..MOST {
        let Some(r) = find(p) else {
            break;
        };
        apply(p, &r);
        changed = true;
    }
    changed
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Unit {
    Script(usize),
    Routine(usize),
}

/// Where an operand is named: its unit, block and op (`None` for the
/// terminator).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct At {
    unit: Unit,
    block: usize,
    op: Option<usize>,
}

/// One naming of a byte: where, and the place as an absolute operand's
/// (address, width), or `None` for a place no rename reaches (a pointer's
/// bytes, an `Addr`'s destination, a text place).
#[derive(Clone, Copy, Debug)]
struct Site {
    at: At,
    exact: Option<(u16, u16)>,
}

/// A place of fixed bytes: (address, width).
type Place = (u16, u16);

/// In routine `within`, every operand naming `from` names `to`; the copy
/// at `copy` goes.
struct Rename {
    within: usize,
    from: Place,
    to: u16,
    copy: At,
}

fn units(p: &Program) -> impl Iterator<Item = Unit> + use<> {
    (0..p.scripts.len())
        .map(Unit::Script)
        .chain((0..p.routines.len()).map(Unit::Routine))
}

fn blocks(p: &Program, u: Unit) -> &[Block] {
    match u {
        Unit::Script(s) => &p.scripts[s].blocks,
        Unit::Routine(r) => &p.routines[r].blocks,
    }
}

fn blocks_mut(p: &mut Program, u: Unit) -> &mut [Block] {
    match u {
        Unit::Script(s) => &mut p.scripts[s].blocks,
        Unit::Routine(r) => &mut p.routines[r].blocks,
    }
}

/// Every byte's namings, over the whole program.
struct Names(HashMap<u16, Vec<Site>>);

impl Names {
    /// Only private bytes: the places a rename joins are private.
    fn of(p: &Program, private: &Private) -> Names {
        let mut names = Names(HashMap::new());
        for u in units(p) {
            for (bi, b) in blocks(p, u).iter().enumerate() {
                for (i, op) in b.ops.iter().enumerate() {
                    names.op(op, at(u, bi, Some(i)), private);
                }
                for o in ops::term_reads(&b.term) {
                    names.operand(o, at(u, bi, None), private);
                }
            }
        }
        names
    }

    fn add(&mut self, (from, bytes): Place, site: Site, private: &Private) {
        for a in from..from.saturating_add(bytes) {
            if private.contains(a) {
                self.0.entry(a).or_default().push(site);
            }
        }
    }

    fn fixed(&mut self, place: Place, at: At, private: &Private) {
        self.add(place, Site { at, exact: None }, private);
    }

    fn operand(&mut self, o: &Operand, at: At, private: &Private) {
        match o {
            Operand::Abs { address, .. } => {
                let place = (*address, ops::width(o));
                let site = Site {
                    at,
                    exact: Some(place),
                };
                self.add(place, site, private);
            }
            Operand::Ind { ptr, .. } => self.fixed((*ptr, 2), at, private),
            _ => {}
        }
    }

    /// The op's operands as [`ops::all_mut`] visits them, which [`apply`]
    /// renames, and the places it names by a bare address, which it cannot.
    fn op(&mut self, op: &Op, at: At, private: &Private) {
        if let Op::Spawn { .. } = op {
            // Its arguments are operands only as the spawn runs them.
            let mut op = op.clone();
            ops::all_mut(&mut op, &mut |o| self.operand(o, at, private));
        } else {
            for o in ops::reads(op) {
                self.operand(o, at, private);
            }
            for o in ops::writes(op) {
                if !matches!(
                    op,
                    Op::Addr { .. } | Op::AddrData { .. } | Op::TableAddr { .. }
                ) {
                    self.operand(&o, at, private);
                }
            }
        }
        match op {
            Op::Addr { dst, of } => {
                self.fixed((*dst, 2), at, private);
                self.operand(of, at, private);
            }
            Op::AddrData { dst, .. } | Op::TableAddr { dst, .. } => {
                self.fixed((*dst, 2), at, private)
            }
            Op::TextCopy { dst, src } => {
                self.fixed((*dst, TEXT_BYTES), at, private);
                self.fixed((*src, TEXT_BYTES), at, private);
            }
            Op::Text { pieces, .. } | Op::TextWaitFormat { pieces, .. } => {
                for piece in pieces {
                    if let TextPiece::Stored { address } = piece {
                        self.fixed((*address, TEXT_BYTES), at, private);
                    }
                }
            }
            Op::ForSnap { at: a, .. } | Op::ForPark { at: a, .. } | Op::ForResume { at: a, .. } => {
                self.fixed((*a, 2), at, private)
            }
            _ => {}
        }
    }

    /// Every naming of a byte of `place`.
    fn of_place(&self, (from, bytes): Place) -> impl Iterator<Item = &Site> {
        (from..from.saturating_add(bytes)).flat_map(|a| self.0.get(&a).into_iter().flatten())
    }
}

fn at(unit: Unit, block: usize, op: Option<usize>) -> At {
    At { unit, block, op }
}

/// Which routines each routine calls, and how often code that runs calls
/// each (the hardware layer's calls counted as one site).
struct Graph {
    callees: Vec<Vec<usize>>,
    sites: Vec<usize>,
    /// The routines the hardware layer calls, and theirs.
    hardware: Vec<usize>,
    /// By routine: whether it can run ([`Graph::runs`]).
    live: Vec<bool>,
}

impl Graph {
    fn of(p: &Program) -> Graph {
        let n = p.routines.len();
        let callees = (0..n)
            .map(|r| called(&p.routines[r].blocks).collect())
            .collect();
        let mut g = Graph {
            callees,
            sites: vec![0; n],
            hardware: Vec::new(),
            live: vec![false; n],
        };
        let roots = crate::inline::hardware_routines(p);
        g.hardware = g.closure(&roots);
        let from_scripts: Vec<usize> = p.scripts.iter().flat_map(|s| called(&s.blocks)).collect();
        for r in g
            .closure(&from_scripts)
            .into_iter()
            .chain(g.hardware.clone())
        {
            g.live[r] = true;
        }
        for u in units(p) {
            if !g.runs(u) {
                continue;
            }
            for c in called(blocks(p, u)) {
                if let Some(s) = g.sites.get_mut(c) {
                    *s += 1;
                }
            }
        }
        for &r in &roots {
            if let Some(s) = g.sites.get_mut(r) {
                *s += 1;
            }
        }
        g
    }

    /// Whether the unit's code can run: a script, or a routine some code
    /// that runs calls, or the hardware layer does. A routine every call
    /// of which inlining expanded is dropped later; what it names is moot.
    fn runs(&self, u: Unit) -> bool {
        match u {
            Unit::Script(_) => true,
            Unit::Routine(r) => self.live.get(r).copied().unwrap_or(false),
        }
    }

    /// `roots` and every routine they call, at any depth.
    fn closure(&self, roots: &[usize]) -> Vec<usize> {
        let mut seen = vec![false; self.callees.len()];
        let mut work = roots.to_vec();
        let mut out = Vec::new();
        while let Some(r) = work.pop() {
            if r < seen.len() && !seen[r] {
                seen[r] = true;
                out.push(r);
                work.extend(self.callees[r].iter().copied());
            }
        }
        out
    }
}

fn called(blocks: &[Block]) -> impl Iterator<Item = usize> + '_ {
    blocks
        .iter()
        .flat_map(|b| &b.ops)
        .filter_map(|op| match op {
            Op::Call { routine, .. } => Some(*routine),
            _ => None,
        })
}

/// What one search reads of the program.
struct Ctx<'a> {
    p: &'a Program,
    private: Private,
    graph: Graph,
    /// Built when a candidate first passes the cheaper tests.
    names: OnceCell<Names>,
    calls: OnceCell<Calls>,
}

fn find(p: &Program) -> Option<Rename> {
    let cx = Ctx {
        p,
        private: Private::of(p),
        graph: Graph::of(p),
        names: OnceCell::new(),
        calls: OnceCell::new(),
    };
    // A local built in place first: it moves the caller's destination to
    // the place the caller returns in, which a callee's result can then
    // take; the other order would leave the callee naming the local.
    for shape in [Shape::InPlace, Shape::IntoCaller] {
        for u in units(p) {
            for (bi, b) in blocks(p, u).iter().enumerate() {
                for (i, op) in b.ops.iter().enumerate() {
                    if let Op::Copy { dst, src } = op
                        && let Some(r) = cx.candidate(shape, at(u, bi, Some(i)), dst, src)
                    {
                        return Some(r);
                    }
                }
            }
        }
    }
    None
}

/// The module head's two shapes.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Shape {
    /// Built where it is returned.
    InPlace,
    /// Into the caller's destination.
    IntoCaller,
}

impl Ctx<'_> {
    fn names(&self) -> &Names {
        self.names.get_or_init(|| Names::of(self.p, &self.private))
    }

    fn calls(&self) -> &Calls {
        self.calls.get_or_init(|| Calls::of(self.p, &self.private))
    }

    /// The routine whose private frame holds every byte of `place`.
    fn owner(&self, (from, bytes): Place) -> Option<usize> {
        let end = u32::from(from) + u32::from(bytes);
        (0..self.p.routines.len()).find(|&r| {
            self.private.frame(r).is_some_and(|f| {
                from >= f.address && end <= u32::from(f.address) + u32::from(f.bytes)
            })
        })
    }

    fn candidate(&self, shape: Shape, copy: At, dst: &Operand, src: &Operand) -> Option<Rename> {
        let (Operand::Abs { address: s, .. }, Operand::Abs { address: d, .. }) = (src, dst) else {
            return None;
        };
        let (from, to) = ((*s, ops::width(src)), (*d, ops::width(dst)));
        if from.1 != to.1 || ops::overlap(src, dst) {
            return None;
        }
        let source = self.owner(from)?;
        self.owner(to)?;
        let ops_of = &blocks(self.p, copy.unit)[copy.block].ops;
        let i = copy.op?;
        let in_place = copy.unit == Unit::Routine(source);
        if in_place != (shape == Shape::InPlace) {
            return None;
        }
        let within = if in_place {
            let rb = &self.p.routines[source].blocks;
            let returns: Vec<usize> = (0..rb.len())
                .filter(|&b| matches!(rb[b].term, Term::Return))
                .collect();
            if returns != [copy.block] || !self.quiet(&ops_of[i + 1..], from, to) {
                return None;
            }
            source
        } else {
            // The call just before.
            let c = ops_of[..i]
                .iter()
                .rposition(|op| matches!(op, Op::Call { .. }))?;
            // The one site must be this one: a routine no running code
            // calls is not counted among the sites.
            if !matches!(ops_of[c], Op::Call { routine, .. } if routine == source)
                || !self.graph.runs(copy.unit)
                || !self.quiet(&ops_of[c + 1..i], from, to)
                || self.graph.sites.get(source) != Some(&1)
            {
                return None;
            }
            source
        };
        self.sound(within, from, to, copy).then_some(Rename {
            within,
            from,
            to: to.0,
            copy,
        })
    }

    /// Whether `ops` run no other code and name neither place.
    fn quiet(&self, ops: &[Op], a: Place, b: Place) -> bool {
        ops.iter().all(|op| {
            if ops::effect(op) == Effect::Barrier {
                return false;
            }
            let mut names = Names(HashMap::new());
            names.op(op, at(Unit::Script(0), 0, None), &self.private);
            names.of_place(a).next().is_none() && names.of_place(b).next().is_none()
        })
    }

    /// The conditions of the module's head, but the shape's own.
    fn sound(&self, within: usize, from: Place, to: Place, copy: At) -> bool {
        let reached = self.graph.closure(&[within]);
        let only_within = self.names().of_place(from).all(|site| {
            site.at == copy
                || !self.graph.runs(site.at.unit)
                || (site.at.unit == Unit::Routine(within) && site.exact == Some(from))
        });
        let unnamed = self.names().of_place(to).all(|site| {
            site.at == copy
                || !matches!(site.at.unit, Unit::Routine(r)
                    if reached.contains(&r) || self.graph.hardware.contains(&r))
        });
        only_within
            && unnamed
            && reached.iter().all(|&r| plain(&self.p.routines[r].blocks))
            && self.written_first(within, from)
    }

    /// Whether `within` writes `place` on every path before reading it or
    /// returning.
    fn written_first(&self, within: usize, (from, bytes): Place) -> bool {
        let locs: Live = (from..from + bytes).map(Loc::Mem).collect();
        let r = &self.p.routines[within];
        let entry = live::live_at(&r.blocks, r.entry, &locs, &self.private, self.calls());
        locs.iter().all(|l| !entry.contains(l))
    }
}

/// Whether the code runs no other code than its calls and never waits.
fn plain(blocks: &[Block]) -> bool {
    blocks.iter().all(|b| {
        matches!(b.term, Term::Goto(_) | Term::If { .. } | Term::Return)
            && b.ops
                .iter()
                .all(|op| matches!(op, Op::Call { .. }) || ops::effect(op) != Effect::Barrier)
    })
}

fn apply(p: &mut Program, r: &Rename) {
    let (from, bytes) = r.from;
    for b in blocks_mut(p, Unit::Routine(r.within)) {
        let mut rename = |o: &mut Operand| {
            if let Operand::Abs { address, .. } = o
                && *address == from
                && ops::width(o) == bytes
            {
                *o = Operand::Abs {
                    address: r.to,
                    ty: o.ty(),
                };
            }
        };
        for op in &mut b.ops {
            ops::all_mut(op, &mut rename);
        }
        ops::term_all_mut(&mut b.term, &mut rename);
    }
    if let Some(i) = r.copy.op {
        blocks_mut(p, r.copy.unit)[r.copy.block].ops.remove(i);
    }
}
