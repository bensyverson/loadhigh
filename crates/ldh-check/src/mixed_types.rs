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
/// (an `i8` into `fx`; a `u8`, `i8` or `i16` into `px`). Beside a scalar
/// `fx` the note offers px; beside a `vel2` it does not, since a `px`
/// scalar would make the product a `v2` (review rv34's suspected item).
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
        (false, true) if *f != Ty::Vel2 => " (interpreter-checked), or use px".to_owned(),
        (false, _) => " (interpreter-checked)".to_owned(),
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
/// stands. A cast that loses nothing (`lossless`) is written on the
/// operand's leaves, so `w - n * 2` becomes `w - (n as u16) * 2`, whose
/// product cannot overflow the `u8` the whole cast would keep (review rv34's
/// suspected item); a lossy one casts the operand whole.
fn side(e: Option<Expr<'_>>, to: &Option<String>, lossless: bool) -> String {
    match (to, e) {
        (Some(t), Some(e)) if lossless => leaves(e, t, 0),
        (Some(t), e) => cast_text(e, t),
        (None, e) => e.map_or(String::new(), |e| e.syntax().text().trim().to_owned()),
    }
}

/// How deep [`leaves`] goes before it casts what is left whole, so a deep
/// operand costs no deep recursion.
const LEAF_DEPTH: usize = 32;

/// `e` with each typed leaf cast to `to`, through the operators whose value
/// the widening does not change: `+ - * & | ^`, `/` and `%` into an integer
/// type (into fixed point they would keep a fraction the integer dropped),
/// unary minus and parentheses. A literal adapts and is left as written; a
/// wrap, a saturation, a complement, a shift and anything else is cast
/// whole, since widening its operands would change its value.
fn leaves(e: Expr<'_>, to: &str, depth: usize) -> String {
    use ldh_syntax::ast::{BinOp, UnOp};
    if depth >= LEAF_DEPTH {
        return cast_text(Some(e), to);
    }
    let fixed = matches!(to, "fx" | "px");
    // Whether a cast distributes over `b`'s operator.
    let distributes = |b: &ldh_syntax::ast::BinExpr<'_>| {
        b.op().is_some_and(|op| match op {
            BinOp::Add | BinOp::Sub | BinOp::Mul => true,
            BinOp::BitAnd | BinOp::BitOr | BinOp::BitXor => true,
            BinOp::Div | BinOp::Rem => !fixed,
            _ => false,
        })
    };
    match e {
        Expr::Literal(l) => l.0.text().trim().to_owned(),
        // Into parentheses only around an operation the cast distributes
        // over; `(n +% 1)` is cast whole, `((n +% 1) as u16)`.
        Expr::Paren(p) => match p.inner() {
            Some(i @ Expr::Binary(b)) if distributes(&b) => {
                format!("({})", leaves(i, to, depth + 1))
            }
            Some(i @ Expr::Paren(_)) => format!("({})", leaves(i, to, depth + 1)),
            _ => cast_text(Some(e), to),
        },
        Expr::Unary(u) if u.op() == Some(UnOp::Neg) => match u.operand() {
            Some(o) => format!("-{}", leaves(o, to, depth + 1)),
            None => cast_text(Some(e), to),
        },
        Expr::Binary(b) if distributes(&b) => {
            let (Some(l), Some(r), Some(op)) = (b.lhs(), b.rhs(), b.op_token()) else {
                return cast_text(Some(e), to);
            };
            let op = op.text(b.0.source);
            format!(
                "{} {op} {}",
                leaves(l, to, depth + 1),
                leaves(r, to, depth + 1)
            )
        }
        _ => cast_text(Some(e), to),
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
        let lossless = c.note.is_empty();
        let (l, r) = (side(lhs, &c.a, lossless), side(rhs, &c.b, lossless));
        let fix = format!("{}{}", join(&l, &r), c.note);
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
    /// D-TYPE-MISMATCH where `x op= e`'s operator has no row for the
    /// place's type `target` with the value's `v` (operator_rows.rs), the
    /// operator named as written, `+=`.
    #[inline(never)]
    fn compound_no_row(
        &mut self,
        a: ldh_syntax::ast::AssignStmt<'a>,
        op: crate::ty::Arith,
        target: &Ty,
        v: &Ty,
    ) -> bool {
        let op_text =
            a.0.tokens()
                .find(|t| ldh_syntax::ast::BinOp::of(t.kind).is_some())
                .map_or("=", |t| t.text(a.0.source));
        let place = a.place().map(|p| p.0);
        let value = a.value().map(|e| e.syntax());
        self.no_row(op, false, op_text, [(place, target), (value, v)])
    }

    /// `x op= e`, exactly `x = x op e` (rulings ▸ Fifty-second round 4
    /// (7)): D-MIXED-TYPES where `x`'s type `target` and `e`'s `v` do not
    /// meet, remedy `e` cast to the place's type (interpreter-checked where
    /// that may not hold it, `x -= n as u8`); and, in its second wording,
    /// where they meet in another type than the place's (`f += p` is a
    /// `px`, `f` an `fx`). A literal the place's type does not hold is
    /// D-LITERAL-RANGE, and a vector beside a scalar under `+` or `-`
    /// D-TYPE-MISMATCH, as in `x op e`.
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
        if !crate::binary::is_bitwise(op) && self.compound_no_row(a, arith_op, target, v) {
            return;
        }
        let stmt = a.0.text().trim();
        // The operator as written, `+=`, from its token: the statement's
        // text past the place need not be followed by a space (review rv34
        // F1: `w+=n`).
        let op_text =
            a.0.tokens()
                .find(|t| BinOp::of(t.kind).is_some())
                .map_or("=", |t| t.text(a.0.source));
        let (p, e) = (place.0.text().trim(), value.syntax().text().trim());
        // The value cast whole, parenthesized where it is an operation
        // (review rv34 F2: `f += p + p as fx` casts only the last `p`).
        let whole = |to: &str| match value {
            Expr::Binary(_) | Expr::Unary(_) | Expr::Cast(_) | Expr::If(_) | Expr::Is(_) => {
                format!("({e}) as {to}")
            }
            _ => format!("{e} as {to}"),
        };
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
                let fix = match (&to, v.numeric()) {
                    // A fixed-point value into an integer place: `as`
                    // floors, so both conversions are named, or the literal
                    // written as an integer (question 213; review rv36 F6:
                    // `n += 0.5 as u8` checked clean and added 0).
                    (Ty::Int(t), Ty::Fx | Ty::Px) => format!(
                        "{p} {op_text} round({e}) as {t}, or {p} {op_text} {} to floor",
                        whole(&t.to_string())
                    ),
                    _ => format!("{p} {op_text} {}{note}", whole(&to.to_string())),
                };
                let mut d = self.mixed_diagnostic(a.0, (p, place_ty), (e, v.numeric()), &fix);
                if let (Ty::Int(_), Ty::FixedLit) = (&to, v.numeric()) {
                    d = d.with_remedy(crate::mismatch::literal_remedy(e));
                }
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
                    format!("write {p} {op_text} {} (interpreter-checked)", whole(&want))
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
            // A literal the place's type does not hold (review rv34 F3:
            // `n += 300` is `n = n + 300`, D-LITERAL-RANGE).
            Err(crate::ty::ArithError::LiteralRange { value: lit, ty, .. }) => {
                self.literal_beside(value, lit, ty, &format!("an operand of {op_text}"));
            }
            Err(crate::ty::ArithError::FixedLiteralRange { ty, .. }) => {
                self.literal_beside_fixed(value, &ty, &format!("an operand of {op_text}"));
            }
            // A bitwise operator's vector operand is refused as not an
            // integer (write.rs ▸ assign).
            Err(crate::ty::ArithError::VectorOperand { left, want, got })
                if !crate::binary::is_bitwise(op) =>
            {
                // A vector added to a number place: the value is what is
                // wrong, since the place's type stays.
                let (want, got) = if left {
                    (Some(place_ty.clone()), v.numeric().clone())
                } else {
                    (want, got)
                };
                let shown = if left { "*" } else { op_text };
                let fix = crate::arith_refusals::vector_remedy(shown, (e, p), false, &want);
                self.vector_operand(value, op_text, (want.as_ref(), &got), fix);
            }
            _ => {}
        }
    }
}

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
            let fix = one_type_fix(name, args, tys);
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

/// The one type two numeric types `x` and `y` meet in, as [`casts`] makes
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

/// A type as the message names it: a literal's by its kind.
fn shown(t: &Ty) -> String {
    match t {
        Ty::IntLit(_) => "an integer literal".to_owned(),
        t => t.to_string(),
    }
}
