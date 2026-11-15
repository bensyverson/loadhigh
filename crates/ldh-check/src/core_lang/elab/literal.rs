//! Literals as synthesized (design part 12 ▸ Typing, Literals): a number
//! carries its value and waits for its context; `true`, `false` and a
//! string are typed at once. [`Elab::settle`] gives a literal no context
//! typed its default (03:17).

use ldh_diag::Code;
use ldh_ir::ast::{Expr as Typed, ExprKind as TKind, Glyphs, Origin, Type};
use ldh_syntax::ast::LitKind;
use ldh_tables::{Scalar, Value};

use super::work::Fixed;
use super::{Elab, Lit, Val};

impl<'a> Elab<'a, '_> {
    #[inline(never)]
    pub(super) fn literal(&mut self, kind: LitKind, text: &str, origin: Origin) -> Val {
        let typed = |ty: Type, kind: TKind| Val::Typed(Typed { ty, origin, kind });
        let lit = |lit: Lit| Val::Lit { lit, origin };
        match kind {
            // An integer no i64 holds is held by no type either: i64::MAX,
            // which every type refuses (expr.rs ▸ literal).
            LitKind::Int => lit(Lit::Int(crate::expr::parse_int(text).unwrap_or(i64::MAX))),
            LitKind::Fixed => match Fixed::of(text) {
                Some(f) => lit(Lit::Fixed(f)),
                None => {
                    let why = self.defect(origin, format!("a fixed-point literal {text:?}"));
                    Val::unknown(origin, why)
                }
            },
            LitKind::None => lit(Lit::None),
            LitKind::True | LitKind::False => typed(
                Type::BOOL,
                TKind::Const(Value::new(i64::from(kind == LitKind::True), Scalar::Bool)),
            ),
            LitKind::String | LitKind::Char => typed(Type::Text, TKind::Text(text_glyphs(text))),
            LitKind::Back => self.not_yet_back(origin),
        }
    }

    /// `back`, the menu's `Choice.Back`: a construction, the next leaf's.
    fn not_yet_back(&mut self, origin: Origin) -> Val {
        let why = self.defect(origin, "not yet elaborated: a construction".to_owned());
        Val::unknown(origin, why)
    }

    /// `v` given its default where no context typed it: an integer
    /// literal `u8`, or the smallest type holding it past `u8`, a
    /// fixed-point one `fx` (03:17); `none` has none, D-ANNOTATION-NEEDED
    /// (03 ▸ Inference rule 5).
    pub fn settle(&mut self, v: Val) -> Val {
        let (lit, origin) = match v {
            Val::Lit { lit, origin } => (lit, origin),
            Val::Pending(p) => return self.settle_pending(*p),
            Val::Set(s) => return self.settle_set(*s),
            v => return v,
        };
        match lit {
            Lit::Int(_) | Lit::Not(_) => {
                let x = lit.int().expect("an integer literal");
                match int_holding(x, false) {
                    Some(s) => const_of(x, s, origin),
                    None => self.int_out_of_range(x, None, origin, "a value no context types"),
                }
            }
            Lit::Exact(r) => self.settle(Val::Lit {
                lit: Lit::Fixed(r.fixed()),
                origin,
            }),
            Lit::Fixed(f) if f.fits(Scalar::Fx) => self.fixed_into(f, Scalar::Fx, origin, "fx"),
            Lit::Fixed(_) => {
                self.fixed_out_of_range(Scalar::Fx, origin, "a value no context types")
            }
            Lit::None => {
                let example = self.none_example();
                let d = self.catalog(
                    Code::AnnotationNeeded,
                    origin,
                    &[
                        ("name", "none"),
                        ("why", "nothing here expects a type"),
                        ("example", &example),
                    ],
                );
                let why = self.report(d);
                Val::unknown(origin, why)
            }
        }
    }
}

/// Integer literal `x` as a constant of integer type `s`, which holds it.
pub(super) fn const_of(x: i64, s: Scalar, origin: Origin) -> Val {
    Val::Typed(Typed {
        ty: Type::Scalar(s),
        origin,
        kind: TKind::Const(Value::new(x, s)),
    })
}

/// The smallest integer type holding `x`: unsigned when `x` is not
/// negative (literal_locals.rs ▸ int_holding), unsigned only where
/// `unsigned`.
pub(super) fn int_holding(x: i64, unsigned: bool) -> Option<Scalar> {
    let widths: &[Scalar] = if x >= 0 || unsigned {
        &[Scalar::U8, Scalar::U16, Scalar::U32]
    } else {
        &[Scalar::I8, Scalar::I16, Scalar::I32]
    };
    widths
        .iter()
        .copied()
        .find(|s| (s.lo()..=s.hi()).contains(&x))
}

/// A string or character literal's glyphs: its quotes off and its escapes
/// read (glyphs.rs). A raw `"""…"""` string has no escapes and is not
/// composed (02 ▸ Literals).
fn text_glyphs(text: &str) -> Glyphs {
    let t = text.trim();
    if let Some(raw) = t.strip_prefix("\"\"\"") {
        return Glyphs::plain(raw.strip_suffix("\"\"\"").unwrap_or(raw));
    }
    let inner = t
        .strip_prefix(['"', '\''])
        .and_then(|t| t.strip_suffix(['"', '\'']))
        .unwrap_or(t);
    crate::glyphs::glyphs(inner)
}
