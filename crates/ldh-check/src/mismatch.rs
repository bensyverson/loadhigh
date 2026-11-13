//! D-TYPE-MISMATCH (rulings ▸ Twenty-fourth round 3; 08): a value of one
//! kind of type where another is expected, in an assignment or an argument.
//! Numbers among themselves are D-NARROWING's and D-MIXED-WIDTH's, and an
//! optional where a reference is wanted is D-OPTIONAL-UNCHECKED's (the flow
//! walk's for a name, optional_escapes.rs ▸ optional_reference_escapes for a
//! pool subscript or a chain), so neither is a mismatch here; an Unknown
//! side never is (03 ▸ Inference, rule 4). The
//! fix is attached only where `as` keeps every value (08 ▸ Style guide 5).

use ldh_diag::{Code, Diagnostic};
use ldh_syntax::ast::{BinOp, Expr};

use crate::check::Checker;
use crate::symbols::Def;
use crate::ty::{IntTy, Ty};

/// How a mismatch may be repaired.
pub(crate) enum Repair {
    /// `e as T` keeps every value: a `bool` to an integer.
    ExactAs(IntTy),
    /// Only the author can say: the remedy alone.
    Remedy,
    /// Two arrays of different lengths, which `as` cannot convert.
    Length,
    /// A fixed-point value where integer type `t` is expected (rulings ▸
    /// Forty-seventh round 12, question 213): `as` floors (04 §6), so the
    /// remedy names rounding and flooring and the suggestion rounds; a
    /// fixed-point literal's remedy is to write an integer.
    Rounded(IntTy),
    /// A `v2` where a `vel2` is expected: each component converts, `as fx`
    /// (interpreter-checked), since no `as` converts a vector.
    Components,
}

/// D-TYPE-MISMATCH's remedy for two arrays of different lengths (08's
/// wording for that case).
const LENGTH_REMEDY: &str = "use an array of the expected length, or change the declaration";

impl<'a> Checker<'a, '_> {
    /// Whether a value of type `got` cannot stand where `want` is expected,
    /// and how to repair it; None when it can, or when either is not known.
    pub fn mismatch(&self, want: &Ty, got: &Ty) -> Option<Repair> {
        use Ty::*;
        let numeric = |t: &Ty| matches!(t, Int(_) | IntLit(_) | FixedLit | Fx | Px);
        match (want, got) {
            (Unknown, _) | (_, Unknown) | (Unit, _) | (_, Unit) => None,
            (Optional(w), Optional(g)) => self.mismatch(w, g),
            (Optional(w), g) => self.mismatch(w, g),
            // An optional reference of another kind than the one expected
            // is that mismatch; of the same kind it is D-OPTIONAL-UNCHECKED
            // (optional_escapes.rs ▸ optional_reference_escapes; rulings ▸
            // Seventy-eighth round 2), as the elaborator reads it.
            (Kind(_) | Protocol(_), Optional(g)) if g.is_actor_ref() => self.mismatch(want, g),
            (_, Optional(_)) => None,
            // A typed index is made by a literal in range (checked by
            // check_value), a binder or a cast, never by another index or
            // a plain number (03 ▸ Arrays); elsewhere it is a `u8`.
            (Index(a, _), Index(b, _)) => (a != b).then_some(Repair::Remedy),
            (Index(..), IntLit(_)) => None,
            (Index(..), _) => Some(Repair::Remedy),
            (w, Index(..)) => self.mismatch(w, got.numeric()),
            // A row likewise, made by a row name, a pair binder or a cast,
            // and never by a literal (rulings ▸ Forty-eighth round 21).
            (Row(a, _), Row(b, _)) => (a != b).then_some(Repair::Remedy),
            (Row(..), _) => Some(Repair::Remedy),
            // Where its record is expected a row stands for the row it
            // names, copied (03 ▸ Records: a ROM record copies into RAM).
            (Record(r), Row(t, _))
                if self.syms.tables.get(t.as_str()).is_some_and(|s| s.row == r) =>
            {
                None
            }
            (w, Row(..)) => self.mismatch(w, got.numeric()),
            (Tile(a), Tile(b)) => (a != b).then_some(Repair::Remedy),
            // A map handle of one tileset stands where any map is expected;
            // nothing proves a bare `map` holds the tileset a `T.Map` needs
            // (rulings ▸ Sixty-seventh round 9).
            (Map(a), Map(b)) => (a != b).then_some(Repair::Remedy),
            (Asset(crate::ty::AssetKind::Map), Map(_)) => None,
            // unit4 (leaf hMtGeg) integration arm: a frame or an animation
            // of another sprite (03 ▸ Asset handles).
            (Frame(a), Frame(b)) | (Anim(a), Anim(b)) => (a != b).then_some(Repair::Remedy),
            (Int(t), Bool) => Some(Repair::ExactAs(*t)),
            (Int(t), Fx | Px | FixedLit) => Some(Repair::Rounded(*t)),
            (w, g) if numeric(w) && numeric(g) => None,
            (Enum(a), Enum(b))
            | (Union(a), Union(b))
            | (Record(a), Record(b))
            | (Kind(a), Kind(b)) => (a != b).then_some(Repair::Remedy),
            (Protocol(p), Kind(k)) => (!self.conforms(k, p)).then_some(Repair::Remedy),
            (Protocol(a), Protocol(b)) => (a != b && a != "Actor").then_some(Repair::Remedy),
            (Asset(a), Asset(b)) => (a != b).then_some(Repair::Remedy),
            // Two arrays of different lengths, at any level of nesting; a
            // length the checker does not know is compared with none. Then
            // their elements, as a value is judged (review rv58 F6:
            // `cave.Map[2]` into `forest.Map[2]` was clean), but repaired
            // by the author alone, since no `as` converts an array; numbers
            // among themselves stay unjudged, as above.
            (Array(w, n), Array(g, m)) => match (n, m) {
                (Some(n), Some(m)) if n != m => Some(Repair::Length),
                _ => match self.mismatch(w, g)? {
                    Repair::Length => Some(Repair::Length),
                    _ => Some(Repair::Remedy),
                },
            },
            (Array(..) | Ring(..), _) | (_, Array(..) | Ring(..)) => None,
            // A `vel2` widens into a `v2` as `fx` into `px`; a `v2` into a
            // `vel2` would drop each component's high bits, and no `as`
            // converts a vector (04 §6; review rv36 F3: `vel = pos` checked
            // clean and kept the low bits).
            (V2, Vel2) => None,
            (Vel2, V2) => Some(Repair::Components),
            (w, g) if same_kind(w, g) => None,
            _ => Some(Repair::Remedy),
        }
    }

    /// Whether kind `k` conforms to protocol `p`; every kind conforms to
    /// the root `Actor`.
    fn conforms(&self, k: &str, p: &str) -> bool {
        p == "Actor"
            || self
                .syms
                .kinds
                .get(k)
                .is_some_and(|s| s.conforms.contains(&p))
    }

    /// Reports D-TYPE-MISMATCH when `got`, the type of `e`, cannot stand in
    /// `place` (`local n`, `argument n of step`), which expects `want`. True
    /// when reported.
    pub fn check_mismatch(&mut self, want: &Ty, got: &Ty, e: Expr<'a>, place: &str) -> bool {
        // A literal where a typed index is expected must be in range, here
        // as in check_value: an argument, a payload, a construction and a
        // return come this way (review rv18 F1).
        if let (Ty::Index(arr, _), Ty::IntLit(x)) = (want, got) {
            return self.index_literal_reported(arr, *x, e, place);
        }
        if self.optional_reference_escapes(want, got, e) {
            return true;
        }
        // `none` is no value of a type that is not optional (03 ▸
        // Optional references; review rv58 F9: `bg.pal = none`, a plain
        // palette, was clean). `none` itself types Unknown here.
        let none = is_none(e) && !matches!(want, Ty::Optional(_) | Ty::Unknown | Ty::Unit);
        let repair = match self.mismatch(want, got) {
            Some(r) => r,
            None if none => Repair::Remedy,
            None => return false,
        };
        let text = e.syntax().text();
        let (start, end) = e.syntax().range();
        let want_text = want.to_string();
        let got_text = if none {
            "none".to_owned()
        } else {
            got.to_string()
        };
        let mut d = self.diagnostic(
            Code::TypeMismatch,
            start,
            end,
            &[
                ("want", &want_text),
                ("place", place),
                ("got", &got_text),
                ("expr", text),
            ],
        );
        if let Repair::Length = repair {
            d = d.with_remedy(LENGTH_REMEDY);
        } else if let Repair::Components = repair {
            d = d.with_remedy(components_remedy(e));
        } else if let Repair::Rounded(t) = repair {
            d = self.rounded(d, t, got, e);
        } else if let Repair::Remedy = repair
            && !self.as_converts(want, got)
        {
            // Question 151: "convert it (as)" sent the author to a cast
            // that is refused.
            d = d.with_remedy(format!(
                "write a value of {want_text}, or change the declaration"
            ));
        } else if let Repair::ExactAs(t) = repair
            && !self.stands_alone(e)
        {
            let operand = if binds_tighter_than_as(e) {
                text.to_owned()
            } else {
                format!("({text})")
            };
            d = d
                .with_fix(
                    self.parse.span(start, end),
                    text,
                    format!("{operand} as {t}"),
                )
                .expect("D-TYPE-MISMATCH is fixable where the conversion is exact");
        }
        crate::shadow::judge_site(&mut self.out.diags, d);
        true
    }

    /// D-TYPE-MISMATCH at `value`, the literal `none`, as the operand of
    /// compound assignment `op` (written `op_text`, `+=`) to a place of
    /// type `target` that is not optional (review rv60 F3): `x op= none` is
    /// `x = x op none`, so the operand is expected as `x`'s type, a scaled
    /// vector's component, or a shift's unsigned count (with
    /// none_operand.rs's remedy: no `as` makes `none` a count), worded as
    /// the elaborator words the operand. True when reported.
    #[inline(never)]
    pub fn compound_none(
        &mut self,
        (op, op_text): (BinOp, &str),
        target: &Ty,
        value: Expr<'a>,
    ) -> bool {
        if matches!(target, Ty::Optional(_) | Ty::Unknown | Ty::Unit) {
            return false;
        }
        // Each `none` among an `if`'s literal values too (review rv64b F5:
        // `m += (if b { none } else { 1 })` was accepted).
        let nones = self.literal_nones(value);
        if nones.is_empty() {
            return false;
        }
        if matches!(op, BinOp::Shl | BinOp::Shr) {
            let place = format!("count of {op_text}");
            for none in nones {
                self.none_words(
                    none,
                    ("an unsigned integer", &place),
                    crate::none_operand::NONE_AS_COUNT,
                );
            }
            return true;
        }
        let scales = matches!(op, BinOp::Mul | BinOp::WrapMul | BinOp::Div);
        let want = match target {
            Ty::V2 if scales => Ty::Px,
            Ty::Vel2 if scales => Ty::Fx,
            t => t.clone(),
        };
        let place = format!("operand of {op_text}");
        for none in nones {
            self.check_mismatch(&want, &Ty::Unknown, none, &place);
        }
        true
    }

    /// `d`, for fixed-point `e` of type `got` where integer type `t` is
    /// expected, with its remedy: a literal's is an integer, its own value
    /// rounded half away from zero as `round` rounds (04 §6); a value's
    /// names `round(e) as t` and `e as t`, which floors, and suggests the
    /// first (08 ▸ Style guide 5: it chooses behavior, so it is no fix),
    /// except where `e` may stand only alone, as a proc call does.
    #[inline(never)]
    pub(crate) fn rounded(&self, d: Diagnostic, t: IntTy, got: &Ty, e: Expr<'a>) -> Diagnostic {
        let text = e.syntax().text();
        if *got == Ty::FixedLit {
            return d.with_remedy(literal_remedy(text.trim(), t));
        }
        let fixed = got.to_string();
        if self.stands_alone(e) {
            let article = if fixed == "fx" { "an" } else { "a" };
            return d.with_remedy(format!(
                "keep {} in {article} {fixed} local, then write round(v) as {t}, \
                 or v as {t} to floor",
                text.trim()
            ));
        }
        let shown = text.trim();
        let floor = if binds_tighter_than_as(e) {
            shown.to_owned()
        } else {
            format!("({shown})")
        };
        let (start, end) = e.syntax().range();
        // A parenthesized value's own parentheses are round's: `round(f)`,
        // not `round((f))`.
        let round = |v: &str| {
            if matches!(e, Expr::Paren(_)) {
                format!("round{v}")
            } else {
                format!("round({v})")
            }
        };
        d.with_remedy(format!(
            "write {} as {t}, or {floor} as {t} to floor",
            round(shown)
        ))
        .with_suggestion(
            self.parse.span(start, end),
            text,
            format!("{} as {t}", round(text)),
        )
        .expect("D-TYPE-MISMATCH takes a suggestion")
    }

    /// Whether some `e as T` turns a `got` into a `want` (03 ▸ Numbers:
    /// among numbers, a `bool` to a number, an integer to an enum or a
    /// table row). Erring toward yes keeps the conversion remedy, which
    /// was the only one before question 151.
    fn as_converts(&self, want: &Ty, got: &Ty) -> bool {
        let int = |t: &Ty| matches!(t, Ty::Int(_) | Ty::IntLit(_));
        let number = |t: &Ty| {
            matches!(
                t,
                Ty::Int(_) | Ty::IntLit(_) | Ty::FixedLit | Ty::Fx | Ty::Px
            )
        };
        match (want, got) {
            (Ty::Optional(w), g) => self.as_converts(w, g),
            (Ty::Index(..), g) => number(g) || matches!(g, Ty::Index(..)),
            (w, Ty::Index(..) | Ty::Row(..)) => self.as_converts(w, got.numeric()),
            (Ty::Row(..), g) => number(g),
            (w, g) if number(w) => number(g) || matches!(g, Ty::Bool | Ty::Enum(_)),
            (Ty::Enum(_), g) => int(g),
            (Ty::Record(r), g) => int(g) && self.syms.tables.values().any(|t| t.row == r),
            _ => false,
        }
    }

    /// `e` may stand only as a whole right-hand side, so `e as T` would not
    /// be legal: an `await` does not parse inside an expression, and a proc
    /// or task call there is D-PROC-IN-EXPRESSION or D-TASK-WITHOUT-AWAIT
    /// (03 ▸ Callables). The `as` fix is withheld there.
    fn stands_alone(&self, e: Expr<'a>) -> bool {
        match e {
            Expr::Await(_) => true,
            Expr::Call(c) => match c.callee() {
                Some(Expr::Name(n)) => n.name().is_some_and(|n| {
                    self.local(n.text).is_none()
                        && matches!(self.syms.def(n.text), Some(Def::Proc | Def::Task))
                }),
                _ => false,
            },
            _ => false,
        }
    }
}

/// D-TYPE-MISMATCH's remedy for fixed-point literal `lit` where integer
/// type `t` is expected: an integer, naming the one `lit` rounds to where
/// `lit` is a single literal, or where `t` cannot hold that one, the
/// nearest it holds (review rv37 F10: `255.5` in a `u8` rounded to 256).
pub(crate) fn literal_remedy(lit: &str, t: IntTy) -> String {
    match crate::write::rounded_integer(lit) {
        Some(n) if (t.min()..=t.max()).contains(&n) => {
            format!("write an integer: {lit} rounds to {n}")
        }
        Some(n) => format!(
            "write an integer {t} holds: {lit} rounds to {n}, beyond {t}; the nearest is {}",
            n.clamp(t.min(), t.max())
        ),
        None => "write an integer".to_owned(),
    }
}

/// D-TYPE-MISMATCH's remedy for `v2` value `e` where a `vel2` is expected:
/// each component converted, `(pos.x as fx, pos.y as fx)`, through a local
/// where `e` is no name or field.
fn components_remedy(e: Expr<'_>) -> String {
    let text = e.syntax().text().trim();
    if matches!(e, Expr::Name(_) | Expr::Field(_)) {
        format!(
            "write ({text}.x as fx, {text}.y as fx) (interpreter-checked), \
             or change the declaration to v2"
        )
    } else {
        "keep the value in a v2 local v, then write (v.x as fx, v.y as fx) \
         (interpreter-checked), or change the declaration to v2"
            .to_owned()
    }
}

/// Whether `e` is the literal `none`.
pub(crate) fn is_none(e: Expr<'_>) -> bool {
    matches!(e, Expr::Literal(l) if l.kind() == ldh_syntax::ast::LitKind::None)
}

/// Two types of one kind that `mismatch` does not compare further.
fn same_kind(a: &Ty, b: &Ty) -> bool {
    std::mem::discriminant(a) == std::mem::discriminant(b)
}

/// `e as T` reads `e` whole, with no parentheses: a postfix or primary
/// expression (02 and ldh-syntax: `as` binds below postfix and unary minus,
/// and `!` below comparisons).
pub(crate) fn binds_tighter_than_as(e: Expr<'_>) -> bool {
    matches!(
        e,
        Expr::Name(_)
            | Expr::Literal(_)
            | Expr::Field(_)
            | Expr::Call(_)
            | Expr::Index(_)
            | Expr::Paren(_)
            | Expr::Member(_)
            | Expr::MapOf(_)
            | Expr::SceneMap(_)
    )
}
