//! `min`, `max` and `clamp` take one type for every argument (rulings ▸
//! Fifty-second round 4 (6)): D-MIXED-TYPES where two typed arguments do
//! not meet, remedy every argument cast to the one type holding them all,
//! and D-LITERAL-RANGE at a literal argument that type does not hold.

use ldh_syntax::ast::{Expr, Node};

use crate::check::Checker;
use crate::mixed_types::{side, to_fixed};
use crate::ty::{IntTy, Ty};

impl<'a> Checker<'a, '_> {
    /// `min`, `max`, `clamp` and `rand` take one type for every argument,
    /// literals adapting (rulings ▸ Fifty-second round 4 (6)): D-MIXED-TYPES
    /// at the call `node` for the first typed argument that does not meet
    /// the first, its remedy the call with every argument cast to the one
    /// type holding them all; else
    /// D-LITERAL-RANGE at a literal argument the one integer type does not
    /// hold.
    #[inline(never)]
    pub(crate) fn one_type_args(
        &mut self,
        node: Node<'a>,
        name: &str,
        args: &[ldh_syntax::ast::Arg<'a>],
        tys: &[Ty],
    ) {
        // An argument that is an `if` with no one type counts as each of
        // its values (operand_ifs.rs; review rv36 F9): (argument, value
        // expression, its type).
        let mut values: Vec<(usize, Option<Expr<'a>>, Ty)> = Vec::new();
        for (i, (a, t)) in args.iter().zip(tys).enumerate() {
            let arms = match (t, a.value()) {
                (Ty::Unknown, Some(e)) => self.if_arms(e),
                _ => Vec::new(),
            };
            if arms.is_empty() {
                values.push((i, a.value(), t.clone()));
            }
            values.extend(arms.into_iter().map(|(e, t)| (i, Some(e), t)));
        }
        let typed = |t: &Ty| matches!(t.numeric(), Ty::Int(_) | Ty::Fx | Ty::Px);
        let Some(first) = values.iter().position(|v| typed(&v.2)) else {
            return;
        };
        let t0 = values[first].2.numeric().clone();
        for (i, (arg, _, t)) in values.iter().enumerate() {
            if i == first || !matches!(t.numeric(), Ty::Int(_) | Ty::Fx | Ty::Px | Ty::FixedLit) {
                continue;
            }
            let (x, y) = if i < first {
                (t.numeric(), &t0)
            } else {
                (&t0, t.numeric())
            };
            if crate::ty::arith(crate::ty::Arith::Add, x, y).is_ok() {
                continue;
            }
            let (lo, hi) = (i.min(first), i.max(first));
            let mut shown = tys.to_vec();
            shown[*arg] = t.clone();
            let fix = one_type_fix(name, args, &shown);
            let text = |j: usize| {
                args[values[j].0]
                    .value()
                    .map_or("", |e| e.syntax().text().trim())
            };
            let d = self.mixed_diagnostic(node, (text(lo), x), (text(hi), y), &fix);
            self.out.diags.push(d);
            return;
        }
        let place = format!("an argument of {name}");
        for (_, e, t) in &values {
            let Some(e) = *e else { continue };
            match (&t0, t) {
                (Ty::Int(it), Ty::IntLit(v)) if !it.holds(*v) => {
                    self.literal_beside(e, *v, *it, &place);
                    return;
                }
                (Ty::Fx | Ty::Px, Ty::FixedLit) => {
                    let add = crate::ty::Arith::Add;
                    if self.fixed_literal_operand(e, t, &t0, add, &place) {
                        return;
                    }
                }
                _ => {}
            }
        }
    }
}

/// The remedy for `name(args)`, typed `tys`, whose typed arguments are not
/// one type: every argument that does not meet the one type holding them
/// all cast to it, so following it checks clean (review rv34 F4: `max(n,
/// s, w)` cast only `n` and `s`).
fn one_type_fix(name: &str, args: &[ldh_syntax::ast::Arg<'_>], tys: &[Ty]) -> String {
    let counted = |t: &Ty| matches!(t.numeric(), Ty::Int(_) | Ty::Fx | Ty::Px | Ty::FixedLit);
    let mut one: Option<Ty> = None;
    for t in tys.iter().filter(|t| counted(t)) {
        one = Some(match one {
            None => t.numeric().clone(),
            Some(acc) => joined(&acc, t.numeric()),
        });
    }
    let Some(one) = one else {
        return String::new();
    };
    let mut note = String::new();
    let shown: Vec<String> = args
        .iter()
        .zip(tys)
        .map(|(a, t)| {
            let t = t.numeric();
            if !counted(t) || crate::ty::arith(crate::ty::Arith::Add, t, &one).is_ok() {
                return side(a.value(), &None, true);
            }
            let lossy = match (t, &one) {
                (Ty::Int(f), Ty::Int(to)) if !f.fits_in(*to) => " (interpreter-checked)".to_owned(),
                (Ty::Int(f), to @ (Ty::Fx | Ty::Px)) => to_fixed(*f, to).1,
                _ => String::new(),
            };
            let lossless = lossy.is_empty();
            if note.is_empty() {
                note = lossy;
            }
            side(a.value(), &Some(one.to_string()), lossless)
        })
        .collect();
    format!("{name}({}){note}", shown.join(", "))
}

/// The one type two numeric types `x` and `y` meet in, as [`crate::mixed_types::casts`] makes
/// them: their result where they meet (`fx` with `px` is `px`), else the
/// type both integers cast to, or the fixed point an integer becomes.
fn joined(x: &Ty, y: &Ty) -> Ty {
    if let Ok(t) = crate::ty::arith(crate::ty::Arith::Add, x, y)
        && t.is_known()
    {
        return t;
    }
    match (x, y) {
        (Ty::Int(a), Ty::Int(b)) => Ty::Int(match (a, b) {
            _ if a.fits_in(*b) => *b,
            _ if b.fits_in(*a) => *a,
            _ => [IntTy::I16, IntTy::I32]
                .into_iter()
                .find(|t| a.fits_in(*t) && b.fits_in(*t))
                .unwrap_or(IntTy::I32),
        }),
        (Ty::Int(_), f) | (f, Ty::Int(_)) => {
            if matches!(f, Ty::Fx | Ty::FixedLit) {
                Ty::Fx
            } else {
                Ty::Px
            }
        }
        _ => x.clone(),
    }
}
