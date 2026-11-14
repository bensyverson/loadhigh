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
pub(crate) fn to_fixed(int: IntTy, f: &Ty) -> (String, String) {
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

impl<'a> Checker<'a, '_> {}

impl<'a> Checker<'a, '_> {}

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
