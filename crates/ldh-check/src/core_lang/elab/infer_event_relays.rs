//! The relays among event payloads (04:30; design part 12 ▸ Inference that
//! stays, Revision 18), read from the program before the inference runs:
//! what each `emit` in a handler reads of the handler's binders.
//!
//! A plain relay, `on A(a) { emit B(a) }`, passes its binder through, so B
//! takes A's type. Plain relays that close a cycle make the cycle's values
//! one type with no `emit` in it to type them: each relay's binder types
//! the next relay's `emit`, around and back, so "the earliest `emit` that
//! passes a typed value" names the cycle itself. Typed by replacing each
//! relay's record in turn, a cycle fed from outside by two types (or by
//! literals of two sizes) rotated them forever (review rv50 F5). So the
//! values a cycle of plain relays joins are one class: its relays type
//! nothing, and the class takes the earliest typed `emit` into any of its
//! values from outside it, or, with none, the smallest type holding every
//! literal passed to any of them. That is a fixed point of 04:30's rule,
//! and the one Revision 40's note allows: every relay in the cycle carries
//! the class's type, and a disagreeing typed `emit` is the D-EMIT-MISMATCH,
//! at itself, the later one.
//!
//! A relay that builds a value from its own binder, `on A(a) { emit
//! A([a, a]) }`, has no fixed point (rulings ▸ Sixty-fifth round 2): its
//! value holds the binder's type strictly inside it, and plain relays carry
//! it back into that binder. That is seen at the `emit`, whatever the
//! source order and however many `emit`s the program holds (review rv50 F1,
//! F3), and the event is D-ANNOTATION-NEEDED (infer_events_untyped.rs).

use std::collections::{HashMap, HashSet, VecDeque};

use ldh_ir::ast::Type;

use super::super::resolve::{Res, Slot};
use super::super::stmt::{Block, ItemBody, Program, StmtKind};
use super::super::tree::{Expr, ExprKind};
use super::Names;
use super::if_expr::default_scalar;
use super::infer_event_types::{EventTypes, LITERAL_RANK, Rank};
use super::walk::{Seen, exprs, walk};

/// What one value of an `emit` in a handler reads of the handler's
/// binders.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub(super) enum Reads {
    /// None of them.
    #[default]
    Free,
    /// One or more, inside a larger value.
    Binder,
    /// The binder at this position, as the whole value or kept in its type
    /// by operations with literals (`a + 0`): a plain relay.
    Bare(usize),
}

/// An `emit` in a handler that binds an event.
pub(super) struct Site {
    pub bound: String,
    pub args: Vec<Reads>,
}

/// A payload value: an event and a position.
type Pos = (String, usize);

/// The program's relays, and the classes its cycles of plain relays make.
#[derive(Default)]
pub(super) struct Relays {
    /// By `emit`, those in a handler that binds an event.
    pub sites: HashMap<Rank, Site>,
    /// Per event, the event each `emit` of it relays from: the event its
    /// handler binds, when the `emit` reads a binder of it; None for any
    /// other `emit` (infer_events_untyped.rs).
    pub emitted_in: HashMap<String, Vec<Option<String>>>,
    /// The plain relays, by the value they pass on.
    next: HashMap<Pos, Vec<Pos>>,
    /// Per event, each position in a class and its class.
    classes: HashMap<String, Vec<(usize, usize)>>,
    members: Vec<Vec<Pos>>,
    /// Per class, its type so far and the `emit` that gave it
    /// (`LITERAL_RANK` for its literals).
    pooled: Vec<Option<(Rank, Type)>>,
}

impl Relays {
    /// Reads `core`'s `emit`s, resolving names through `names`.
    pub(super) fn of(core: &Program<'_>, names: &Names) -> Relays {
        let mut r = Relays::default();
        for (fi, items) in core.files.iter().enumerate() {
            let file = fi as u32;
            for item in items {
                match &item.body {
                    ItemBody::Callable { body: Some(b), .. } | ItemBody::Test { script: b, .. } => {
                        r.body(file, b, None, names);
                    }
                    ItemBody::Owner {
                        handlers, script, ..
                    } => {
                        for h in handlers {
                            let Some(b) = &h.body else { continue };
                            let bound = super::infer_events::bound_event(h).map(|e| {
                                let slots: Vec<Option<Slot>> = h
                                    .trigger
                                    .into_iter()
                                    .flat_map(|t| t.words().skip(2))
                                    .map(|w| {
                                        let (s, t) = (w.token.start as u32, w.token.end() as u32);
                                        names.binders.get(&(file, s, t)).copied()
                                    })
                                    .collect();
                                (e, slots)
                            });
                            r.body(file, b, bound, names);
                        }
                        r.body(file, script, None, names);
                    }
                    _ => {}
                }
            }
        }
        r.classify();
        r
    }

    /// Notes the `emit`s of block `b`, in a handler binding `bound` (its
    /// event and its binders' slots) or in another body.
    fn body(
        &mut self,
        file: u32,
        b: &Block<'_>,
        bound: Option<(String, Vec<Option<Slot>>)>,
        names: &Names,
    ) {
        walk(b, false, |s| {
            let Seen::Stmt(s) = s else { return };
            let StmtKind::Emit {
                event: Some(e),
                args,
            } = &s.kind
            else {
                return;
            };
            let Some((a, slots)) = &bound else {
                self.emitted_in
                    .entry(e.text.to_owned())
                    .or_default()
                    .push(None);
                return;
            };
            let binder = |x: &Expr<'_>| match (&x.kind, names.by_origin.get(&x.origin)) {
                (ExprKind::Name(_), Some(Res::Local(s))) => {
                    slots.iter().position(|b| *b == Some(*s))
                }
                _ => None,
            };
            let reads: Vec<Reads> = args
                .iter()
                .map(|arg| match super::call_args::written_value(arg) {
                    Some(v) => match carried(v, &binder) {
                        Some(i) => Reads::Bare(i),
                        None => {
                            let mut any = false;
                            exprs(v, |x| any |= binder(x).is_some());
                            if any { Reads::Binder } else { Reads::Free }
                        }
                    },
                    None => Reads::Free,
                })
                .collect();
            for (j, read) in reads.iter().enumerate() {
                if let Reads::Bare(i) = read {
                    self.next
                        .entry((a.clone(), *i))
                        .or_default()
                        .push((e.text.to_owned(), j));
                }
            }
            let relays = reads.iter().any(|r| *r != Reads::Free);
            self.emitted_in
                .entry(e.text.to_owned())
                .or_default()
                .push(relays.then(|| a.clone()));
            self.sites.insert(
                (file, s.origin.span.start),
                Site {
                    bound: a.clone(),
                    args: reads,
                },
            );
        });
    }

    /// The classes: each cycle of plain relays (a strongly connected
    /// component of more than one value, or one that relays to itself).
    fn classify(&mut self) {
        let mut ids: HashMap<&Pos, usize> = HashMap::new();
        let mut nodes: Vec<&Pos> = Vec::new();
        for (from, tos) in &self.next {
            for p in std::iter::once(from).chain(tos) {
                ids.entry(p).or_insert_with(|| {
                    nodes.push(p);
                    nodes.len() - 1
                });
            }
        }
        let mut adj = vec![Vec::new(); nodes.len()];
        for (from, tos) in &self.next {
            adj[ids[from]].extend(tos.iter().map(|t| ids[t]));
        }
        let mut members = Vec::new();
        for comp in components(&adj) {
            let cyclic = comp.len() > 1 || adj[comp[0]].contains(&comp[0]);
            if cyclic {
                members.push(comp.iter().map(|&n| nodes[n].clone()).collect::<Vec<Pos>>());
            }
        }
        for (c, ms) in members.iter().enumerate() {
            for (e, i) in ms {
                self.classes.entry(e.clone()).or_default().push((*i, c));
            }
        }
        self.pooled = vec![None; members.len()];
        self.members = members;
    }

    fn class(&self, event: &str, i: usize) -> Option<usize> {
        self.classes
            .get(event)?
            .iter()
            .find(|(p, _)| *p == i)
            .map(|(_, c)| *c)
    }

    /// Whether `a` and `b` are values of one class.
    pub(super) fn same_class(&self, a: (&str, usize), b: (&str, usize)) -> bool {
        self.class(a.0, a.1)
            .is_some_and(|c| self.class(b.0, b.1) == Some(c))
    }

    /// Whether plain relays carry value `from` into value `to` (or they
    /// are one value).
    pub(super) fn reaches(&self, from: (&str, usize), to: (&str, usize)) -> bool {
        if from == to {
            return true;
        }
        let mut seen: HashSet<Pos> = HashSet::new();
        let mut queue: VecDeque<Pos> = VecDeque::from([(from.0.to_owned(), from.1)]);
        while let Some(p) = queue.pop_front() {
            for n in self.next.get(&p).into_iter().flatten() {
                if (n.0.as_str(), n.1) == to {
                    return true;
                }
                if seen.insert(n.clone()) {
                    queue.push_back(n.clone());
                }
            }
        }
        false
    }

    /// The events with a value in class `c`.
    pub(super) fn member_events(&self, c: usize) -> impl Iterator<Item = &str> {
        self.members[c].iter().map(|(e, _)| e.as_str())
    }

    /// Recomputes the classes holding a value of `event` (every class when
    /// None): each takes its earliest typed `emit`; with none, its literals
    /// when `literals` (once the work queued is done, as an event's own
    /// literals type it), else what it had. The classes whose type changed.
    pub(super) fn repool(
        &mut self,
        state: &HashMap<String, EventTypes>,
        event: Option<&str>,
        literals: bool,
    ) -> Vec<usize> {
        let cs: Vec<usize> = match event {
            Some(e) => self
                .classes
                .get(e)
                .map(|v| v.iter().map(|(_, c)| *c).collect())
                .unwrap_or_default(),
            None => (0..self.members.len()).collect(),
        };
        let mut changed = Vec::new();
        for c in cs {
            let new = self.pool(state, c, literals);
            if new.as_ref().map(|n| &n.1) != self.pooled[c].as_ref().map(|o| &o.1) {
                changed.push(c);
            }
            self.pooled[c] = new;
        }
        changed
    }

    fn pool(
        &self,
        state: &HashMap<String, EventTypes>,
        c: usize,
        literals: bool,
    ) -> Option<(Rank, Type)> {
        let mut best: Option<(Rank, &Type)> = None;
        let mut lits = Vec::new();
        for (e, i) in &self.members[c] {
            let Some(t) = state.get(e) else { continue };
            if let Some((r, ty)) = t.typed(*i)
                && best.is_none_or(|b| r < b.0)
            {
                best = Some((r, ty));
            }
            lits.extend(t.literals_at(*i).map(|(_, l)| *l));
        }
        if let Some((r, t)) = best {
            return Some((r, t.clone()));
        }
        if literals {
            return default_scalar(&lits).map(|s| (LITERAL_RANK, Type::Scalar(s)));
        }
        self.pooled[c].clone().filter(|p| p.0 == LITERAL_RANK)
    }

    /// Event `name`'s payload so far: its own, with each value in a class
    /// the class's type.
    pub(super) fn payload(
        &self,
        state: &HashMap<String, EventTypes>,
        name: &str,
    ) -> Option<Vec<Option<Type>>> {
        let mut p = state.get(name)?.types();
        for (i, c) in self.classes.get(name).into_iter().flatten() {
            if let Some(slot) = p.get_mut(*i) {
                *slot = self.pooled[*c].as_ref().map(|(_, t)| t.clone());
            }
        }
        Some(p)
    }

    /// For value `i` of event `name` in a class: the `emit` D-EMIT-MISMATCH
    /// names for it (the class's typing `emit`, or its earliest literal
    /// one), and whether that `emit` is one of `name`'s own that typed it.
    pub(super) fn pooled_rank(
        &self,
        state: &HashMap<String, EventTypes>,
        name: &str,
        i: usize,
    ) -> Option<(Rank, bool)> {
        let c = self.class(name, i)?;
        match &self.pooled[c] {
            Some((r, _)) if *r != LITERAL_RANK => {
                let own = state.get(name).and_then(|t| t.typed(i)).map(|t| t.0) == Some(*r);
                Some((*r, own))
            }
            _ => {
                let first = self.members[c]
                    .iter()
                    .filter_map(|(e, i)| state.get(e).map(|t| (t, *i)))
                    .flat_map(|(t, i)| t.literals_at(i).map(|(r, _)| r))
                    .min()?;
                Some((first, false))
            }
        }
    }
}

/// The binder position whose type value `v` keeps: the binder itself, or
/// operations of it with literals that give their operand's type (`a + 0`,
/// `-a`, `a << 1`), reading no other binder (review rv50's follow-up: a
/// cycle of such relays rotated as F5's did). `binder` names a binder's
/// position. A loop, as values nest as deep as the source.
fn carried(v: &Expr<'_>, binder: &impl Fn(&Expr<'_>) -> Option<usize>) -> Option<usize> {
    use ldh_syntax::ast::{BinOp, UnOp};
    let literal = |x: &Expr<'_>| matches!(x.kind, ExprKind::Lit(..) | ExprKind::Folded(_));
    let mut found = None;
    let mut stack = vec![v];
    while let Some(x) = stack.pop() {
        if let Some(i) = binder(x) {
            if found.is_some_and(|f| f != i) {
                return None;
            }
            found = Some(i);
            continue;
        }
        match &x.kind {
            ExprKind::Lit(..) | ExprKind::Folded(_) => {}
            ExprKind::Unary(UnOp::Neg | UnOp::Not | UnOp::BitNot, a) => stack.push(a),
            ExprKind::Binary(BinOp::Shl | BinOp::Shr, a, b) if literal(b) => stack.push(a),
            ExprKind::Binary(op, a, b)
                if !op.is_comparison()
                    && !matches!(
                        op,
                        BinOp::Range | BinOp::RangeIncl | BinOp::Shl | BinOp::Shr
                    ) =>
            {
                stack.push(a);
                stack.push(b);
            }
            _ => return None,
        }
    }
    found
}

/// Whether `outer` holds `inner` strictly inside it: an array, ring or
/// optional of it, at any depth.
pub(super) fn holds_inside(outer: &Type, inner: &Type) -> bool {
    let mut t = outer;
    while let Type::Optional(x) | Type::Array(x, _) | Type::Ring(x, _) = t {
        if **x == *inner {
            return true;
        }
        t = x;
    }
    false
}

/// The strongly connected components of the graph `adj`, by Tarjan's
/// algorithm run with a stack of its own (a cycle can be as long as the
/// program).
fn components(adj: &[Vec<usize>]) -> Vec<Vec<usize>> {
    const NONE: usize = usize::MAX;
    let n = adj.len();
    let (mut index, mut low, mut on) = (vec![NONE; n], vec![0; n], vec![false; n]);
    let (mut stack, mut out, mut next) = (Vec::new(), Vec::new(), 0);
    for s in 0..n {
        if index[s] != NONE {
            continue;
        }
        let mut call: Vec<(usize, usize)> = vec![(s, 0)];
        index[s] = next;
        low[s] = next;
        next += 1;
        stack.push(s);
        on[s] = true;
        while let Some(&(v, k)) = call.last() {
            if let Some(&w) = adj[v].get(k) {
                if let Some(top) = call.last_mut() {
                    top.1 += 1;
                }
                if index[w] == NONE {
                    index[w] = next;
                    low[w] = next;
                    next += 1;
                    stack.push(w);
                    on[w] = true;
                    call.push((w, 0));
                } else if on[w] {
                    low[v] = low[v].min(index[w]);
                }
                continue;
            }
            call.pop();
            if let Some(&(u, _)) = call.last() {
                low[u] = low[u].min(low[v]);
            }
            if low[v] == index[v] {
                let mut comp = Vec::new();
                while let Some(w) = stack.pop() {
                    on[w] = false;
                    comp.push(w);
                    if w == v {
                        break;
                    }
                }
                out.push(comp);
            }
        }
    }
    out
}
