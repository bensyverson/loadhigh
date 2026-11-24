//! `operands`' refusals, worded as today's checker words each
//! (mixed_types.rs, operator_rows.rs, arith_refusals.rs, binary.rs ▸
//! not_an_integer, constant_ops.rs ▸ divides_by_zero, union_eq.rs), so
//! moving an operator onto `operands` changes no message.

use ldh_diag::Code;
use ldh_ir::ast::{Conversion, Expr as Typed, ExprKind as TKind, Origin, Sugar, Type};
use ldh_syntax::ast::BinOp as SOp;

use super::operands::{At, Form, number};
use super::operands_pair::map_handle;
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
        let compound = super::compound_report::is_compound(at.whole);
        let (fix, whole_remedy) = if compound {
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
            // A compound's remedy converts its right side to the place's
            // type, which can lose a value: no fix.
            None if lossless && !compound => {
                // The fix casts each narrow operand whole, which keeps the
                // operand's own arithmetic in its type; the remedy's leaf
                // casts are a suggestion (rulings ▸ Hundred-twenty-sixth
                // round 4).
                let ws = self.side_text(l, c.a.as_deref(), false);
                let wr = self.side_text(r, c.b.as_deref(), false);
                let whole_fix = if at.form == Form::Call {
                    format!("{}({ws}, {wr})", at.text)
                } else if at.range() {
                    format!("{ws}{}{wr}", at.text)
                } else {
                    format!("{ws} {} {wr}", at.text)
                };
                self.with_rewrite(d, at.whole, &whole_fix, &fix)
            }
            None => d,
        };
        self.report(d)
    }

    /// `d` with the fix that writes `whole` as `text`, the remedy's own
    /// rewriting, where its casts only widen, so every value is kept
    /// (rulings ▸ Hundred-twenty-first round 8): `d` unchanged where
    /// `whole` runs over lines or holds a comment, which the rewriting
    /// would lose.
    fn with_rewrite(
        &self,
        d: ldh_diag::Diagnostic,
        whole: Origin,
        text: &str,
        leaves: &str,
    ) -> ldh_diag::Diagnostic {
        let src = self.files[whole.file.0 as usize].source();
        let old = &src[whole.span.start as usize..whole.span.end as usize];
        if old.contains('\n') || old.contains("//") || old == text {
            return d;
        }
        let span = self.span(whole.file.0, whole.span);
        let mut out = d.clone().with_fix(span.clone(), old, text).unwrap_or(d);
        // The leaf casts widen the operand's inner arithmetic too, which
        // can change a value: offered, not applied by default.
        if leaves != text && !out.fixes.is_empty() {
            out = out
                .clone()
                .with_suggestion(span, old, leaves)
                .unwrap_or(out);
        }
        out
    }

    /// Where D-MIXED-TYPES names operand `e`: as written, parentheses and
    /// all. `clamp(v, lo, hi)` is `min(max(v, lo), hi)`, and its `max` is
    /// named by the first typed argument of the `clamp` written (its origin
    /// supplies the wording, part 12 ▸ Origins).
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
    /// holding them all (review rv34 F4).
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
            .reduce(|acc, t| crate::mixed_types::joined(&acc, &t))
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
        let parts: Vec<(String, String)> = args
            .iter()
            .map(|v| match v {
                super::Val::Typed(e) if number(&e.ty) => {
                    let t = self.decls.old(&shown(e));
                    let meets =
                        arith(Arith::Add, &t, &one).is_ok_and(|x| x == one || !x.is_known());
                    if meets {
                        let t = self.text(e.origin).to_owned();
                        return (t.clone(), t);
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
                    let to = one.to_string();
                    (
                        self.side_text(e, Some(&to), lossless),
                        self.side_text(e, Some(&to), false),
                    )
                }
                v => {
                    let t = self.text(v.origin()).to_owned();
                    (t.clone(), t)
                }
            })
            .collect();
        let join = |pick: fn(&(String, String)) -> &String| {
            parts
                .iter()
                .map(pick)
                .cloned()
                .collect::<Vec<_>>()
                .join(", ")
        };
        let fix = format!("{name}({}){note}", join(|p| &p.0));
        let whole_fix = format!("{name}({})", join(|p| &p.1));
        let d = self.catalog(
            Code::MixedTypes,
            whole,
            &[
                ("expr", self.text(whole)),
                ("a_ty", &self.decls.name(&shown(l))),
                ("a", self.text(self.operand_named(l))),
                ("b_ty", &self.decls.name(&shown(r))),
                ("b", self.text(self.operand_named(r))),
                ("fix", &fix),
            ],
        );
        let d = if note.is_empty() {
            self.with_rewrite(d, whole, &whole_fix, &fix)
        } else {
            d
        };
        self.report(d)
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
        let maps = map_handle(&l.ty) && map_handle(&r.ty);
        let remedy = if ordering && (shown(l) == shown(r) || maps) {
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
    pub(super) fn operand_mismatch(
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
    /// literal's, a top-level `let`'s, or the constant count they fold to
    /// (constant_count.rs; rulings ▸ Fiftieth round 8; review rv265 F2).
    pub(super) fn divides_by_zero(&mut self, at: &At, divisor: &Typed) -> Option<Reported> {
        let zero = match &divisor.kind {
            TKind::Const(v) => v.raw() == 0,
            TKind::Name(ldh_ir::ast::Name::Global(g)) => self.decls.zero(*g),
            _ => self.constant_value(divisor) == Some(0),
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
pub(super) fn shown(e: &Typed) -> Type {
    match &e.kind {
        TKind::Convert {
            conversion: Conversion::DirUnit,
            ..
        } => Type::Dir,
        _ => e.ty.clone(),
    }
}
