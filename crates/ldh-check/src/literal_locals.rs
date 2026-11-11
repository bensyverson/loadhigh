//! A local from a bare literal (03 ▸ Inference): a `let` or `var` with no
//! written type whose initializer is literal-only takes the literal's
//! default, `u8` or `fx`, with the first use that needs a wider type
//! promoting it at the declaration, and a compound assignment never
//! changing it (`var x = 0; x = 300` makes `x: u16`; `x -= 1` keeps `u8`).
//! `rand` on two bare literals with no expected type is typed the same way
//! (rulings ▸ Thirty-third round 2).
//!
//! The promotion is the single forward scan rule 3 of 03 ▸ Inference
//! allows, done once per item before its walk (literal_scan.rs), which
//! credits each write to the local it writes, not to its name. A literal
//! assigned widens the local to the smallest type that holds every literal
//! it is given; anything else that writes the local (a value that is not a
//! literal, whose type the scan cannot know before the walk, or an `inout`
//! argument) leaves it untyped, as before, and so do the cases 03 does not
//! state: a negative literal, an initializer outside the default type, and
//! a fixed-point literal given to an integer local
//! (project/design/11-open-questions.md, questions 200 to 202).

use ldh_syntax::ast::{Expr, Name, NameRef};

use crate::check::{Checker, Local, LocalKind};
use crate::literal_scan::{Lit, Written, literal, rand_bounds, scan};
use crate::patterns::PatternAt;
use crate::ty::{IntTy, Ty};
use crate::write::holds_fixed;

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
            None => self.untyped_local(binder, v, value),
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
            None => self.untyped_local(Some(name), v, value),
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
        name: Option<Name<'a>>,
        v: Ty,
        value: Option<Expr<'a>>,
    ) -> (Ty, Option<Ty>) {
        match self.literal_type(name, &v, value) {
            Some(Some(t)) => (Ty::Unknown, Some(t)),
            Some(None) => (Ty::Unknown, None),
            None => (v, None),
        }
    }

    /// The literal type of the local declared by `name` whose initializer
    /// `value` types as `v`, from the item's literal writes to that local
    /// (literal_scan.rs): None when
    /// the initializer is not literal-only, Some(None) where 03 does not
    /// state the type.
    fn literal_type(
        &self,
        name: Option<Name<'a>>,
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
        let w = writes.of(name.token.start);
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
            Ty::Int(_) | Ty::Fx | Ty::Px | Ty::Index(..) | Ty::Unknown | Ty::Unit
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
