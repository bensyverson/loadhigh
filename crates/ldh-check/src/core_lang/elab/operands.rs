//! `operands(op, l, r)` (design part 12 ▸ Typing, judge 2): two operands
//! meet under an operator, by 04 §6's rows. This file holds the entry from
//! a binary form, its context-needing sides and the literal paths; the
//! typed rows are operands_pair.rs's, folding operands_fold.rs's, an `if`
//! of literals beside a literal operands_pending.rs's, shifts
//! operands_shift.rs's, a range's bounds operands_range.rs's, the unary
//! operators operands_unary.rs's, and the wording operands_report.rs's and
//! operands_beside.rs's.
//!
//! A left-nested chain (`a + b + c`, thousands long) is walked by a loop
//! over its left spine, so its length costs no stack; a right-nested one is
//! bounded by the desugarer's depth limit.
//!
//! A side that cannot be typed alone (a `.member`, a tuple, `rand(a, b)`)
//! is checked against its partner's type; two such sides together are
//! D-ANNOTATION-NEEDED. A literal (`~lit` included, Lit::Not) adapts to a
//! typed numeric partner through `fit`; two literals fold exactly (04:82).

use ldh_diag::Code;
use ldh_ir::ast::{Origin, Type};
use ldh_syntax::ast::BinOp as SOp;
use ldh_tables::Scalar;

use super::super::tree::{Expr, ExprKind};
pub(super) use super::operands_context::needs_context;
use super::operands_context::operand_needs_context;
use super::{Elab, Lit, Reported, Site, Val, Want};

/// An operator site as the rows and their messages need it.
#[derive(Clone, Debug)]
pub(crate) struct At {
    /// The whole operation.
    pub whole: Origin,
    pub op: SOp,
    /// The operator as written, `+`, `..=`; a call's name, `max`.
    pub text: String,
    pub form: Form,
}

/// How an operator site is written, which its remedies follow.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Form {
    /// `a + b`.
    Operator,
    /// `max(a, b)`, `rand(a, b)`: arguments that meet as `+`'s operands do.
    Call,
}

impl At {
    pub fn compares(&self) -> bool {
        matches!(
            self.op,
            SOp::Eq | SOp::Ne | SOp::Lt | SOp::Le | SOp::Gt | SOp::Ge
        )
    }

    pub fn equality(&self) -> bool {
        matches!(self.op, SOp::Eq | SOp::Ne)
    }

    /// `*`, `/` or `*%`: a vector is scaled by a scalar.
    pub fn scales(&self) -> bool {
        matches!(self.op, SOp::Mul | SOp::Div | SOp::WrapMul)
    }

    /// `+ -` and their wrapping and saturating forms.
    pub fn sums(&self) -> bool {
        matches!(
            self.op,
            SOp::Add | SOp::Sub | SOp::WrapAdd | SOp::WrapSub | SOp::SatAdd | SOp::SatSub
        )
    }

    pub fn bitwise(&self) -> bool {
        matches!(self.op, SOp::BitAnd | SOp::BitOr | SOp::BitXor)
    }

    pub fn range(&self) -> bool {
        matches!(self.op, SOp::Range | SOp::RangeIncl)
    }

    /// How a chain's optional value as an operand is said (chain_misuse.rs
    /// ▸ operand_words).
    pub fn misuse(&self) -> &'static str {
        match self.op {
            SOp::Add | SOp::SatAdd | SOp::WrapAdd => "added",
            SOp::Sub | SOp::SatSub | SOp::WrapSub => "subtracted",
            SOp::Mul | SOp::WrapMul => "multiplied",
            SOp::Div | SOp::Rem => "divided",
            SOp::BitAnd => "combined with &",
            SOp::BitOr => "combined with |",
            SOp::BitXor => "combined with ^",
            SOp::Shl | SOp::Shr => "shifted",
            SOp::Lt => "compared with <",
            SOp::Le => "compared with <=",
            SOp::Gt => "compared with >",
            SOp::Ge => "compared with >=",
            SOp::And => "combined with &&",
            SOp::Or => "combined with ||",
            SOp::Range | SOp::RangeIncl => "used as a range bound",
            SOp::Eq | SOp::Ne => "used as a plain value",
        }
    }
}

impl<'a> Elab<'a, '_> {
    /// A binary form (not a range): its left spine typed bottom-up in a
    /// loop, each level recorded but the whole, which `check` records.
    #[inline(never)]
    pub(super) fn binary(&mut self, e: &Expr<'a>) -> Val {
        let mut spine: Vec<&Expr<'a>> = vec![e];
        while let Some(ExprKind::Binary(_, l, _)) = spine.last().map(|s| &s.kind) {
            match &l.kind {
                ExprKind::Binary(op, ..) if !matches!(op, SOp::Range | SOp::RangeIncl) => {
                    spine.push(l)
                }
                _ => break,
            }
        }
        let bottom = spine.pop().expect("one level");
        let mut acc = self.bottom_level(bottom);
        while let Some(level) = spine.pop() {
            let below = acc.origin();
            self.record(below, &acc.work());
            acc = self.upper_level(level, acc);
        }
        acc
    }

    /// The deepest level, both of whose sides are expressions.
    fn bottom_level(&mut self, node: &Expr<'a>) -> Val {
        let ExprKind::Binary(op, l, r) = &node.kind else {
            unreachable!("a binary level")
        };
        let at = self.at(node, *op, l, r);
        self.note_compared(&at, l, r);
        let (lv, rv) = match (operand_needs_context(*op, l), operand_needs_context(*op, r)) {
            (true, true) => {
                let why = self.annotation_needed(&at, l, r);
                return Val::unknown(node.origin, why);
            }
            (true, false) => {
                let rv = self.synth(r);
                let rv = self.settle(rv);
                (self.typed_by(&at, l, &rv), rv)
            }
            // An `if` on the left meets its partner as one on the right does
            // (rulings ▸ Fifty-fourth round 10; review rv56 F2), so the
            // partner is typed first, for the arms' remedy.
            (false, false)
                if matches!(l.kind, ExprKind::If(..)) && !matches!(r.kind, ExprKind::If(..)) =>
            {
                let rv = self.synth(r);
                (self.synth_beside(l, &rv), rv)
            }
            (false, _) => {
                let lv = self.synth(l);
                self.right_side(&at, lv, r)
            }
        };
        let compared = self.union_compared(&at, (l, &lv), (r, &rv));
        match compared.or_else(|| self.record_union_compared(&at, &lv, &rv)) {
            Some(v) => v,
            None => self.operands(&at, lv, rv),
        }
    }

    /// A level above the bottom, its left side `l` already typed.
    fn upper_level(&mut self, node: &Expr<'a>, l: Val) -> Val {
        let ExprKind::Binary(op, le, r) = &node.kind else {
            unreachable!("a binary level")
        };
        let at = self.at(node, *op, le, r);
        self.with_right(&at, l, r)
    }

    fn with_right(&mut self, at: &At, l: Val, r: &Expr<'a>) -> Val {
        let (l, rv) = self.right_side(at, l, r);
        self.operands(at, l, rv)
    }

    /// `side`, which cannot be typed alone, checked against its partner's
    /// type.
    pub(super) fn typed_by(&mut self, at: &At, side: &Expr<'a>, partner: &Val) -> Val {
        match partner {
            // `x + .up` (constructs.rs ▸ member_untyped_by).
            Val::Typed(p)
                if let ExprKind::Member(Some(m)) = &side.kind
                    && super::constructs::member_untyped_by(at, &p.ty) =>
            {
                self.member_no_type(side.origin, *m)
            }
            Val::Typed(p) => {
                let site = if at.compares() {
                    Site::compared(self.text(p.origin), at.misuse())
                } else {
                    Site::operand(&at.text, at.misuse())
                };
                self.check(side, &Want::Exactly(p.ty.clone(), site))
            }
            Val::Unknown { why, .. } => Val::unknown(side.origin, *why),
            v => {
                let why = self.defect(v.origin(), "a partner left untyped".to_owned());
                Val::unknown(side.origin, why)
            }
        }
    }

    /// The operator site of `node`, `l op r`.
    pub(super) fn at(&self, node: &Expr<'a>, op: SOp, l: &Expr<'a>, r: &Expr<'a>) -> At {
        At {
            whole: node.origin,
            op,
            text: self.op_text(op, l.origin, r.origin),
            form: Form::Operator,
        }
    }

    /// The operator token written between the sides at `l` and `r`, past
    /// any parentheses the Core dropped and any comment (review rv55 F4).
    pub(super) fn op_text(&self, op: SOp, l: Origin, r: Origin) -> String {
        use ldh_syntax::TokenKind;
        let src = self.files[l.file.0 as usize].source();
        let (s, e) = (l.span.end as usize, r.span.start as usize);
        if s <= e && l.file == r.file {
            let between = &src[s..e];
            let (tokens, _) = ldh_syntax::lex(between);
            let written = tokens.iter().find(|t| {
                !t.kind.is_trivia() && !matches!(t.kind, TokenKind::LParen | TokenKind::RParen)
            });
            if let Some(t) = written {
                return between[t.start..t.end()].to_owned();
            }
        }
        symbol(op).to_owned()
    }

    /// `l op r` (part 12 ▸ Typing, judge 2), each side synthesized: the
    /// typed result with the row it uses, a literal where both sides are
    /// literals, or Unknown after a reported refusal.
    pub fn operands(&mut self, at: &At, l: Val, r: Val) -> Val {
        match at.op {
            SOp::And | SOp::Or => self.logic(at, l, r),
            SOp::Shl | SOp::Shr => self.shift(at, l, r),
            _ => self.arith(at, l, r),
        }
    }

    /// `&&` and `||`: a `bool` on each side.
    fn logic(&mut self, at: &At, l: Val, r: Val) -> Val {
        let site = Site::operand(&at.text, at.misuse());
        let l = self.fit(l, &Want::Bool(site.clone()));
        let r = self.fit(r, &Want::Bool(site));
        match (l, r) {
            (Val::Typed(l), Val::Typed(r)) => {
                let op = super::operands_pair::binary_op(at.op);
                Val::Typed(super::operands_pair::node(
                    at,
                    op,
                    ldh_ir::ast::Operands::Scalar(Scalar::Bool),
                    Type::BOOL,
                    (l, r),
                ))
            }
            (l, r) => self.poisoned(at, &l, &r),
        }
    }

    /// The arithmetic and comparison operators, ranges' bounds included.
    pub(super) fn arith(&mut self, at: &At, l: Val, r: Val) -> Val {
        // A side refused on its own is refused beside poison too (part 12
        // ▸ Unknown is poison: only what depends on the failed side is
        // silent; review rv76 F4).
        if let Some(why) = self.refused_operand(at, &l, &r) {
            return Val::unknown(at.whole, why);
        }
        if let Some(why) = unknown(&l, &r) {
            self.beside_poison(at, &l, &r);
            return Val::unknown(at.whole, why);
        }
        match (l, r) {
            (Val::Lit { lit: a, origin: ao }, Val::Lit { lit: b, origin: bo }) => {
                self.fold(at, (a, ao), (b, bo))
            }
            // An `if` of literals is a literal (rulings ▸ Fifty-ninth
            // round 4): it folds with its partner value by value.
            (l, r) if l.waiting() && r.waiting() => self.fold_pending(at, l, r),
            (l, Val::Typed(r)) if l.waiting() => {
                let l = self.adapt(at, l, &r, true);
                self.arith(at, l, Val::Typed(r))
            }
            (Val::Typed(l), r) if r.waiting() => {
                let r = self.adapt(at, r, &l, false);
                self.arith(at, Val::Typed(l), r)
            }
            (Val::Typed(l), Val::Typed(r)) => self.typed_pair(at, l, r),
            (l, r) => self.poisoned(at, &l, &r),
        }
    }

    /// A waiting literal or `if` of literals `v` beside typed `partner`:
    /// given the partner's number type (a vector's component where it is
    /// scaled, an optional's value under `==`), else its default; `left`
    /// where `v` is the left operand (nothing divides by a vector).
    fn adapt(&mut self, at: &At, v: Val, partner: &ldh_ir::ast::Expr, left: bool) -> Val {
        let scales = at.scales() && !(left && at.op == SOp::Div);
        let none = matches!(v, Val::Lit { lit: Lit::None, .. });
        let target = match &partner.ty {
            Type::Scalar(s) if *s != Scalar::Bool => Some(Type::Scalar(*s)),
            Type::Index(_, w) => Some(Type::Scalar(w.scalar())),
            // A row is never made by a literal (rulings ▸ Forty-eighth
            // round 21), so a comparison with one is refused as a place
            // refuses it.
            Type::Row(..) if at.compares() => Some(partner.ty.clone()),
            Type::Row(_, w) => Some(Type::Scalar(w.scalar())),
            Type::V2 | Type::Dir if scales => Some(Type::PX),
            Type::Vel2 if scales => Some(Type::FX),
            // `none` meets a vector as `x += none` an integer (rv60 F3).
            Type::V2 | Type::Vel2 if none && !at.compares() => Some(partner.ty.clone()),
            // `none` is an optional's own value; a number its value's.
            Type::Optional(_) if at.equality() && none => Some(partner.ty.clone()),
            Type::Optional(inner) if at.equality() && number(inner) => Some((**inner).clone()),
            // Beside any other value, as operands_none.rs says (rv63 F4).
            t if literals(&v).contains(&Lit::None) => super::operands_none::none_partner(t),
            _ => None,
        };
        // A fixed-point literal beside an integer is D-MIXED-TYPES, as a
        // typed `fx` is (04:82): it takes its own default.
        let integer = matches!(&target, Some(Type::Scalar(s)) if s.integer());
        match target {
            Some(t) if !(integer && fixed_waiting(&v)) => {
                let site = if at.compares() {
                    Site::compared(self.text(partner.origin), at.misuse())
                } else if at.form == Form::Call {
                    // `min(b, 300)`: "an argument of min".
                    Site {
                        range: format!("an argument of {}", at.text),
                        ..Site::operand(&at.text, at.misuse())
                    }
                } else {
                    Site::operand(&at.text, at.misuse())
                };
                if let Val::Lit { lit, origin } = v {
                    if let (Type::Row(..), Some(x)) = (&t, lit.int()) {
                        return self.row_beside_literal(at, (x, origin), partner, left);
                    }
                    if t == Type::PX
                        && let Some(refused) = self.literal_beside_px(at, (lit, origin), &site)
                    {
                        return refused;
                    }
                }
                self.fit(v, &Want::Exactly(t, site))
            }
            _ => self.settle(v),
        }
    }

    /// A side refused before the pair meets: a call with no result, or a
    /// chain's optional value under an operator other than `==` and `!=`.
    /// One call from `arith`, which is on the nested-expression recursion.
    #[inline(never)]
    fn refused_operand(&mut self, at: &At, l: &Val, r: &Val) -> Option<Reported> {
        if let Some(why) = self.no_result_operand(l, r) {
            return Some(why);
        }
        if at.equality() {
            return None;
        }
        self.chain_operand(at, l, r)
    }

    /// A side that is a call with no result: D-NO-RESULT is today's
    /// checker's, no judge's, and the operator says nothing more (rulings
    /// ▸ Fifty-eighth round: one fault, one error).
    fn no_result_operand(&mut self, l: &Val, r: &Val) -> Option<Reported> {
        for v in [l, r] {
            if let Val::Typed(e) = v
                && e.ty == Type::Unit
            {
                return Some(self.elsewhere(e.origin, "a value with no result"));
            }
        }
        None
    }

    /// D-OPTIONAL-RESULT where a side is a chain's optional value under an
    /// operator other than `==` and `!=` (03:41).
    fn chain_operand(&mut self, at: &At, l: &Val, r: &Val) -> Option<Reported> {
        for v in [l, r] {
            if let Val::Typed(e) = v
                && let Some(inner) = super::fit_typed::chained_value(&e.ty)
            {
                // `min(b?.hp, 3)` is an argument (chain_misuse.rs: `passed
                // to min`).
                let site = match at.form {
                    Form::Call => Site::operand(&at.text, &format!("passed to {}", at.text)),
                    Form::Operator => Site::operand(&at.text, at.misuse()),
                };
                return Some(self.optional_result(e.origin, inner, &site));
            }
        }
        None
    }

    /// Unknown after an operand's error, or a defect where a side is left
    /// waiting (no path leaves one).
    pub(super) fn poisoned(&mut self, at: &At, l: &Val, r: &Val) -> Val {
        if let Some(why) = unknown(l, r) {
            return Val::unknown(at.whole, why);
        }
        let why = self.defect(at.whole, "an operand left untyped".to_owned());
        Val::unknown(at.whole, why)
    }

    /// D-ANNOTATION-NEEDED at `l`, where neither side of `at` can be typed
    /// alone.
    fn annotation_needed(&mut self, at: &At, l: &Expr<'a>, r: &Expr<'a>) -> Reported {
        let (lt, rt) = (self.text(l.origin), self.text(r.origin));
        let why = format!(
            "neither side of {lt} {} {rt} has a type of its own",
            at.text
        );
        let example = format!("let a: T = {lt}, then a {} {rt}", at.text);
        let d = self.catalog(
            Code::AnnotationNeeded,
            l.origin,
            &[("name", lt), ("why", &why), ("example", &example)],
        );
        self.report(d)
    }
}

/// The Reported of the first Unknown side.
pub(super) fn unknown(l: &Val, r: &Val) -> Option<Reported> {
    match (l, r) {
        (Val::Unknown { why, .. }, _) | (_, Val::Unknown { why, .. }) => Some(*why),
        _ => None,
    }
}

/// A number type: an integer or fixed point.
pub(super) fn number(t: &Type) -> bool {
    matches!(t, Type::Scalar(s) if *s != Scalar::Bool)
}

/// An integer, an `Index` or `Row` counting as its integer.
pub(super) fn integer(t: &Type) -> bool {
    matches!(t, Type::Scalar(s) if s.integer()) || matches!(t, Type::Index(..) | Type::Row(..))
}

/// The literal values of waiting `v`; none for any other.
pub(super) fn literals(v: &Val) -> Vec<Lit> {
    match v {
        Val::Lit { lit, .. } => vec![*lit],
        Val::Pending(p) => super::work::PendingIf::literals_of(&p.then, &p.otherwise),
        Val::Set(s) => s.values.clone(),
        _ => Vec::new(),
    }
}

/// Whether a waiting value is, or holds, a fixed-point literal.
fn fixed_waiting(v: &Val) -> bool {
    literals(v)
        .iter()
        .any(|l| matches!(l, Lit::Fixed(_) | Lit::Exact(_)))
}

/// An operator's spelling, where the source gives none.
pub(super) fn symbol(op: SOp) -> &'static str {
    match op {
        SOp::Or => "||",
        SOp::And => "&&",
        SOp::Eq => "==",
        SOp::Ne => "!=",
        SOp::Lt => "<",
        SOp::Le => "<=",
        SOp::Gt => ">",
        SOp::Ge => ">=",
        SOp::Range => "..",
        SOp::RangeIncl => "..=",
        SOp::BitAnd => "&",
        SOp::BitXor => "^",
        SOp::BitOr => "|",
        SOp::Shl => "<<",
        SOp::Shr => ">>",
        SOp::Add => "+",
        SOp::Sub => "-",
        SOp::SatAdd => "+|",
        SOp::SatSub => "-|",
        SOp::WrapAdd => "+%",
        SOp::WrapSub => "-%",
        SOp::Mul => "*",
        SOp::WrapMul => "*%",
        SOp::Div => "/",
        SOp::Rem => "%",
    }
}
