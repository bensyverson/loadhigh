//! `min`, `max` and `clamp` take one type for every argument (rulings ▸
//! Fifty-second round 4 (6)): D-MIXED-TYPES where two typed arguments do
//! not meet, remedy every argument cast to the one type holding them all,
//! and D-LITERAL-RANGE at a literal argument that type does not hold.

use ldh_syntax::ast::{Expr, Node};

use crate::check::Checker;
use crate::mixed_types::side;
use crate::ty::{IntTy, Ty};

impl<'a> Checker<'a, '_> {
    /// `min`, `max`, `clamp` and `rand` take one type for every argument,
    /// literals adapting (rulings ▸ Fifty-second round 4 (6)): D-MIXED-TYPES
    /// at the call `node` for the first typed argument that does not meet
    /// the first, its remedy the call with every argument cast to the one
    /// type holding them all; else D-LITERAL-RANGE at the first literal
    /// argument the one type does not hold.
    #[inline(never)]
    pub(crate) fn one_type_args(
        &mut self,
        node: Node<'a>,
        name: &str,
        args: &[ldh_syntax::ast::Arg<'a>],
        tys: &[Ty],
    ) {
        if name != "rand" && self.no_number_arg(name, args, tys) {
            return;
        }
        // An argument that is an `if` with no one type counts as each of
        // its values (operand_ifs.rs; review rv36 F9): (argument, value
        // expression, its type).
        let mut values: Vec<(usize, Option<Expr<'a>>, Ty)> = Vec::new();
        for (i, (a, t)) in args.iter().zip(tys).enumerate() {
            let arms = match (t, a.value()) {
                (t, Some(e)) if crate::operand_ifs::judged_by_value(t) => self.if_arms(e),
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
        for (i, (_, _, t)) in values.iter().enumerate() {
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
            let fix = one_type_fix(name, args, &values);
            let text = |j: usize| {
                args[values[j].0]
                    .value()
                    .map_or("", |e| e.syntax().text().trim())
            };
            let d = self.mixed_diagnostic(node, (text(lo), x), (text(hi), y), &fix);
            crate::shadow::judge_site(&mut self.out.diags, d);
            return;
        }
        // Every typed value meets the first, so their one type is their
        // fold: `fx` with `px` is `px`, wherever the `px` stands (04 ▸ 6;
        // review rv63 F2: a literal was held to the first typed argument,
        // so `max(f, 200.5, p)` refused 200.5 as no `fx`).
        let t0 = values
            .iter()
            .filter(|v| typed(&v.2))
            .map(|v| v.2.numeric().clone())
            .fold(t0, |acc, t| {
                crate::ty::arith(crate::ty::Arith::Add, &acc, &t)
                    .ok()
                    .filter(Ty::is_known)
                    .unwrap_or(acc)
            });
        let place = format!("an argument of {name}");
        for (_, e, t) in &values {
            let Some(e) = *e else { continue };
            match (&t0, t) {
                (Ty::Int(it), Ty::IntLit(v)) if !it.holds(*v) => {
                    self.literal_beside(e, *v, *it, &place);
                    return;
                }
                // An integer literal takes the fixed point too (review
                // rv64a F2: `max(f, 200)` checked clean).
                (Ty::Fx | Ty::Px, Ty::IntLit(v))
                    if crate::write::holds_int(&t0, *v) == Some(false) =>
                {
                    self.literal_beside_fixed(e, &t0, &place);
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

    /// D-TYPE-MISMATCH at the first argument of `name` that is no number (a
    /// `bool`, a `text`), as `+` words it (operator_rows.rs ▸ no_row),
    /// paired with the argument before it or, for the first, after it, as
    /// the elaborator pairs them (elab/min_max_n.rs ▸ no_number; review
    /// rv55 F2, F3). A vector is left to the arithmetic rows. True when
    /// reported.
    fn no_number_arg(&mut self, name: &str, args: &[ldh_syntax::ast::Arg<'a>], tys: &[Ty]) -> bool {
        let refused = |t: &Ty| {
            !matches!(
                t.numeric(),
                Ty::Int(_) | Ty::IntLit(_) | Ty::FixedLit | Ty::Fx | Ty::Px
            ) && !matches!(
                t,
                Ty::V2 | Ty::Vel2 | Ty::Unknown | Ty::Unit | Ty::Optional(_) | Ty::Tuple
            )
        };
        let Some(w) = tys.iter().position(refused) else {
            return false;
        };
        let p = if w == 0 { 1 } else { w - 1 };
        let (Some(wa), Some(pa), Some(pt)) = (args.get(w), args.get(p), tys.get(p)) else {
            return false;
        };
        let at = |a: &ldh_syntax::ast::Arg<'a>| a.value().map(|e| e.syntax());
        let (wrong, partner) = ((at(wa), &tys[w]), (at(pa), pt));
        let operands = if w == 0 {
            [wrong, partner]
        } else {
            [partner, wrong]
        };
        self.no_row(crate::ty::Arith::Add, false, name, operands)
    }
}

/// The remedy for `name(args)`, whose arguments' values (an `if`
/// argument's each, by argument index) are not one type: every argument
/// with a value that does not meet the one type holding them all cast to
/// it, an `if` cast whole, so following it checks clean (review rv34 F4:
/// `max(n, s, w)` cast only `n` and `s`; review rv40 F4: an `if`'s other
/// value was not counted).
fn one_type_fix<'a>(
    name: &str,
    args: &[ldh_syntax::ast::Arg<'a>],
    values: &[(usize, Option<Expr<'a>>, Ty)],
) -> String {
    let tys: Vec<&Ty> = values.iter().map(|v| &v.2).collect();
    let Some(one) = crate::operand_ifs::one_type(&tys) else {
        return String::new();
    };
    let mut note = String::new();
    let shown: Vec<String> = args
        .iter()
        .enumerate()
        .map(|(i, a)| {
            let of_arg: Vec<(Expr<'a>, Ty)> = values
                .iter()
                .filter(|v| v.0 == i)
                .filter_map(|v| Some((v.1?, v.2.clone())))
                .collect();
            let (needs, lossy) = crate::operand_ifs::casts_to(&of_arg, &one);
            if !needs {
                return side(a.value(), &None, true);
            }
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
pub(crate) fn joined(x: &Ty, y: &Ty) -> Ty {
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
