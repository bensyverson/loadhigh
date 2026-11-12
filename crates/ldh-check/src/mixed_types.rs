//! D-MIXED-TYPES (rulings ▸ Fifty-second round 2 and 4 (2), question 384;
//! 04 §6, the result table): two different numeric types meet, and the
//! remedy writes the cast that loses nothing, each operand kept where it
//! stands, so following it gives the value the retired rows gave. Of one
//! signedness the narrower side widens; of mixed signedness both sides
//! become the smallest signed type holding both (only the unsigned side
//! where the signed one already holds it); a `u32` with a signed type
//! converts to `i32`, interpreter-checked; an integer beside fixed point
//! (or a vector, by its component) becomes that fixed point, exact where
//! the integer's type fits it.

use ldh_diag::{Code, Diagnostic};
use ldh_syntax::ast::{Expr, Node};

use crate::check::Checker;
use crate::ty::{IntTy, Ty, component};

/// What the remedy casts each side to (None: left as it stands), and what
/// it says after the expression.
#[derive(Debug, Default)]
pub(crate) struct Casts {
    pub a: Option<String>,
    pub b: Option<String>,
    pub note: String,
}

/// The casts that make `a` and `b`, two numeric types that do not meet,
/// one type.
pub(crate) fn casts(a: &Ty, b: &Ty) -> Casts {
    match (a, b) {
        (Ty::Int(x), Ty::Int(y)) => ints(*x, *y),
        (Ty::Int(x), f) => {
            let (to, note) = to_fixed(*x, f);
            Casts {
                a: Some(to),
                b: None,
                note,
            }
        }
        (f, Ty::Int(y)) => {
            let (to, note) = to_fixed(*y, f);
            Casts {
                a: None,
                b: Some(to),
                note,
            }
        }
        _ => Casts::default(),
    }
}

fn ints(x: IntTy, y: IntTy) -> Casts {
    let name = |t: IntTy| Some(t.to_string());
    if x.signed == y.signed || x.fits_in(y) || y.fits_in(x) {
        return if x.fits_in(y) {
            Casts {
                a: name(y),
                ..Casts::default()
            }
        } else {
            Casts {
                b: name(x),
                ..Casts::default()
            }
        };
    }
    let both = [IntTy::I16, IntTy::I32]
        .into_iter()
        .find(|t| x.fits_in(*t) && y.fits_in(*t));
    let (t, note) = match both {
        Some(t) => (t, String::new()),
        None => (IntTy::I32, " (interpreter-checked)".to_owned()),
    };
    Casts {
        a: (x != t).then(|| t.to_string()),
        b: (y != t).then(|| t.to_string()),
        note,
    }
}

/// The fixed point an integer beside `f` (a fixed-point type or literal, or
/// a vector) becomes, and the remedy's note: none where it converts exactly
/// (an `i8` into `fx`; a `u8`, `i8` or `i16` into `px`).
fn to_fixed(int: IntTy, f: &Ty) -> (String, String) {
    let fx = matches!(f, Ty::Fx | Ty::FixedLit | Ty::Vel2);
    let to = if fx { Ty::Fx } else { component(f) };
    let exact = if fx {
        int.fits_in(IntTy::I8)
    } else {
        int.fits_in(IntTy::I16)
    };
    let note = match (exact, fx) {
        (true, _) => String::new(),
        (false, true) => " (interpreter-checked), or use px".to_owned(),
        (false, false) => " (interpreter-checked)".to_owned(),
    };
    (to.to_string(), note)
}

/// `e` cast to `to`, parenthesized whole where it is an operation.
pub(crate) fn cast_text(e: Option<Expr<'_>>, to: &str) -> String {
    let Some(e) = e else { return String::new() };
    let text = e.syntax().text().trim();
    match e {
        Expr::Binary(_) | Expr::Unary(_) | Expr::Cast(_) | Expr::If(_) | Expr::Is(_) => {
            format!("(({text}) as {to})")
        }
        _ => format!("({text} as {to})"),
    }
}

/// An operand as the remedy writes it: cast where `to` says, else as it
/// stands.
fn side(e: Option<Expr<'_>>, to: &Option<String>) -> String {
    match to {
        Some(t) => cast_text(e, t),
        None => e.map_or(String::new(), |e| e.syntax().text().trim().to_owned()),
    }
}

impl<'a> Checker<'a, '_> {
    /// D-MIXED-TYPES at `at`, whose operands `lhs` (of type `a`) and `rhs`
    /// (of type `b`) do not meet; `join` writes the remedy's expression
    /// from the two sides as cast.
    #[inline(never)]
    pub(crate) fn mixed_types(
        &mut self,
        at: Node<'a>,
        (lhs, a): (Option<Expr<'a>>, &Ty),
        (rhs, b): (Option<Expr<'a>>, &Ty),
        join: &dyn Fn(&str, &str) -> String,
    ) {
        let c = casts(a, b);
        let fix = format!("{}{}", join(&side(lhs, &c.a), &side(rhs, &c.b)), c.note);
        let text = |e: Option<Expr<'a>>| e.map_or("", |e| e.syntax().text().trim());
        let d = self.mixed_diagnostic(at, (text(lhs), a), (text(rhs), b), &fix);
        self.out.diags.push(d);
    }

    /// D-MIXED-TYPES's diagnostic at `at`, with the remedy `write {fix}`.
    pub(crate) fn mixed_diagnostic(
        &self,
        at: Node<'a>,
        (lhs, a): (&str, &Ty),
        (rhs, b): (&str, &Ty),
        fix: &str,
    ) -> Diagnostic {
        let (start, end) = at.range();
        self.diagnostic(
            Code::MixedTypes,
            start,
            end,
            &[
                ("expr", at.text().trim()),
                ("a_ty", &shown(a)),
                ("a", lhs),
                ("b_ty", &shown(b)),
                ("b", rhs),
                ("fix", fix),
            ],
        )
    }
}

impl<'a> Checker<'a, '_> {
    /// `x op= e`, exactly `x = x op e` (rulings ▸ Fifty-second round 4
    /// (7)): D-MIXED-TYPES where `x`'s type `target` and `e`'s `v` do not
    /// meet, remedy `e` cast to the place's type (interpreter-checked where
    /// that may not hold it, `x -= n as u8`); and, in its second wording,
    /// where they meet in another type than the place's (`f += p` is a
    /// `px`, `f` an `fx`). A literal out of the place's range is reported
    /// where it is typed against the place.
    #[inline(never)]
    pub(crate) fn compound_types(
        &mut self,
        a: ldh_syntax::ast::AssignStmt<'a>,
        op: ldh_syntax::ast::BinOp,
        target: &Ty,
        v: &Ty,
    ) {
        use ldh_syntax::ast::BinOp;
        let arith_op = match op {
            BinOp::SatAdd | BinOp::SatSub => crate::ty::Arith::Saturating,
            op => match crate::binary::arith_of(op) {
                Some(o) => o,
                None => return,
            },
        };
        let (Some(place), Some(value)) = (a.place(), a.value()) else {
            return;
        };
        let place_ty = target.numeric();
        let stmt = a.0.text().trim();
        let op_text = stmt
            .strip_prefix(place.0.text().trim())
            .and_then(|s| s.split_whitespace().next())
            .unwrap_or("=");
        let (p, e) = (place.0.text().trim(), value.syntax().text().trim());
        match crate::ty::arith(arith_op, place_ty, v) {
            Err(crate::ty::ArithError::Mixed { .. }) => {
                let to = if crate::ty::scaled(place_ty) {
                    component(place_ty)
                } else {
                    place_ty.clone()
                };
                let checked = match (&to, v.numeric()) {
                    (Ty::Int(t), Ty::Int(f)) => !f.fits_in(*t),
                    (t, Ty::Int(f)) => !to_fixed(*f, t).1.is_empty(),
                    _ => true,
                };
                let note = if checked {
                    " (interpreter-checked)"
                } else {
                    ""
                };
                let cast = match value {
                    Expr::Binary(_) | Expr::Unary(_) | Expr::Cast(_) | Expr::If(_) => {
                        format!("({e}) as {to}")
                    }
                    _ => format!("{e} as {to}"),
                };
                let fix = format!("{p} {op_text} {cast}{note}");
                let d = self.mixed_diagnostic(a.0, (p, place_ty), (e, v.numeric()), &fix);
                self.out.diags.push(d);
            }
            Ok(got) if got.is_known() && got != *place_ty => {
                let want = place_ty.to_string();
                let article = if want.starts_with(['a', 'e', 'i', 'o', 'f']) {
                    "an"
                } else {
                    "a"
                };
                let got_s = got.to_string();
                let remedy = if crate::ty::scaled(place_ty) {
                    format!("add a {want} to {p}, or make {p} a {got_s}")
                } else {
                    format!("write {p} {op_text} {e} as {want} (interpreter-checked)")
                };
                let d = self
                    .also_diagnostic(
                        Code::MixedTypes,
                        a.0,
                        &[
                            ("expr", stmt),
                            ("got", &got_s),
                            ("place", p),
                            ("article", article),
                            ("want", &want),
                            ("fix", ""),
                        ],
                    )
                    .with_remedy(remedy);
                self.out.diags.push(d);
            }
            _ => {}
        }
    }
}

impl<'a> Checker<'a, '_> {
    /// `min`, `max`, `clamp` and `rand` take one type for every argument,
    /// literals adapting (rulings ▸ Fifty-second round 4 (6)): D-MIXED-TYPES
    /// at the call `node` for the first typed argument that does not meet
    /// the first, its remedy the call with the cast written; else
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
        let typed = |t: &Ty| matches!(t.numeric(), Ty::Int(_) | Ty::Fx | Ty::Px);
        let Some(first) = tys.iter().position(typed) else {
            return;
        };
        let t0 = tys[first].numeric();
        for (i, t) in tys.iter().enumerate() {
            if i == first || !matches!(t.numeric(), Ty::Int(_) | Ty::Fx | Ty::Px | Ty::FixedLit) {
                continue;
            }
            let (x, y) = if i < first {
                (t.numeric(), t0)
            } else {
                (t0, t.numeric())
            };
            if crate::ty::arith(crate::ty::Arith::Add, x, y).is_ok() {
                continue;
            }
            let (lo, hi) = (i.min(first), i.max(first));
            let c = casts(x, y);
            let shown_args: Vec<String> = args
                .iter()
                .enumerate()
                .map(|(j, a)| {
                    let to = match j {
                        _ if j == lo => &c.a,
                        _ if j == hi => &c.b,
                        _ => &None,
                    };
                    side(a.value(), to)
                })
                .collect();
            let fix = format!("{name}({}){}", shown_args.join(", "), c.note);
            let text = |j: usize| args[j].value().map_or("", |e| e.syntax().text().trim());
            let d = self.mixed_diagnostic(node, (text(lo), x), (text(hi), y), &fix);
            self.out.diags.push(d);
            return;
        }
        let Ty::Int(it) = t0 else { return };
        for (a, t) in args.iter().zip(tys) {
            if let (Ty::IntLit(v), Some(e)) = (t, a.value())
                && !it.holds(*v)
            {
                self.literal_beside(e, *v, *it, &format!("an argument of {name}"));
                return;
            }
        }
    }
}

/// A type as the message names it: a literal's by its kind.
fn shown(t: &Ty) -> String {
    match t {
        Ty::IntLit(_) => "an integer literal".to_owned(),
        t => t.to_string(),
    }
}
