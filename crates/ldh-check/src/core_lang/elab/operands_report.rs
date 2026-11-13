//! `operands`' refusals, worded as today's checker words each
//! (mixed_types.rs, operator_rows.rs, arith_refusals.rs, binary.rs ▸
//! not_an_integer, constant_ops.rs ▸ divides_by_zero, union_eq.rs), so
//! moving an operator onto `operands` changes no message.

use ldh_diag::Code;
use ldh_ir::ast::{
    BinaryOp, Conversion, Expr as Typed, ExprKind as TKind, Origin, Sugar, Type, UnaryOp,
};
use ldh_syntax::ast::BinOp as SOp;

use super::operands::{At, Form, number};
use super::{Elab, Reported};
use crate::mixed_types::casts;

impl<'a> Elab<'a, '_> {
    /// D-MIXED-TYPES at `at`, whose operands `l` and `r` are two numeric
    /// types (or a vector and a scalar) that do not meet; the remedy
    /// writes the cast that loses nothing, on a compound operand's leaves;
    /// a compound assignment's converts its right side
    /// (compound_report.rs).
    pub(super) fn mixed_types(&mut self, at: &At, l: &Typed, r: &Typed) -> Reported {
        let (a, b) = (self.decls.old(&shown(l)), self.decls.old(&shown(r)));
        let c = casts(&a, &b);
        let lossless = c.note.is_empty();
        let (ls, rs) = (
            self.side_text(l, c.a.as_deref(), lossless),
            self.side_text(r, c.b.as_deref(), lossless),
        );
        let (fix, whole_remedy) = if super::compound_report::is_compound(at.whole) {
            self.compound_mixed_fix(at, l, r)
        } else if at.form == Form::Call {
            (format!("{}({ls}, {rs}){}", at.text, c.note), None)
        } else if at.range() {
            (format!("{ls}{}{rs}{}", at.text, c.note), None)
        } else {
            (format!("{ls} {} {rs}{}", at.text, c.note), None)
        };
        let (expr, lt, rt) = (
            self.text(at.whole),
            self.text(self.operand_named(l)),
            self.text(self.operand_named(r)),
        );
        let d = self.catalog(
            Code::MixedTypes,
            at.whole,
            &[
                ("expr", expr),
                ("a_ty", &self.decls.name(&shown(l))),
                ("a", lt),
                ("b_ty", &self.decls.name(&shown(r))),
                ("b", rt),
                ("fix", &fix),
            ],
        );
        let d = match whole_remedy {
            Some(r) => d.with_remedy(r),
            None => d,
        };
        self.report(d)
    }

    /// Where D-MIXED-TYPES names operand `e`: as written, parentheses and
    /// all. `clamp(v, lo, hi)` is `min(max(v, lo), hi)`, and its `max` is
    /// named by its first typed argument, as one_type_args.rs names the
    /// first typed argument of the `clamp` written (its origin supplies
    /// the wording, part 12 ▸ Origins).
    fn operand_named(&self, e: &Typed) -> Origin {
        if e.origin.sugar == Some(Sugar::Clamp)
            && let TKind::Call(c) = &e.kind
        {
            let values = c.args.iter().filter_map(|a| match a {
                ldh_ir::ast::Arg::Value(v) => Some(v),
                _ => None,
            });
            let mut typed = values
                .clone()
                .filter(|v| !matches!(v.kind, TKind::Const(_)));
            if let Some(v) = typed.next().or_else(|| values.clone().next()) {
                return self.parenthesized_origin(v.origin);
            }
        }
        self.parenthesized_origin(e.origin)
    }

    /// D-MIXED-TYPES at call `whole` of `name` (`min`, `max`) with three
    /// or more arguments `args`, whose typed arguments `l` and `r` do not
    /// meet: the remedy casts every argument that needs it to the one type
    /// holding them all (one_type_args.rs ▸ one_type_fix; review rv34 F4).
    pub(super) fn mixed_args(
        &mut self,
        whole: Origin,
        name: &str,
        args: &[super::Val],
        (l, r): (&Typed, &Typed),
    ) -> Reported {
        use crate::ty::{Arith, Ty, arith};
        let typed = || {
            args.iter().filter_map(|v| match v {
                super::Val::Typed(e) if number(&e.ty) => Some(e),
                _ => None,
            })
        };
        let Some(one) = typed()
            .map(|e| self.decls.old(&shown(e)))
            .reduce(|acc, t| crate::one_type_args::joined(&acc, &t))
        else {
            let at = At {
                whole,
                op: SOp::Add,
                text: name.to_owned(),
                form: Form::Call,
            };
            return self.mixed_types(&at, l, r);
        };
        let mut note = String::new();
        let parts: Vec<String> = args
            .iter()
            .map(|v| match v {
                super::Val::Typed(e) if number(&e.ty) => {
                    let t = self.decls.old(&shown(e));
                    let meets =
                        arith(Arith::Add, &t, &one).is_ok_and(|x| x == one || !x.is_known());
                    if meets {
                        return self.text(e.origin).to_owned();
                    }
                    let lossy = match (&t, &one) {
                        (Ty::Int(f), Ty::Int(to)) if !f.fits_in(*to) => {
                            " (interpreter-checked)".to_owned()
                        }
                        (Ty::Int(_), Ty::Fx | Ty::Px) => casts(&t, &one).note,
                        _ => String::new(),
                    };
                    let lossless = lossy.is_empty();
                    if note.is_empty() {
                        note = lossy;
                    }
                    self.side_text(e, Some(&one.to_string()), lossless)
                }
                v => self.text(v.origin()).to_owned(),
            })
            .collect();
        let fix = format!("{name}({}){note}", parts.join(", "));
        let d = self.catalog(
            Code::MixedTypes,
            whole,
            &[
                ("expr", self.text(whole)),
                ("a_ty", &self.decls.name(&shown(l))),
                ("a", self.text(l.origin)),
                ("b_ty", &self.decls.name(&shown(r))),
                ("b", self.text(r.origin)),
                ("fix", &fix),
            ],
        );
        self.report(d)
    }

    /// An operand as the remedy writes it: cast to `to` where given, on its
    /// leaves where the cast is `lossless`, else whole.
    fn side_text(&self, e: &Typed, to: Option<&str>, lossless: bool) -> String {
        match to {
            Some(t) if lossless => self.leaves(e, t, 0),
            Some(t) => self.cast_whole(e, t),
            None => self.text(self.parenthesized_origin(e.origin)).to_owned(),
        }
    }

    /// `e` cast whole to `to`, parenthesized where it is an operation not
    /// written in parentheses.
    pub(super) fn cast_whole(&self, e: &Typed, to: &str) -> String {
        let written = self.parenthesized_origin(e.origin);
        if written != e.origin {
            return format!("({} as {to})", self.text(written));
        }
        let text = self.text(e.origin);
        match &e.kind {
            TKind::Binary { .. } | TKind::Unary { .. } | TKind::If { .. } | TKind::Is { .. } => {
                format!("(({text}) as {to})")
            }
            TKind::Convert {
                conversion: Conversion::Cast { .. },
                ..
            } => format!("(({text}) as {to})"),
            _ => format!("({text} as {to})"),
        }
    }

    /// `e` with each typed leaf cast to `to`, through the operators whose
    /// value the widening does not change (mixed_types.rs ▸ leaves): `+`,
    /// `-`, `*`, `&`, `|`, `^`, `/` and `%` into an integer, and unary
    /// minus. A literal adapts and is written as it stands.
    pub(super) fn leaves(&self, e: &Typed, to: &str, depth: usize) -> String {
        const LEAF_DEPTH: usize = 32;
        if depth >= LEAF_DEPTH {
            return self.cast_whole(e, to);
        }
        let fixed = matches!(to, "fx" | "px");
        // Into written parentheses only around an operation the cast
        // distributes over; `(n +% 1)` and `(-n)` are cast whole, as
        // mixed_types.rs ▸ leaves casts a parenthesized expression.
        let parens = self.paren_depth(e);
        let through = matches!(
            &e.kind,
            TKind::Binary { op: BinaryOp::Arith(op), .. } if distributes(*op, fixed)
        );
        if parens > 0 && !through {
            return self.cast_whole(e, to);
        }
        let text = match &e.kind {
            TKind::Const(_) if e.origin.cst_key().is_some() => self.text(e.origin).to_owned(),
            TKind::Unary {
                op: UnaryOp::Neg,
                operand,
            } => format!("-{}", self.leaves(operand, to, depth + 1)),
            TKind::Binary {
                op: BinaryOp::Arith(op),
                lhs,
                rhs,
                ..
            } if distributes(*op, fixed) => {
                let op_text = self.op_text(SOp::Add, lhs.origin, rhs.origin);
                format!(
                    "{} {op_text} {}",
                    self.leaves(lhs, to, depth + 1),
                    self.leaves(rhs, to, depth + 1)
                )
            }
            _ => return self.cast_whole(e, to),
        };
        format!("{}{text}{}", "(".repeat(parens), ")".repeat(parens))
    }

    /// `o` widened over the parentheses written around it, which the Core
    /// drops (core_lang/stmt.rs ▸ Program::parens): where today's checker,
    /// walking the CST, names or replaces an operand, `(255 + 1)`. The link
    /// is kept, so only the wording and a fix's span change.
    pub(super) fn parenthesized_origin(&self, o: Origin) -> Origin {
        match self.core.and_then(|c| c.parens.get(&(o.file, o.span))) {
            Some(&span) => Origin { span, ..o },
            None => o,
        }
    }

    /// How many pairs of parentheses are written around `e`.
    fn paren_depth(&self, e: &Typed) -> usize {
        let w = self.parenthesized_origin(e.origin);
        let src = self.files[e.origin.file.0 as usize].source();
        src[w.span.start as usize..e.origin.span.start as usize]
            .matches('(')
            .count()
    }

    /// D-TYPE-MISMATCH where `at`'s operator has no row for `l` with `r`
    /// (04 §6, question 368): at the first operand that is no number, or at
    /// the right of `==` or `!=`, naming both types.
    pub(super) fn no_row(&mut self, at: &At, l: &Typed, r: &Typed) -> Reported {
        let (lt, rt) = (self.decls.name(&shown(l)), self.decls.name(&shown(r)));
        let op = &at.text;
        if at.equality() {
            let remedy = format!("{op} takes no {lt} with {rt}: compare two values of one type");
            return self.operand_mismatch(at, r, &lt, &rt, remedy);
        }
        let ordering = matches!(at.op, SOp::Lt | SOp::Le | SOp::Gt | SOp::Ge);
        let dir = |e: &Typed| shown(e) == Type::Dir;
        let vector = |e: &Typed| matches!(e.ty, Type::V2 | Type::Vel2) || dir(e);
        let remedy = if ordering && shown(l) == shown(r) {
            format!("{lt} takes == and != only")
        } else if number(&l.ty) && dir(r) && at.op == SOp::Div {
            format!(
                "{op} takes no {lt} with {rt}: scale the direction, {} / {}",
                self.text(r.origin),
                self.text(l.origin)
            )
        } else if (vector(l) || vector(r)) && !(dir(l) || dir(r)) {
            format!(
                "{op} takes no {lt} with {rt}: a vector takes + and - with a vector, * and / with \
                 a number"
            )
        } else {
            format!("{op} takes no {lt} with {rt}: write a number on both sides")
        };
        let (wrong, got) = if number(&l.ty) { (r, &rt) } else { (l, &lt) };
        self.operand_mismatch(at, wrong, "a number", got, remedy)
    }

    /// D-TYPE-MISMATCH at `wrong`, an operand of `at`: `want` expected,
    /// `got` found.
    fn operand_mismatch(
        &mut self,
        at: &At,
        wrong: &Typed,
        want: &str,
        got: &str,
        remedy: String,
    ) -> Reported {
        let place = format!("operand of {}", at.text);
        let d = self
            .catalog(
                Code::TypeMismatch,
                wrong.origin,
                &[
                    ("want", want),
                    ("place", &place),
                    ("got", got),
                    ("expr", self.text(wrong.origin)),
                ],
            )
            .with_remedy(remedy);
        self.report(d)
    }

    /// D-TYPE-MISMATCH at `wrong`, an operand beside vector-or-scalar
    /// `other` that `at`'s operator does not take with it (04 §6): `want`
    /// the vector it should be (None: a number); `left` whether `wrong` is
    /// the left operand.
    pub(super) fn vector_operand(
        &mut self,
        at: &At,
        wrong: &Typed,
        want: Option<&Type>,
        other: &Typed,
        left: bool,
    ) -> Reported {
        let (s, o) = (self.text(wrong.origin), self.text(other.origin));
        let op = at.text.as_str();
        let remedy = match want {
            None if at.op == SOp::Div && number(&other.ty) => format!(
                "divide the vector by the number, {s} / {o}; nothing divides a number by a vector"
            ),
            None => {
                "scale a vector by a number: nothing multiplies or divides two vectors".to_owned()
            }
            Some(_) if !matches!(op, "+" | "-" | "==" | "!=") => {
                "a vector takes * and / by a number, and + and - with a vector".to_owned()
            }
            Some(_) if left => format!("write a vector on both sides of {op}, ({s}, {s}) {op} {o}"),
            Some(_) => format!("write a vector on both sides of {op}, {o} {op} ({s}, {s})"),
        };
        let want = want.map_or("a number".to_owned(), |t| self.decls.name(t));
        let got = self.decls.name(&shown(wrong));
        self.operand_mismatch(at, wrong, &want, &got, remedy)
    }

    /// D-TYPE-MISMATCH, the catalog's remedy: `wrong`, an operand of `op`,
    /// is no integer (a bitwise operator, `%`, `~`, a shift's value).
    pub(super) fn not_an_integer(&mut self, op: &str, wrong: &Typed) -> Reported {
        let place = format!("operand of {op}");
        let got = self.decls.name(&shown(wrong));
        let d = self.catalog(
            Code::TypeMismatch,
            wrong.origin,
            &[
                ("want", "an integer"),
                ("place", &place),
                ("got", &got),
                ("expr", self.text(wrong.origin)),
            ],
        );
        self.report(d)
    }

    /// D-DIVIDE-BY-ZERO where `at` divides by `divisor`, a constant zero: a
    /// literal's or a top-level `let`'s (rulings ▸ Fiftieth round 8).
    pub(super) fn divides_by_zero(&mut self, at: &At, divisor: &Typed) -> Option<Reported> {
        let zero = match &divisor.kind {
            TKind::Const(v) => v.raw() == 0,
            TKind::Name(ldh_ir::ast::Name::Global(g)) => self.decls.zero(*g),
            _ => false,
        };
        if !(matches!(at.op, SOp::Div | SOp::Rem) && zero) {
            return None;
        }
        Some(self.division_by_zero(at))
    }

    pub(super) fn division_by_zero(&mut self, at: &At) -> Reported {
        let d = self.catalog(
            Code::DivideByZero,
            at.whole,
            &[("expr", self.text(at.whole))],
        );
        self.report(d)
    }

    /// D-UNION-EQUALITY at `at`, comparing union value `subject`.
    pub(super) fn union_equality(&mut self, at: &At, subject: &Typed) -> Reported {
        let s = self.text(subject.origin);
        let test = if at.op == SOp::Ne {
            format!("!({s} is .Variant)")
        } else {
            format!("{s} is .Variant")
        };
        let d = self.catalog(
            Code::UnionEquality,
            at.whole,
            &[
                ("expr", self.text(at.whole)),
                ("ty", &self.decls.name(&subject.ty)),
                ("op", &at.text),
                ("test", &test),
                ("subject", s),
            ],
        );
        self.report(d)
    }

    /// D-LITERAL-RANGE at `at`: arithmetic on literals alone past 64 bits.
    pub(super) fn literal_overflow(&mut self, at: ldh_ir::ast::Origin) -> Reported {
        let d = self
            .catalog_also(
                Code::LiteralRange,
                at,
                &[
                    ("value", self.text(at)),
                    ("ty", "64 bits"),
                    ("place", "literal arithmetic"),
                ],
            )
            .with_remedy(
                "use smaller values: arithmetic on literals alone is exact within 64 bits",
            );
        self.report(d)
    }

    /// D-LITERAL-RANGE at `at`: two saturating literals no 32-bit type
    /// holds both of.
    pub(super) fn saturating_range(&mut self, at: &At) -> Reported {
        let d = self
            .catalog_also(
                Code::LiteralRange,
                at.whole,
                &[
                    ("value", self.text(at.whole)),
                    ("ty", "a 32-bit type"),
                    ("place", "saturating literal arithmetic"),
                ],
            )
            .with_remedy(
                "use values one 32-bit type holds: literals alone saturate in the smallest type \
                 holding both",
            );
        self.report(d)
    }
}

/// The type a message names for `e`: a `Dir` made a unit `v2` keeps its
/// own name.
fn shown(e: &Typed) -> Type {
    match &e.kind {
        TKind::Convert {
            conversion: Conversion::DirUnit,
            ..
        } => Type::Dir,
        _ => e.ty.clone(),
    }
}

/// Whether a cast distributes over `op` (mixed_types.rs ▸ leaves).
fn distributes(op: ldh_tables::BinOp, fixed: bool) -> bool {
    use ldh_tables::BinOp as B;
    match op {
        B::Add | B::Sub | B::Mul | B::BitAnd | B::BitOr | B::BitXor => true,
        B::Div | B::Rem => !fixed,
        _ => false,
    }
}
