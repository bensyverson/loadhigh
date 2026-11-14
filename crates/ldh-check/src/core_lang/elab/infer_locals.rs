//! Literal-only locals (design part 12 ▸ Inference that stays; 03:94,
//! question 230, Revisions 58, 61, 85 and 89): a forward scan of one body
//! gives `var k = 0` the smallest type holding its initializer, its writes
//! and its steps, and the real elaboration reads that type as if it were
//! written.
//!
//! The scan runs when elaboration reaches a body ([`Elab::body_block`]):
//! one walk (walk.rs) finds each literal-only declaration and every write
//! to it by its resolver slot, so a write promotes only the local its name
//! means there (03 Revision 45). Literal writes and steps (`k = k + 1`, or
//! any compound assignment of literals, rulings ▸ Fifty-fourth round 8)
//! need no other local, so each local's type is found from them before the
//! body is elaborated: the first of `u8`, `i8`, `u16`, `i16`, `u32`, `i32`
//! holding its literals into which every step fits (Revision 87). A typed
//! write or an `&k` against an `inout` parameter needs the value's type,
//! which `check` alone gives: the body is first elaborated quietly, each
//! such write joining its type into the local's as the walk reaches it
//! (Revision 58), and the loud pass then reads the answer. A local read
//! since its type was last set and then widened is D-ANNOTATION-NEEDED at
//! its declaration (Revision 64), a widened one W-WIDENED-LOCAL (Revision
//! 76; both in infer_writes.rs).

use std::collections::{HashMap, HashSet};

use ldh_ir::ast::{Block as IrBlock, Origin, Sugar, Type};
use ldh_tables::Scalar;

use super::super::resolve::{Res, Slot};
use super::super::stmt::{Block, PatternKind, StmtKind};
use super::super::tree::{Expr, ExprKind, Place, PlaceBase};
use super::if_expr::default_scalar;
use super::walk::{Seen, walk};
use super::work::PendingIf;
use super::{Elab, Lit, Val};

/// The types an integer local with steps is tried as, in order (rulings ▸
/// Forty-seventh round 4, question 230).
const STEP_TRIES: [Scalar; 6] = [
    Scalar::U8,
    Scalar::I8,
    Scalar::U16,
    Scalar::I16,
    Scalar::U32,
    Scalar::I32,
];

/// One body's literal-only locals, as its elaboration reads them.
#[derive(Default)]
pub(crate) struct LiteralLocals {
    /// Each one's type, by slot.
    pub types: HashMap<Slot, Scalar>,
    /// Each one's literals' own type, before a typed write widened it.
    pub(super) own: HashMap<Slot, Scalar>,
    /// The range the values given so far span: integers, or 256ths for a
    /// fixed-point local.
    pub(super) range: HashMap<Slot, (i64, i64)>,
    /// The quiet pass that joins typed writes is running.
    pub probing: bool,
    /// Read since its type was last set (the quiet pass).
    pub(super) read: HashSet<Slot>,
    /// The last write that widened it, and its text.
    pub(super) widened: HashMap<Slot, (Origin, String)>,
    /// Read, then widened by this write: D-ANNOTATION-NEEDED.
    pub(super) needed: HashMap<Slot, String>,
    /// Its steps leave no integer type holding it.
    pub(super) inconsistent: HashSet<Slot>,
}

/// A literal-only declaration the scan found.
pub(super) struct Decl<'x, 'a> {
    pub(super) slot: Slot,
    pub(super) init: &'x Expr<'a>,
}

/// What a body writes to one literal-only local.
#[derive(Default)]
pub(super) struct Writes<'x, 'a> {
    pub(super) literals: Vec<&'x Expr<'a>>,
    pub(super) steps: Vec<&'x Expr<'a>>,
    /// A typed write or an `&` argument, which only the quiet pass types.
    pub(super) typed: bool,
}

/// A step's fit in a type tried.
enum Fit {
    Fits,
    /// It gives an integer wider than the type.
    Wider,
    Fails,
}

impl<'a> Elab<'a, '_> {
    /// `b`, a body (a callable's, a handler's, a script, a test), with its
    /// literal-only locals typed first.
    pub(super) fn body_block(&mut self, b: &Block<'a>) -> IrBlock {
        let (decls, writes) = self.scan(b);
        let mut probe = false;
        let mut found = LiteralLocals::default();
        for d in &decls {
            let w = writes.get(&d.slot);
            probe |= w.is_some_and(|w| w.typed);
            if let Some((own, range)) = self.literal_range(d, w) {
                found.own.insert(d.slot, own);
                found.range.insert(d.slot, range);
                let ty = self.with_steps(d.slot, own, range, w, &mut found.inconsistent);
                found.types.insert(d.slot, ty);
            }
        }
        self.frame.literal = found;
        if probe {
            self.probe_body(b, &decls, &writes);
        }
        self.survey_literal_locals(&decls, &writes);
        self.block(b)
    }

    /// The quiet pass: `b` elaborated with each typed write joined into its
    /// local as the walk reaches it, then each local with steps tried again
    /// over its joined range.
    #[inline(never)]
    fn probe_body(
        &mut self,
        b: &Block<'a>,
        decls: &[Decl<'_, 'a>],
        writes: &HashMap<Slot, Writes<'_, 'a>>,
    ) {
        let start = (
            self.frame.locals.clone(),
            self.frame.decl_locals.clone(),
            self.frame.fixed.clone(),
            self.frame.narrowed.clone(),
            self.frame.next_slot,
        );
        let quiet = std::mem::replace(&mut self.quiet, true);
        self.frame.literal.probing = true;
        let _ = self.block(b);
        self.quiet = quiet;
        self.frame.literal.probing = false;
        for d in decls {
            let lit = &self.frame.literal;
            let (Some(&own), Some(&range)) = (lit.own.get(&d.slot), lit.range.get(&d.slot)) else {
                continue;
            };
            if !lit.widened.contains_key(&d.slot) {
                continue;
            }
            let mut inconsistent = std::mem::take(&mut self.frame.literal.inconsistent);
            let joined = scalar_holding(own, range).unwrap_or(own);
            let ty = self.with_steps(
                d.slot,
                joined,
                range,
                writes.get(&d.slot),
                &mut inconsistent,
            );
            self.frame.literal.inconsistent = inconsistent;
            self.frame.literal.types.insert(d.slot, ty);
        }
        (
            self.frame.locals,
            self.frame.decl_locals,
            self.frame.fixed,
            self.frame.narrowed,
            self.frame.next_slot,
        ) = start;
    }

    /// The literal-only declarations of `b` and the writes to each, by
    /// slot, in one walk.
    fn scan<'x>(&self, b: &'x Block<'a>) -> (Vec<Decl<'x, 'a>>, HashMap<Slot, Writes<'x, 'a>>) {
        let mut decls = Vec::new();
        let mut writes: HashMap<Slot, Writes<'x, 'a>> = HashMap::new();
        walk(b, true, |seen| match seen {
            Seen::Stmt(s) => match &s.kind {
                StmtKind::Let {
                    ty: None,
                    pattern,
                    value: Some(v),
                    ..
                } if super::stmt_leaves::literal_only(v) => {
                    if let PatternKind::Name(id) = &pattern.kind
                        && let Some(slot) = self.binder_slot(*id)
                    {
                        decls.push(Decl { slot, init: v });
                    }
                }
                StmtKind::Assign { place, value } => {
                    let Some(slot) = self.bare_local(place) else {
                        return;
                    };
                    let w = writes.entry(slot).or_default();
                    let compound = s.origin.sugar == Some(Sugar::CompoundAssign);
                    if step_of(self, value, slot) {
                        w.steps.push(value);
                    } else if compound {
                        // `k += n`: held to the local's type, no write.
                    } else if super::stmt_leaves::literal_only(value) {
                        w.literals.push(value);
                    } else {
                        w.typed = true;
                    }
                }
                _ => {}
            },
            Seen::Ref(p) => {
                if let Some(slot) = self.bare_local(p) {
                    writes.entry(slot).or_default().typed = true;
                }
            }
        });
        // A set of the declared slots: a scan of `decls` per write made a
        // body of n literal-only locals, each written, cost n² (review
        // rv48 F2).
        let declared: HashSet<Slot> = decls.iter().map(|d| d.slot).collect();
        writes.retain(|s, _| declared.contains(s));
        (decls, writes)
    }

    /// The local slot place `p` names, when it is a bare local.
    pub(super) fn bare_local(&self, p: &Place<'a>) -> Option<Slot> {
        if !p.segs.is_empty() || !matches!(p.base, PlaceBase::Name(_)) {
            return None;
        }
        match self.names.by_origin.get(&p.origin) {
            Some(Res::Local(s)) => Some(*s),
            _ => None,
        }
    }

    /// The literals' own type of declaration `d` and the range its literals
    /// span, its literal writes' with them; None where its initializer
    /// gives no number.
    fn literal_range(
        &mut self,
        d: &Decl<'_, 'a>,
        w: Option<&Writes<'_, 'a>>,
    ) -> Option<(Scalar, (i64, i64))> {
        let init = self.literals_of(d.init);
        let int = !init.is_empty() && init.iter().all(|l| l.int().is_some());
        let mut lits = init;
        for e in w.map_or(&[][..], |w| w.literals.as_slice()) {
            // No promotion across kinds (03 Revision 81): a fixed-point
            // literal written to an integer local types nothing.
            lits.extend(
                self.literals_of(e)
                    .into_iter()
                    .filter(|l| !int || l.int().is_some()),
            );
        }
        let own = default_scalar(&lits)?;
        let range = lits
            .iter()
            .filter_map(|l| raw_of(*l, own))
            .fold(None, |r: Option<(i64, i64)>, v| {
                Some(r.map_or((v, v), |(lo, hi)| (lo.min(v), hi.max(v))))
            })?;
        Some((own, range))
    }

    /// The literal values `e`, a literal-only value, folds to; `rand` of
    /// two literals gives both bounds (rulings ▸ Thirty-third round 2).
    pub(super) fn literals_of(&mut self, e: &Expr<'a>) -> Vec<Lit> {
        if let ExprKind::Call(c) = &e.kind
            && super::stmt_leaves::is_rand(c)
        {
            let mut out = Vec::new();
            for a in &c.args {
                if let Some(x) = super::call_args::written_value(a) {
                    out.extend(self.literals_of(x));
                }
            }
            return out;
        }
        let quiet = std::mem::replace(&mut self.quiet, true);
        let v = self.synth(e);
        self.quiet = quiet;
        lits_of(&v)
    }

    /// The type of the local at `slot` given its steps: `ty` where it has
    /// none; else the first try holding `range` into which every step fits,
    /// and where none fits only because each gives a wider integer, the
    /// local is marked for D-ANNOTATION-NEEDED.
    fn with_steps(
        &mut self,
        slot: Slot,
        ty: Scalar,
        range: (i64, i64),
        w: Option<&Writes<'_, 'a>>,
        inconsistent: &mut HashSet<Slot>,
    ) -> Scalar {
        let steps = w.map_or(&[][..], |w| w.steps.as_slice());
        if steps.is_empty() {
            return ty;
        }
        let tries: Vec<Scalar> = if ty.integer() {
            STEP_TRIES
                .into_iter()
                .filter(|t| t.lo() <= range.0 && range.1 <= t.hi())
                .collect()
        } else {
            vec![ty]
        };
        let mut only_wider = true;
        for t in &tries {
            let mut fits = true;
            for s in steps {
                match self.step_fit(slot, s, *t) {
                    Fit::Fits => {}
                    Fit::Wider => fits = false,
                    Fit::Fails => {
                        fits = false;
                        only_wider = false;
                    }
                }
                if !fits {
                    break;
                }
            }
            if fits {
                return *t;
            }
        }
        if only_wider && ty.integer() {
            inconsistent.insert(slot);
        }
        ty
    }

    /// Whether step `s` gives back `t` with the local at `slot` read as `t`.
    fn step_fit(&mut self, slot: Slot, s: &Expr<'a>, t: Scalar) -> Fit {
        let saved = self.frame.locals.insert(slot, Type::Scalar(t));
        let quiet = std::mem::replace(&mut self.quiet, true);
        let v = self.synth(s);
        self.quiet = quiet;
        match saved {
            Some(ty) => self.frame.locals.insert(slot, ty),
            None => self.frame.locals.remove(&slot),
        };
        match v {
            Val::Typed(e) if e.ty == Type::Scalar(t) => Fit::Fits,
            Val::Typed(e) => match e.ty {
                Type::Scalar(g) if g.integer() && t.integer() => Fit::Wider,
                _ => Fit::Fails,
            },
            _ => Fit::Fails,
        }
    }
}

/// Whether `value` is a step of the local at `slot`: made of that local and
/// literals alone, joined by operators, reading the local.
pub(super) fn step_of(e: &Elab<'_, '_>, value: &Expr<'_>, slot: Slot) -> bool {
    let mut reads = false;
    let mut stack = vec![value];
    while let Some(x) = stack.pop() {
        match &x.kind {
            ExprKind::Lit(..) | ExprKind::Folded(_) => {}
            ExprKind::Unary(_, a) => stack.push(a),
            ExprKind::Binary(_, a, b) => {
                stack.push(a);
                stack.push(b);
            }
            ExprKind::Name(_) if e.names.by_origin.get(&x.origin) == Some(&Res::Local(slot)) => {
                reads = true;
            }
            _ => return false,
        }
    }
    reads
}

/// The literal values a waiting value holds.
fn lits_of(v: &Val) -> Vec<Lit> {
    match v {
        Val::Lit { lit, .. } => vec![*lit],
        Val::Set(s) => s.values.clone(),
        Val::Pending(p) => PendingIf::literals_of(&p.then, &p.otherwise),
        _ => Vec::new(),
    }
}

/// Literal `l` as a value of `ty`'s kind: an integer, or 256ths.
fn raw_of(l: Lit, ty: Scalar) -> Option<i64> {
    if ty.integer() {
        l.int()
    } else {
        match (l.int(), l.ratio()) {
            (Some(v), _) => v.checked_mul(256),
            (None, Some(r)) => Some(r.fixed().raw),
            _ => None,
        }
    }
}

/// The smallest type of `like`'s kind holding `range`: an integer type,
/// unsigned where nothing is negative, or `fx` then `px`.
pub(super) fn scalar_holding(like: Scalar, (lo, hi): (i64, i64)) -> Option<Scalar> {
    let widths: &[Scalar] = if !like.integer() {
        &[Scalar::Fx, Scalar::Px]
    } else if lo >= 0 {
        &[Scalar::U8, Scalar::U16, Scalar::U32]
    } else {
        &[Scalar::I8, Scalar::I16, Scalar::I32]
    };
    widths
        .iter()
        .copied()
        .find(|s| s.lo() <= lo && hi <= s.hi())
}
