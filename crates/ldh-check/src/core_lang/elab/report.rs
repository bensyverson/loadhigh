//! `fit`'s refusals, worded as today's checker words each (mismatch.rs,
//! narrowing.rs, chain_misuse.rs ▸ optional_result, events.rs ▸
//! emit_mismatch), so moving a position onto `fit` changes no message.

use ldh_diag::Code;
use ldh_ir::ast::{Builtin, ExprKind as TKind, Origin, Span, Type};
use ldh_tables::Scalar;

use super::decls::int_ty;
use super::{Elab, Reported, Site, Work};

/// How a mismatch may be repaired (mismatch.rs ▸ Repair).
#[derive(Clone, Copy, Debug)]
pub(super) enum Repair {
    /// 08's remedy: convert it, or change the declaration.
    Convert,
    /// An `as` to the declared type converts it: the remedy prints it
    /// (diagnostics audit ▸ Part 1).
    ConvertAs,
    /// No `as` converts it (question 151): write a value of the type.
    WriteValue,
    /// `e as T` keeps every value, so it is the fix.
    ExactAs(Scalar),
    /// Fixed point into integer type `t` (question 213).
    Rounded(Scalar),
    /// Two arrays of different lengths.
    Length,
    /// A `v2` where a `vel2` is expected: each component converts.
    Components,
}

/// How a value's text reads beside `as` (mismatch.rs ▸
/// binds_tighter_than_as, stands_alone).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Shape {
    /// A name, literal, member, call or index: `e as T` reads it whole.
    Tight,
    /// Anything else: `(e) as T`.
    Loose,
    /// A spawn, `await` or proc call, which stands only as a whole right
    /// side, so `e as T` is not legal.
    Alone,
    /// A `rand` call: a draw stands only as a whole right side as a proc
    /// call does, and its remedy keeps the draw in an integer local first
    /// (04 §6 ▸ `rand`).
    Draw,
}

impl Shape {
    pub fn of(kind: &TKind) -> Shape {
        use ldh_ir::ast::Callee;
        match kind {
            TKind::Spawn(_) | TKind::Await(_) => Shape::Alone,
            TKind::Call(c) if matches!(c.callee, Callee::Proc(_) | Callee::Task(_)) => Shape::Alone,
            TKind::Call(c) if matches!(c.callee, Callee::Builtin(Builtin::Rand(_))) => Shape::Draw,
            TKind::Name(_)
            | TKind::Const(_)
            | TKind::Text(_)
            | TKind::None
            | TKind::Member(_)
            | TKind::Row(..)
            | TKind::Field { .. }
            | TKind::Call(_)
            | TKind::Index { .. }
            | TKind::SceneMap(_) => Shape::Tight,
            _ => Shape::Loose,
        }
    }
}

/// What a refused value was expected to be.
#[derive(Clone, Copy, Debug)]
pub(super) enum Expected<'t> {
    Type(&'t Type),
    Bool,
    Integer,
    Unsigned,
}

/// D-TYPE-MISMATCH's remedy for a `rand` draw `draw` (of type `got`) where
/// `want`, a number, is expected: no `as` stands beside a proc call, so the
/// draw goes in a local of its own type first (04 §6 ▸ `rand`).
fn draw_remedy(draw: &str, got: &str, want: &str) -> String {
    format!(
        "rand draws whole numbers and no `as` stands beside it: let r: {got} = {draw} on the \
         line before, then write r as {want}"
    )
}

/// D-TYPE-MISMATCH's remedy for two arrays of different lengths.
const LENGTH_REMEDY: &str = "use an array of the expected length, or change the declaration";

impl<'a> Elab<'a, '_> {
    /// How a message names working type `w`.
    pub(super) fn work_name(&self, w: &Work) -> String {
        match w {
            Work::Known(t) => self.decls.name(t),
            Work::IntLit(v) => v.to_string(),
            Work::FixedLit => "fx".to_owned(),
            Work::NoneLit => "none".to_owned(),
            Work::LiteralIf => "an if of literals".to_owned(),
            Work::Unknown => "?".to_owned(),
        }
    }

    /// How a message names `want`.
    pub(super) fn expected_name(&self, want: Expected<'_>) -> String {
        match want {
            Expected::Type(t) => self.decls.name(t),
            Expected::Bool => "bool".to_owned(),
            Expected::Integer => "an integer".to_owned(),
            Expected::Unsigned => "an unsigned integer".to_owned(),
        }
    }

    /// The remedy for `got` where `want` is expected: 08's "convert it
    /// (as)" where some `as` converts it (03 ▸ Numbers: among numbers, a
    /// `bool` or an enum to a number, an integer to an enum, a typed index
    /// or a table's row record), and a value of the type where none does
    /// (question 151; mismatch.rs ▸ as_converts). A position that is no
    /// declaration keeps 08's remedy.
    pub(super) fn repair(&self, want: Expected<'_>, got: &Work) -> Repair {
        let Expected::Type(want) = want else {
            return Repair::Convert;
        };
        let got = match got {
            Work::Known(Type::Index(_, w) | Type::Row(_, w)) => Type::Scalar(w.scalar()),
            Work::Known(t) => t.clone(),
            Work::IntLit(_) => Type::U8,
            Work::FixedLit => Type::FX,
            Work::NoneLit | Work::LiteralIf | Work::Unknown => return Repair::WriteValue,
        };
        let number = |t: &Type| matches!(t, Type::Scalar(s) if *s != Scalar::Bool);
        let int = |t: &Type| matches!(t, Type::Scalar(s) if s.integer());
        let converts = match want {
            Type::Optional(w) => return self.repair(Expected::Type(w), &Work::Known(got)),
            Type::Index(..) | Type::Row(..) => number(&got),
            w if number(w) => {
                matches!(got, Type::Scalar(_) | Type::Enum(_) | Type::Dir)
            }
            Type::Enum(_) => int(&got),
            Type::Record(r) => {
                int(&got)
                    && (0..self.decls.tables.names().len() as u32)
                        .any(|t| self.decls.row_record(ldh_ir::ast::TableId(t)) == Some(*r))
            }
            _ => false,
        };
        if converts {
            Repair::ConvertAs
        } else {
            Repair::WriteValue
        }
    }

    /// D-TYPE-MISMATCH (D-EMIT-MISMATCH at an `emit`'s value): `got`, the
    /// value at `at`, where `want` is expected.
    pub(super) fn mismatch(
        &mut self,
        want: Expected<'_>,
        got: &Work,
        at: Origin,
        site: &Site,
        (repair, shape): (Repair, Shape),
    ) -> Reported {
        let got_text = self.work_name(got);
        let bool_wanted = matches!(want, Expected::Bool);
        let want_text = self.expected_name(want);
        let want = want_text.as_str();
        if site.emit.is_some() {
            // A fixed-point literal is named as events.rs ▸ described names it.
            let got_text = match got {
                Work::FixedLit => "a fixed-point literal".to_owned(),
                _ => got_text,
            };
            return self.emit_mismatch(want, &got_text, at, site);
        }
        let text = self.text(at);
        let d = self.catalog(
            Code::TypeMismatch,
            at,
            &[
                ("want", want),
                ("place", &site.place),
                ("got", &got_text),
                ("expr", text),
            ],
        );
        // `none` beside `&&` or `||`, or wherever a `bool` is wanted (`!none`,
        // review rv64b F6): no `as` makes it a `bool`, so 08's "convert it
        // (as)" is not the remedy (none_operand.rs, as today's checker words
        // it).
        if *got == Work::NoneLit && (bool_wanted || crate::none_operand::logic_operand(&site.place))
        {
            return self.report(d.with_remedy(crate::none_operand::NONE_IN_LOGIC));
        }
        // Nor does any make it a shift's count (review rv63 F6).
        if *got == Work::NoneLit && crate::none_operand::shift_count(&site.place) {
            return self.report(d.with_remedy(crate::none_operand::NONE_AS_COUNT));
        }
        // Where an `as` converts it, the remedy prints it (diagnostics
        // audit ▸ Part 1); not where `as` cannot stand beside the value.
        let operand = match shape {
            Shape::Tight => text.to_owned(),
            _ => format!("({text})"),
        };
        let write_as = |t: &str| format!("write {operand} as {t}, or change the declaration");
        let d = match repair {
            Repair::ConvertAs | Repair::ExactAs(_) if shape == Shape::Draw => {
                d.with_remedy(draw_remedy(text, &got_text, want))
            }
            Repair::ConvertAs if shape != Shape::Alone => d.with_remedy(write_as(want)),
            Repair::Convert | Repair::ConvertAs => d,
            Repair::WriteValue => d.with_remedy(format!(
                "write a value of {want}, or change the declaration"
            )),
            Repair::Length => d.with_remedy(LENGTH_REMEDY),
            Repair::Components => d.with_remedy(components_remedy(text, shape)),
            Repair::Rounded(t) if *got == Work::FixedLit => {
                d.with_remedy(crate::mismatch::literal_remedy(text, int_ty(t)))
            }
            Repair::Rounded(t) => self.rounded(d, t, &got_text, at, shape),
            Repair::ExactAs(_) if shape == Shape::Alone => d,
            Repair::ExactAs(t) => d
                .with_remedy(write_as(&t.to_string()))
                .with_fix(
                    self.span(at.file.0, trimmed(self, at)),
                    text,
                    format!("{operand} as {t}"),
                )
                .expect("D-TYPE-MISMATCH is fixable where the conversion is exact"),
        };
        self.report(d)
    }

    /// Question 213's remedy for a fixed-point value of type `fixed` at
    /// `at`, where integer type `t` is expected (mismatch.rs ▸ rounded).
    fn rounded(
        &self,
        d: ldh_diag::Diagnostic,
        t: Scalar,
        fixed: &str,
        at: Origin,
        shape: Shape,
    ) -> ldh_diag::Diagnostic {
        let text = self.text(at);
        if matches!(shape, Shape::Alone | Shape::Draw) {
            let article = if fixed == "fx" { "an" } else { "a" };
            return d.with_remedy(format!(
                "keep {text} in {article} {fixed} local, then write round(v) as {t}, \
                 or v as {t} to floor"
            ));
        }
        let floor = match shape {
            Shape::Tight => text.to_owned(),
            _ => format!("({text})"),
        };
        d.with_remedy(format!(
            "write round({text}) as {t}, or {floor} as {t} to floor"
        ))
        .with_suggestion(
            self.span(at.file.0, trimmed(self, at)),
            text,
            format!("round({text}) as {t}"),
        )
        .expect("D-TYPE-MISMATCH takes a suggestion")
    }

    /// D-EMIT-MISMATCH's second wording at an `emit`'s value.
    pub(super) fn emit_mismatch(
        &mut self,
        want: &str,
        got: &str,
        at: Origin,
        site: &Site,
    ) -> Reported {
        let emit = site.emit.as_ref().expect("an emit's site");
        let n = emit.n.to_string();
        let params = self.event_params(&emit.event);
        let shown = params.as_deref().unwrap_or("");
        let d = self.catalog_also(
            Code::EmitMismatch,
            at,
            &[
                ("event", &emit.event),
                ("got", got),
                ("n", &n),
                ("want", want),
                ("at", &emit.at),
                ("params", shown),
            ],
        );
        let d = Self::emit_remedy(d, &emit.event, params.as_deref());
        self.report(d)
    }

    /// D-NARROWING: the value at `at`, of type `from`, stored where `to`
    /// is expected, reported at the site's statement; `clamp` is the
    /// remedy's clamp.
    pub(super) fn narrowing(
        &mut self,
        (from, to): (&str, &str),
        at: Origin,
        site: &Site,
        clamp: &str,
    ) -> Reported {
        let expr = self.text(at);
        let span = site.stmt.unwrap_or(at.span);
        let where_ = Origin { span, ..at };
        let d = self.catalog(
            Code::Narrowing,
            where_,
            &[
                ("from", from),
                ("expr", expr),
                ("to", to),
                ("what", &site.what),
                ("field", &site.field),
                ("clamp", clamp),
            ],
        );
        // At a typed write to a literal-only local, the remedy names its
        // declaration's type too (literal_fix.rs).
        let local = self
            .typed_local_write(at)
            .map(|slot| (slot, super::literal_fix::Wording::Narrowing));
        self.report_local(d, local)
    }

    /// D-OPTIONAL-RESULT: the chain's optional value at `at`, of value
    /// type `inner`, used where a plain value is needed.
    pub(super) fn optional_result(&mut self, at: Origin, inner: &Type, site: &Site) -> Reported {
        let d = self.optional_result_diag(at, inner, site);
        self.report(d)
    }

    /// [`Self::optional_result`] with its remedy `remedy` (a ring's `T?`
    /// held in a local: ring_method.rs ▸ held_remedy).
    pub(super) fn optional_result_with(
        &mut self,
        at: Origin,
        inner: &Type,
        site: &Site,
        remedy: String,
    ) -> Reported {
        let d = self
            .optional_result_diag(at, inner, site)
            .with_remedy(remedy);
        self.report(d)
    }

    fn optional_result_diag(&self, at: Origin, inner: &Type, site: &Site) -> ldh_diag::Diagnostic {
        let value = self.text(at);
        let default = default_of(inner);
        let name = value
            .rsplit(['.', '?'])
            .next()
            .filter(|n| !n.is_empty() && n.chars().all(|c| c.is_alphanumeric() || c == '_'))
            .unwrap_or("v");
        let d = self.catalog(
            Code::OptionalResult,
            at,
            &[
                ("value", value),
                ("use", &site.misuse),
                ("default", default.unwrap_or("0")),
                ("name", name),
            ],
        );
        match default {
            Some(_) => d,
            None => d.with_remedy(format!("unwrap it: if let {name} = {value} {{ … }}")),
        }
    }
}

/// The default D-OPTIONAL-RESULT's remedy offers for a value of type
/// `inner`, where one reads naturally.
pub(super) fn default_of(inner: &Type) -> Option<&'static str> {
    match inner {
        Type::Scalar(ldh_tables::Scalar::Bool) => Some("false"),
        Type::Scalar(_) | Type::Index(..) | Type::Row(..) => Some("0"),
        Type::V2 | Type::Vel2 => Some("(0, 0)"),
        _ => None,
    }
}

/// `at`'s span without the surrounding whitespace `text` trims.
fn trimmed(e: &Elab<'_, '_>, at: Origin) -> Span {
    let src = e.files[at.file.0 as usize].source();
    let raw = &src[at.span.start as usize..at.span.end as usize];
    let lead = (raw.len() - raw.trim_start().len()) as u32;
    let len = raw.trim().len() as u32;
    Span {
        start: at.span.start + lead,
        end: at.span.start + lead + len,
    }
}

/// D-TYPE-MISMATCH's remedy for a `v2` where a `vel2` is expected
/// (mismatch.rs ▸ components_remedy).
fn components_remedy(text: &str, shape: Shape) -> String {
    let simple = text
        .chars()
        .all(|c| c.is_alphanumeric() || c == '_' || c == '.');
    if shape == Shape::Tight && simple {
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
