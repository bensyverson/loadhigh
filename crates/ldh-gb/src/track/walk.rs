//! The tracker over a section as the forward instance of the solver
//! (sm83 dataflow.rs; leaf g1BPEM). A region runs from a label (or the
//! section's line) to the next; within it the walk is the straight line
//! track.rs describes, a relative jump's landing forgetting what only the
//! way past the jump knew. A region's input is the meet of what every
//! jump naming its label, and the region before falling into it, sent,
//! or nothing known where its label is entered from somewhere unseen.
//!
//! With Switches::loops a label a later jump names meets too: a loop's
//! head (a for over a pool, a lowering's loop) or a join the lowering
//! placed before the block that jumps to it (the block order's back edge,
//! no loop). The solver visits regions in reverse postorder until no
//! input changes, and the walk that emits runs each region from its
//! input at that fixpoint, so every rewrite rests on facts that hold on
//! every way round.
//!
//! A fact minted inside a loop is not taken round it: value numbers are
//! the region's own (track.rs ▸ State), so a number the body mints is
//! held by no way in from outside the loop, and the meet keeps only
//! what every way in holds identically. Each way in from outside
//! is reached first by a path that does not pass the minting point, so at
//! the fixpoint a region's input holds no number its own walk mints, and
//! a number in any input stands for one instance of its value.

use std::cell::RefCell;
use std::collections::HashMap;

use super::{A, R8, State, Switches, a1_at, a1_shortcut, bracket, hold, ind, meet, reg, region};
use crate::sm83::{
    Analysis, Code, Direction, Insn, Item, Kind, Liveness, Mnemonic, Operand, Solution, ends_line,
    kind, live, order, solve,
};

/// Where `A` and the flags are live, as the tracker asks.
enum Look<'a> {
    /// The look-ahead through the items, as before the solver.
    Ahead(&'a [Item]),
    Flow(Liveness<'a>),
}

impl Look<'_> {
    /// Whether `A` (`a`) or the flags are live before item `i`.
    fn live(&self, i: usize, a: bool) -> bool {
        match self {
            Look::Ahead(items) => live(&items[i.min(items.len())..], a),
            Look::Flow(l) => l.live(i, a),
        }
    }
}

/// A label's region of items.
struct Region {
    start: usize,
    end: usize,
    /// Whether something unseen may enter it, so it starts from nothing:
    /// the section's line, a label named elsewhere, local, exported or in
    /// a relative jump's reach, and without loops one a later jump names.
    open: bool,
}

struct Section<'a> {
    code: &'a Code,
    look: Look<'a>,
    sw: Switches,
    regions: Vec<Region>,
    /// The region each label's item starts.
    region_of: HashMap<usize, usize>,
    /// Each region's successors, for the visiting order (`successors`).
    succs: Vec<Vec<usize>>,
    /// Whether some region of the section may jump or fall into it.
    seen: Vec<bool>,
    /// Items where a relative jump lands.
    landings: Vec<bool>,
    /// Relative jumps' reaches (Code::reaches).
    reaches: Vec<Option<(usize, usize, usize)>>,
}

impl<'a> Section<'a> {
    fn new(code: &'a Code, sw: Switches) -> Section<'a> {
        let look = if sw.live_flow {
            Look::Flow(Liveness::of(code))
        } else {
            Look::Ahead(&code.items)
        };
        let mut landings = vec![false; code.items.len() + 1];
        let mut regions: Vec<Region> = Vec::new();
        let mut region_of = HashMap::new();
        for b in &code.blocks {
            if b.landing {
                landings[b.start] = true;
            }
            if regions.is_empty() || b.label.is_some() {
                if let Some(last) = regions.last_mut() {
                    last.end = b.start;
                }
                let open = match b.label.as_deref() {
                    _ if regions.is_empty() => true,
                    Some(_) => {
                        region_of.insert(b.start, regions.len());
                        let e = &b.entry;
                        e.named || e.tainted || e.odd || (e.back && !sw.loops)
                    }
                    None => true,
                };
                regions.push(Region {
                    start: b.start,
                    end: b.end,
                    open,
                });
            } else if let Some(last) = regions.last_mut() {
                last.end = b.end;
            }
        }
        if let Some(last) = regions.last_mut() {
            last.end = code.items.len();
        }
        let mut sec = Section {
            code,
            look,
            sw,
            regions,
            region_of,
            succs: Vec::new(),
            seen: Vec::new(),
            landings,
            reaches: code.reaches(),
        };
        sec.succs = successors(&sec);
        sec.seen = vec![false; sec.regions.len()];
        for s in sec.succs.iter().flatten() {
            sec.seen[*s] = true;
        }
        sec
    }

    /// The region the `jp` or `jr` at item `i` names, if one of this
    /// section's labels starts it.
    fn target(&self, i: usize) -> Option<usize> {
        self.code
            .target(i)
            .and_then(|l| self.region_of.get(&l).copied())
    }

    /// The region's numbering base.
    fn base(&self, r: usize) -> u64 {
        self.regions[r].start as u64 * super::STRIDE
    }

    fn boundary(&self, r: usize) -> State {
        State::boundary(self.base(r), self.sw)
    }

    /// Whether items `i..i + n` may be replaced by others of another size:
    /// no relative jump's reach crosses them unless it lies wholly inside,
    /// jump and all. A section with a relative jump whose landing is not
    /// placed changes nothing's size.
    fn may_change(&self, i: usize, n: usize) -> bool {
        let (lo, hi) = (i, i + n);
        self.reaches.iter().all(|reach| match reach {
            Some((j, a, b)) => {
                let crosses = *a < hi && lo < *b;
                !crosses || (lo <= *j && *j < hi && lo <= *a && *b <= hi)
            }
            None => false,
        })
    }

    /// Whether every relative jump landing at item `hi` is among items
    /// `lo..hi`.
    fn lands_only_from(&self, lo: usize, hi: usize) -> bool {
        self.reaches.iter().all(|reach| match reach {
            Some((j, a, b)) => !(*a == j + 1 && *b == hi) || (lo <= *j && *j < hi),
            None => false,
        })
    }

    /// Walks region `r` from `s`, pushing what it emits to `out` and
    /// sending the state at each jump to a label of the section, and at
    /// the end the state that falls into the next region. Returns whether
    /// the region falls into the next.
    fn walk(
        &self,
        r: usize,
        mut s: State,
        out: &mut Vec<Item>,
        send: &mut dyn FnMut(usize, State),
    ) -> bool {
        let region = &self.regions[r];
        let items = &self.code.items;
        let live = |i: usize, a: bool| self.look.live(i, a);
        let mut falls = false;
        let mut i = region.start;
        // A landing every jump to which was inside what a rewrite just
        // consumed: the pointer prologue's own `jr nc, @+3`, whose state
        // the rewrite has accounted for.
        let mut handled = None;
        while i < region.end {
            let item = &items[i];
            if i > region.start && self.landings[i] && handled != Some(i) {
                s.reset();
            }
            let insn = match kind(item) {
                Kind::Label(_) => {
                    out.push(item.clone());
                    // The section's own line starts it; nothing falls into it.
                    falls = i > 0;
                    i += 1;
                    continue;
                }
                Kind::Quiet => {
                    out.push(item.clone());
                    i += 1;
                    continue;
                }
                Kind::Insn(insn) => insn,
                // Code this does not model: kept, and nothing known after it.
                Kind::Other => {
                    out.push(item.clone());
                    falls = true;
                    s.reset();
                    i += 1;
                    continue;
                }
            };
            let here = &items[i..region.end];
            if self.sw.hold_de
                && let Some(n) = hold::rewrite(
                    &mut s,
                    here,
                    out,
                    |n| self.may_change(i, n),
                    |n, a| live(i + n, a),
                    |n, regs| region::dead(self.code, i + n, regs),
                )
            {
                if self.lands_only_from(i, i + n) {
                    handled = Some(i + n);
                }
                falls = true;
                i += n;
                continue;
            }
            if let Some(n) = ind::rewrite(
                &mut s,
                here,
                out,
                |n| self.may_change(i, n),
                |n, a| live(i + n, a),
            ) {
                if self.lands_only_from(i, i + n) {
                    handled = Some(i + n);
                }
                falls = true;
                i += n;
                continue;
            }
            if let Some(k) = a1_at(here)
                && self.may_change(i, 4)
                && let Some(rep) = a1_shortcut(&s, k, |a| live(i + 4, a))
            {
                for r in rep {
                    s.step(&r);
                    out.push(Item::Insn(r));
                }
                falls = true;
                i += 4;
                continue;
            }
            if self.may_change(i, 1) && self.drops(&mut s, insn, out) {
                falls = true;
                i += 1;
                continue;
            }
            out.push(item.clone());
            if let Some(t) = self.target(i) {
                send(t, s.clone());
            }
            falls = !ends_line(insn);
            s.step(insn);
            i += 1;
        }
        debug_assert!(
            s.next < (region.start as u64 + 1) * super::STRIDE,
            "region at {} minted past its numbers",
            region.start
        );
        if falls && r + 1 < self.regions.len() {
            send(r + 1, s);
        }
        falls
    }

    /// A load of `A` from a byte a register holds, or a store of a
    /// register to a byte that holds it: emits what stands for it (or
    /// nothing) and returns true.
    fn drops(&self, s: &mut State, insn: &Insn, out: &mut Vec<Item>) -> bool {
        match (insn.op, insn.x.as_ref(), insn.y.as_ref()) {
            (Mnemonic::Ld | Mnemonic::Ldh, Some(Operand::R8(R8::A)), Some(src)) if bracket(src) => {
                if let Some(v) = s.place(src).and_then(|p| s.known(&p)) {
                    if s.r[A] == v {
                        return true;
                    }
                    if let Some(r) = (1..R8::ALL.len()).find(|r| s.r[*r] == v) {
                        out.push(Item::Insn(Insn::ld_r(R8::A, R8::ALL[r])));
                        s.r[A] = v;
                        return true;
                    }
                }
                false
            }
            (Mnemonic::Ld | Mnemonic::Ldh, Some(dst), Some(src)) if bracket(dst) => {
                matches!((reg(src), s.place(dst)), (Some(q), Some(p)) if s.known(&p) == Some(s.r[q]))
            }
            // A copy bytes.rs planted where the register already holds the
            // byte: a reload it served, planted for the next one.
            (Mnemonic::Ld, Some(Operand::R8(d @ (R8::B | R8::C))), Some(Operand::R8(R8::A)))
                if self.sw.hold_bytes =>
            {
                s.r[*d as usize] == s.r[A]
            }
            _ => false,
        }
    }
}

impl Analysis for Section<'_> {
    type Fact = State;

    fn join(&self, r: usize, from: &[State]) -> Option<State> {
        if !self.sw.meet || self.regions[r].open {
            return Some(self.boundary(r));
        }
        if from.is_empty() {
            // A label no way in seen reaches starts from nothing, as
            // before; one only the section's regions reach waits for
            // them, so a fact one of them has not yet sent never stands in
            // for it.
            return (!self.seen[r]).then(|| self.boundary(r));
        }
        Some(State::meet(from, self.base(r), self.sw.relations))
    }

    fn transfer(&self, r: usize, input: &State, send: &mut dyn FnMut(usize, State)) {
        let mut scratch = Vec::new();
        self.walk(r, input.clone(), &mut scratch, send);
    }
}

/// The section's items with the rewrites made. `all` counts the words of
/// all the code, where a label may be named.
pub(super) fn rewrite(section: &[Item], all: &HashMap<&str, usize>, sw: Switches) -> Vec<Item> {
    let code = Code::build(section.to_vec(), all);
    if code.declines() {
        return code.items;
    }
    let mut sec = Section::new(&code, sw);
    let n = sec.regions.len();
    // Without loops every way in a meet sees comes from an earlier line,
    // so in text order the first sweep settles, as the single pass before
    // the solver did.
    let text: Vec<usize> = (0..n).collect();
    let solved = if sw.loops {
        // Depth-first from every region something unseen may enter (the
        // section's line has no successor of its own).
        let entries: Vec<usize> = (0..n)
            .filter(|r| sec.regions[*r].open || !sec.seen[*r])
            .collect();
        let ord = order(&sec.succs, &entries, Direction::Forward);
        solve(&sec, &ord).or_else(|_| {
            fell_back(&code);
            sec = Section::new(&code, Switches { loops: false, ..sw });
            solve(&sec, &text)
        })
    } else {
        solve(&sec, &text)
    };
    // Were even that not to settle, every label forgets.
    let sol = solved.unwrap_or_else(|_| Solution {
        input: vec![None; n],
        from: vec![Vec::new(); n],
    });
    let census = meet::census_meet().is_some();
    let mut out = Vec::with_capacity(code.items.len());
    let mut falls = false;
    for r in 0..n {
        // A region nothing reached is dead code, or entered from unseen.
        let input = sol.input[r].clone().unwrap_or_else(|| sec.boundary(r));
        let start = sec.regions[r].start;
        if census
            && start > 0
            && let Kind::Label(name) = kind(&code.items[start])
        {
            let preds = &sol.from[r];
            let join = code
                .block_at(start)
                .map(|b| b.entry.clone())
                .unwrap_or_default();
            let meets = !sec.regions[r].open;
            let met = (meets && !preds.is_empty())
                .then(|| State::meet(preds, sec.base(r), sec.sw.relations));
            meet::record(meet::census_row(
                &code.items,
                start,
                name,
                &join,
                falls,
                preds,
                met.as_ref(),
            ));
        }
        falls = sec.walk(r, input, &mut out, &mut |_, _| {});
    }
    out
}

thread_local! {
    static FALLBACKS: RefCell<Option<Vec<String>>> = const { RefCell::new(None) };
}

/// Notes, for [`fallbacks`], that `code`'s section found no fixpoint with
/// loops on and was solved without them.
fn fell_back(code: &Code) {
    FALLBACKS.with(|f| {
        if let Some(v) = f.borrow_mut().as_mut() {
            v.push(
                code.items
                    .first()
                    .map(|i| i.to_string())
                    .unwrap_or_default(),
            );
        }
    });
}

/// Runs `f`, returning with its result the header of every section on
/// this thread that found no fixpoint with loops on (Switches::loops) and
/// fell back to the tracker without them.
pub fn fallbacks<R>(f: impl FnOnce() -> R) -> (R, Vec<String>) {
    let before = FALLBACKS.with(|c| c.replace(Some(Vec::new())));
    let r = f();
    let got = FALLBACKS.with(|c| c.replace(before)).unwrap_or_default();
    (r, got)
}

/// Whether the region of items `start..end` may fall into the next, as
/// `walk` finds: its last item that emits code is no unconditional jump
/// or return, nor the section's own line.
fn falls_through(items: &[Item], start: usize, end: usize) -> bool {
    (start..end)
        .rev()
        .find_map(|i| match kind(&items[i]) {
            Kind::Quiet => None,
            Kind::Insn(insn) => Some(!ends_line(insn)),
            Kind::Label(_) => Some(i > 0),
            Kind::Other => Some(true),
        })
        .unwrap_or(true)
}

/// Each region's successors, for the visiting order: the regions its
/// jumps name and the next, when it may fall into it. An edge to the next
/// region after a `jp` or `ret` would let depth-first search reach a
/// region before its real predecessors, so the order would not be
/// reverse postorder.
fn successors(sec: &Section<'_>) -> Vec<Vec<usize>> {
    let items = &sec.code.items;
    sec.regions
        .iter()
        .enumerate()
        .map(|(r, region)| {
            let mut s: Vec<usize> = (region.start..region.end)
                .filter_map(|i| sec.target(i))
                .collect();
            if r + 1 < sec.regions.len() && falls_through(items, region.start, region.end) {
                s.push(r + 1);
            }
            s
        })
        .collect()
}
