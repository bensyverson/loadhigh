//! A local from a bare literal (03 ▸ Inference): a `let` or `var` with no
//! written type whose initializer is literal-only takes the literal's
//! default, `u8` or `fx`, with the first use that needs a wider type
//! promoting it at the declaration, and a compound assignment never
//! changing it (`var x = 0; x = 300` makes `x: u16`; `x -= 1` keeps `u8`).
//! `rand` on two bare literals with no expected type is typed the same way
//! (rulings ▸ Thirty-third round 2).
//!
//! The promotion is the single forward scan rule 3 of 03 ▸ Inference
//! allows, done once per item before its walk ([`scan`]): every plain
//! assignment to a bare name, and every `&name`, by name. A literal assigned
//! widens the local to the smallest type that holds every literal it is
//! given; anything else that writes the name (a value that is not a literal,
//! whose type the scan cannot know before the walk, or an `inout` argument)
//! leaves every local of that name in the item untyped, as before, and so
//! do the cases 03 does not state: a negative literal, an initializer
//! outside the default type, and a fixed-point literal given to an integer
//! local (project/design/11-open-questions.md, questions 200 to 202).

use std::collections::HashMap;

use ldh_syntax::ast::{AssignStmt, Expr, LitKind, Name, NameRef, Node, UnOp};
use ldh_syntax::{NodeKind, SyntaxNode};

use crate::check::{Checker, Local, LocalKind};
use crate::expr::parse_int;
use crate::patterns::PatternAt;
use crate::ty::{IntTy, Ty};
use crate::write::{fixed_num, holds_fixed};

/// A literal's value or range: an integer, or a fixed-point value in
/// 256ths (write.rs ▸ fixed_num).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Lit {
    Int(i64, i64),
    Fixed(i64, i64),
}

/// What an item writes to one name, as far as the scan can tell.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Written {
    int: Option<(i64, i64)>,
    fixed: Option<(i64, i64)>,
    /// A write the scan cannot read as a literal.
    other: bool,
}

fn widen(range: Option<(i64, i64)>, lo: i64, hi: i64) -> Option<(i64, i64)> {
    Some(range.map_or((lo, hi), |(a, b)| (a.min(lo), b.max(hi))))
}

impl Written {
    fn add(&mut self, lit: Option<Lit>) {
        match lit {
            Some(Lit::Int(lo, hi)) => self.int = widen(self.int, lo, hi),
            Some(Lit::Fixed(lo, hi)) => self.fixed = widen(self.fixed, lo, hi),
            None => self.other = true,
        }
    }
}

/// The literal writes of one item, by name ([`scan`]).
#[derive(Default)]
pub(crate) struct LiteralWrites<'a>(HashMap<&'a str, Written>);

/// Reads every plain assignment to a bare name and every `&name` in the
/// item `node`, once. `rand_builtin` says whether `rand` is the built-in
/// (no declaration of the program's own takes its name).
pub(crate) fn scan<'a>(
    node: &'a SyntaxNode,
    source: &'a str,
    rand_builtin: bool,
) -> LiteralWrites<'a> {
    let mut out: HashMap<&'a str, Written> = HashMap::new();
    for n in node.descendants() {
        let n = Node::new(n, source);
        match n.kind() {
            NodeKind::Assign => {
                let Some(a) = AssignStmt::cast(n) else {
                    continue;
                };
                if a.is_compound() {
                    continue;
                }
                let Some(p) = a.place() else { continue };
                if !p.segments().is_empty() {
                    continue;
                }
                let Some(base) = p.base() else { continue };
                let lit = a.value().and_then(|e| literal(e, rand_builtin));
                out.entry(base.text).or_default().add(lit);
            }
            NodeKind::Arg => {
                let Some(arg) = ldh_syntax::ast::Arg::cast(n) else {
                    continue;
                };
                if !arg.is_ref() {
                    continue;
                }
                if let Some(p) = arg.place()
                    && let Some(base) = p.base()
                {
                    out.entry(base.text).or_default().add(None);
                }
            }
            _ => {}
        }
    }
    LiteralWrites(out)
}

/// The value of a literal-only expression the scan reads: an integer or
/// fixed-point literal, negated or parenthesized, or `rand` on two integer
/// literals (its range).
fn literal(e: Expr<'_>, rand_builtin: bool) -> Option<Lit> {
    match e {
        Expr::Literal(l) => match l.kind() {
            LitKind::Int => parse_int(l.text()).map(|v| Lit::Int(v, v)),
            LitKind::Fixed => fixed_num(l.text()).map(|v| Lit::Fixed(v, v)),
            _ => None,
        },
        Expr::Unary(u) if u.op() == Some(UnOp::Neg) => match literal(u.operand()?, rand_builtin)? {
            Lit::Int(v, _) => v.checked_neg().map(|v| Lit::Int(v, v)),
            Lit::Fixed(v, _) => v.checked_neg().map(|v| Lit::Fixed(v, v)),
        },
        Expr::Paren(p) => literal(p.inner()?, rand_builtin),
        Expr::Call(_) if rand_builtin => rand_bounds(e).map(|(a, b)| Lit::Int(a.min(b), a.max(b))),
        _ => None,
    }
}

/// The bounds of `rand(a, b)` when both are integer literals.
fn rand_bounds(e: Expr<'_>) -> Option<(i64, i64)> {
    let Expr::Call(c) = e else { return None };
    let Some(Expr::Name(n)) = c.callee() else {
        return None;
    };
    if n.name()?.text != "rand" {
        return None;
    }
    let args: Vec<_> = c.args().collect();
    let [a, b] = args.as_slice() else {
        return None;
    };
    if a.label().is_some() || b.label().is_some() {
        return None;
    }
    match (literal(a.value()?, false)?, literal(b.value()?, false)?) {
        (Lit::Int(a, _), Lit::Int(b, _)) => Some((a, b)),
        _ => None,
    }
}

/// The smallest unsigned integer type holding `0..=max`, `u8` first.
fn unsigned_holding(max: i64) -> Option<Ty> {
    [IntTy::U8, IntTy::U16, IntTy::U32]
        .into_iter()
        .find(|t| t.holds(max))
        .map(Ty::Int)
}

impl<'a> Checker<'a, '_> {
    /// Scans `item`'s literal writes before its walk. Out of line: `item`'s
    /// frame sits under the whole walk (project/gotchas.md).
    #[inline(never)]
    pub(crate) fn scan_literal_writes(&mut self, item: &ldh_syntax::ast::Item<'a>) {
        let rand_builtin = self.syms.def("rand").is_none();
        self.literal_writes = Some(Box::new(scan(
            item.syntax(),
            item.source_text(),
            rand_builtin,
        )));
    }

    /// Binds `let p = value`, typed `declared` when written, else from the
    /// initializer's type `v`. Out of line, so the statement walk's frame
    /// stays small (tests/depth.rs).
    #[inline(never)]
    pub(crate) fn bind_let(
        &mut self,
        p: ldh_syntax::ast::Pattern<'a>,
        binder: Option<Name<'a>>,
        declared: Option<Ty>,
        v: Ty,
        value: Option<Expr<'a>>,
    ) {
        let (ty, literal) = match declared {
            Some(t) => (t, None),
            None => self.untyped_local(binder.map(|b| b.text), v, value),
        };
        self.bind_pattern(p, &ty, PatternAt::Binding, LocalKind::Let, "let");
        if let (Some(t), Some(b)) = (literal, binder) {
            self.set_literal(b.text, t);
        }
    }

    /// Binds `var name = value`, as [`Self::bind_let`] does.
    #[inline(never)]
    pub(crate) fn bind_var(
        &mut self,
        name: Name<'a>,
        declared: Option<Ty>,
        v: Ty,
        value: Option<Expr<'a>>,
    ) {
        let (ty, literal) = match declared {
            Some(t) => (t, None),
            None => self.untyped_local(Some(name.text), v, value),
        };
        let decl = format!("var {}", name.text);
        let local = Local {
            ty,
            kind: LocalKind::Var,
            literal,
        };
        self.bind(name, &decl, local);
    }

    /// A local with no written type: its type, and its literal type when
    /// its initializer is literal-only and 03 ▸ Inference types it (the
    /// type is then Unknown, the literal type read only where a context
    /// expects one: [`Self::literal_use`]).
    fn untyped_local(
        &self,
        name: Option<&str>,
        v: Ty,
        value: Option<Expr<'a>>,
    ) -> (Ty, Option<Ty>) {
        match self.literal_type(name, &v, value) {
            Some(Some(t)) => (Ty::Unknown, Some(t)),
            Some(None) => (Ty::Unknown, None),
            None => (v, None),
        }
    }

    /// The literal type of a local named `name` whose initializer `value`
    /// types as `v`, from the item's literal writes to the name: None when
    /// the initializer is not literal-only, Some(None) where 03 does not
    /// state the type.
    fn literal_type(
        &self,
        name: Option<&str>,
        v: &Ty,
        value: Option<Expr<'a>>,
    ) -> Option<Option<Ty>> {
        let rand_builtin = self.syms.def("rand").is_none();
        let init = match (v, value) {
            (Ty::IntLit(x), _) => Lit::Int(*x, *x),
            (Ty::FixedLit, Some(e)) => match literal(e, false) {
                Some(l @ Lit::Fixed(..)) => l,
                _ => return Some(None),
            },
            (Ty::FixedLit, None) => return Some(None),
            (Ty::Unknown, Some(e)) if rand_builtin => Lit::Int(
                rand_bounds(e).map(|(a, b)| a.min(b))?,
                rand_bounds(e).map(|(a, b)| a.max(b))?,
            ),
            _ => return None,
        };
        let (Some(name), Some(writes)) = (name, self.literal_writes.as_deref()) else {
            return Some(None);
        };
        let w = writes.0.get(name).copied().unwrap_or_default();
        if w.other {
            return Some(None);
        }
        Some(promoted(init, w))
    }

    /// Types bare name `n` where its context expects `want`: a member of
    /// the expected type written without its dot (implicit.rs ▸
    /// bare_member), or a literal-only local ([`Self::literal_use`]); None
    /// to type it as usual. Out of line: this runs once per nested call
    /// (tests/depth.rs).
    #[inline(never)]
    pub(crate) fn name_expecting(&mut self, n: NameRef<'a>, want: &Ty) -> Option<Ty> {
        match self.bare_name_expecting(n.name()?, want) {
            Some(t) => Some(t),
            None => self.literal_use(n, want),
        }
    }

    /// Types use `n` of a local where its context expects `want`: a
    /// literal-only local's literal type where it fits `want`, where `want`
    /// is no number (so a `bool` place is a mismatch), or where a promoted
    /// local meets a narrower unsigned or `fx` place (D-NARROWING, 03 ▸
    /// Inference); Unknown where `want` is another number type, which 03
    /// does not say promotes (question 201). None for any other name.
    fn literal_use(&mut self, n: NameRef<'a>, want: &Ty) -> Option<Ty> {
        let name = n.name()?;
        let lit = self.local(name.text)?.literal.clone()?;
        self.expr(Expr::Name(n));
        let fits = match (&lit, want) {
            (Ty::Int(a), Ty::Int(b)) => a.fits_in(*b),
            (Ty::Fx, Ty::Fx | Ty::Px) | (Ty::Px, Ty::Px) => true,
            _ => false,
        };
        let narrowed = matches!(
            (&lit, want),
            (Ty::Int(_), Ty::Int(IntTy { signed: false, .. }))
        ) || matches!((&lit, want), (Ty::Px, Ty::Fx));
        let number = matches!(
            want,
            Ty::Int(_) | Ty::Fx | Ty::Px | Ty::Index(_) | Ty::Unknown | Ty::Unit
        );
        let ty = if fits || narrowed || !number {
            lit
        } else {
            Ty::Unknown
        };
        let key = self.key(n.0);
        self.out.expr_types.insert(key, ty.clone());
        Some(ty)
    }
}

/// The literal type of a local initialized with `init` and given `w`, or
/// None where 03 does not state it.
fn promoted(init: Lit, w: Written) -> Option<Ty> {
    match init {
        Lit::Int(lo, hi) => {
            // The default must hold the initializer; a negative literal and
            // a fixed-point literal given to an integer local are not
            // stated.
            if lo < 0 || !IntTy::U8.holds(hi) || w.fixed.is_some() {
                return None;
            }
            match w.int {
                Some((min, _)) if min < 0 => None,
                Some((_, max)) => unsigned_holding(max.max(hi)),
                None => Some(Ty::Int(IntTy::U8)),
            }
        }
        Lit::Fixed(lo, hi) => {
            let fx = |v: i64| holds_fixed(&Ty::Fx, v) == Some(true);
            if !fx(lo) || !fx(hi) {
                return None;
            }
            let ints = w
                .int
                .map(|(a, b)| (a.saturating_mul(256), b.saturating_mul(256)));
            let (min, max) = [ints, w.fixed]
                .into_iter()
                .flatten()
                .fold((lo, hi), |(a, b), (c, d)| (a.min(c), b.max(d)));
            [Ty::Fx, Ty::Px]
                .into_iter()
                .find(|t| holds_fixed(t, min) == Some(true) && holds_fixed(t, max) == Some(true))
        }
    }
}
