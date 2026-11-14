//! Optional links and indexes (03:41; design part 12 ▸ Positions): `e?.f`,
//! whose value is an optional, used up where it stands (`fit`'s
//! D-OPTIONAL-RESULT); `a ?? d`, whose `d` is `Exactly(a's value type)` or
//! itself a chain or optional of that type, the whole an optional until a
//! `??` ends in a value; and `e[i]`, whose index is `Integer`. Behavior and
//! wording are today's (optional_chain.rs, typed_index.rs).

use ldh_diag::Code;
use ldh_ir::ast::{Expr as Typed, ExprKind as TKind, Origin, Span, Type};
use ldh_syntax::ast::LitKind;

use super::super::tree::{Expr, ExprKind, Ident};
use super::members::optional;
use super::{Elab, Lit, Site, Val, Want};

impl<'a> Elab<'a, '_> {
    /// `base?.f`: the member of the base when present, made optional. On a
    /// base that cannot be none by its type, D-NEVER-NONE, and the member
    /// as `.` gives it.
    #[inline(never)]
    pub(super) fn opt_field(&mut self, origin: Origin, base: &Expr<'a>, f: Ident<'a>) -> Val {
        let b = self.synth(base);
        let e = match self.settle(b) {
            // A narrowed name links as its binding's optional, which the
            // flow walk judges (D-NEVER-NONE where the narrowing holds).
            Val::Typed(e) => self.binding_optional(e, base),
            Val::Unknown { why, .. } => return Val::unknown(origin, why),
            v => {
                let why = self.defect(v.origin(), "a link left untyped".to_owned());
                return Val::unknown(origin, why);
            }
        };
        match e.ty.clone() {
            Type::Optional(inner) => {
                let v = self.member_value(origin, e, &inner, f);
                link(v)
            }
            t => {
                self.never_skips(origin, base, f, &t);
                self.member_value(origin, e, &t, f)
            }
        }
    }

    /// D-NEVER-NONE at the `?.` between `base` and `f`, `base` being of
    /// type `t`, which has no none; the fix writes `.`.
    fn never_skips(&mut self, origin: Origin, base: &Expr<'a>, f: Ident<'a>, t: &Type) {
        let src = self.files[origin.file.0 as usize].source();
        let (from, to) = (base.origin.span.end as usize, f.span.start as usize);
        let Some(q) = src.get(from..to).and_then(|s| s.find("?.")) else {
            return;
        };
        let start = from + q;
        let subject = self.text(base.origin);
        let why = crate::conditions::value_why(&self.decls.old(t));
        let action = format!("write {subject}.{}", f.text);
        let at = Origin {
            span: Span {
                start: start as u32,
                end: start as u32 + 2,
            },
            ..origin
        };
        let d = self.catalog(
            Code::NeverNone,
            at,
            &[
                ("subject", subject),
                ("why", &why),
                ("test", "?."),
                ("outcome", "never skips"),
                ("action", &action),
            ],
        );
        let file = origin.file.0;
        let d = crate::optional_chain::link_fix(d, src, start, start + 2, |s, e| {
            self.files[file as usize].span(s, e)
        });
        self.report(d);
    }

    /// `a ?? d` (rulings ▸ Fifty-first round 14 and 15).
    #[inline(never)]
    pub(super) fn coalesce(&mut self, origin: Origin, a: &Expr<'a>, d: &Expr<'a>) -> Val {
        let av = self.synth(a);
        let av = self.settle(av);
        let value = match av {
            // A narrowed name, as at `?.` (opt_field).
            Val::Typed(e) => self.binding_optional(e, a),
            Val::Unknown { why, .. } => {
                let _ = self.synth(d);
                return Val::unknown(origin, why);
            }
            v => {
                let why = self.defect(v.origin(), "a ?? operand left untyped".to_owned());
                return Val::unknown(origin, why);
            }
        };
        let inner = match &value.ty {
            Type::Optional(inner) => (**inner).clone(),
            t => {
                let t = t.clone();
                self.default_never_used(origin, a, d, &t);
                // `n ?? none`: dropping `?? none`, the remedy, settles the
                // default too, so it is one error, as in ldh-check (review
                // rv64b F7).
                if !matches!(d.kind, ExprKind::Lit(LitKind::None, _)) {
                    let site = Site::default_of(self.text(a.origin), origin.span);
                    let _ = self.check(d, &Want::Exactly(t, site));
                }
                return Val::Typed(value);
            }
        };
        let site = Site::default_of(self.text(a.origin), origin.span);
        let (default, ty) = self.fallback(d, &inner, site);
        match default {
            Val::Typed(default) => Val::Typed(Typed {
                ty,
                origin,
                kind: TKind::Coalesce {
                    value: Box::new(value),
                    default: Box::new(default),
                },
            }),
            Val::Unknown { why, .. } => Val::unknown(origin, why),
            v => {
                let why = self.defect(v.origin(), "a default left untyped".to_owned());
                Val::unknown(origin, why)
            }
        }
    }

    /// `d`, the default of a `??` whose left side's value type is `inner`:
    /// a value of that type (the whole is one), or a chain or optional of
    /// it (the whole stays optional, part 12 ▸ Positions).
    fn fallback(&mut self, d: &Expr<'a>, inner: &Type, site: Site) -> (Val, Type) {
        let optional_ty = optional(inner.clone());
        // A form that may be optional is synthesized and then met; any
        // other, `rand(a, b)` included, is checked against the value type.
        let may_be_optional = match &d.kind {
            ExprKind::OptField(..)
            | ExprKind::Coalesce(..)
            | ExprKind::Name(_)
            | ExprKind::Field(..)
            | ExprKind::Index(..)
            | ExprKind::Temp(_) => true,
            ExprKind::Call(c) => {
                !(matches!(c.callee, super::super::tree::Callee::Expr(_)) && c.callee.is_rand())
            }
            ExprKind::Lit(..) => self.text(d.origin) == "none",
            _ => false,
        };
        if !may_be_optional {
            return (
                self.check(d, &Want::Exactly(inner.clone(), site)),
                inner.clone(),
            );
        }
        let dv = self.synth(d);
        match &dv {
            Val::Typed(e) if matches!(e.ty, Type::Optional(_)) => {
                let v = self.fit(dv, &Want::Exactly(optional_ty.clone(), site));
                (v, optional_ty)
            }
            Val::Lit { lit: Lit::None, .. } => {
                let v = self.fit(dv, &Want::Exactly(optional_ty.clone(), site));
                (v, optional_ty)
            }
            _ => (
                self.fit(dv, &Want::Exactly(inner.clone(), site)),
                inner.clone(),
            ),
        }
    }

    /// D-NEVER-NONE at `a ?? d`'s `??`, `a` being of type `t`, which has no
    /// none; the fix drops ` ?? d` (optional_chain.rs ▸ never_used).
    fn default_never_used(&mut self, origin: Origin, a: &Expr<'a>, d: &Expr<'a>, t: &Type) {
        let src = self.files[origin.file.0 as usize].source();
        let (from, to) = (a.origin.span.end as usize, d.origin.span.start as usize);
        let Some(q) = src.get(from..to).and_then(|s| s.find("??")) else {
            return;
        };
        let op = from + q;
        let (subject, rhs) = (self.text(a.origin), self.text(d.origin));
        let why = crate::conditions::value_why(&self.decls.old(t));
        let test = format!("?? {rhs}");
        let action = format!("drop ?? {rhs}");
        let at = Origin {
            span: Span {
                start: op as u32,
                end: op as u32 + 2,
            },
            ..origin
        };
        let diag = self.catalog(
            Code::NeverNone,
            at,
            &[
                ("subject", subject),
                ("why", &why),
                ("test", &test),
                ("outcome", "is never used"),
                ("action", &action),
            ],
        );
        let (fs, fe) = (a.origin.span.end as usize, d.origin.span.end as usize);
        let old = &src[fs..fe];
        let span = self.files[origin.file.0 as usize].span(fs, fe);
        let diag = diag
            .with_fix(span, old, "")
            .expect("D-NEVER-NONE is fixable at a ??");
        self.report(diag);
    }

    /// `base[ix]`: the element of an array or ring, the index `Integer`
    /// (part 12 ▸ Positions); another array's index or table's row is
    /// D-TYPE-MISMATCH, and a constant outside an array of known length
    /// D-LITERAL-RANGE (typed_index.rs).
    #[inline(never)]
    pub(super) fn index(&mut self, origin: Origin, base: &Expr<'a>, ix: &Expr<'a>) -> Val {
        if let Some(why) = self.raster_index(base, ix) {
            return Val::unknown(origin, why);
        }
        let b = self.synth(base);
        let b = self.settle(b);
        let chained = self.chained_at(origin, base);
        let base_text = self.text(base.origin).to_owned();
        let iv = self.synth(ix);
        let e = match b {
            Val::Typed(e) => e,
            Val::Unknown { why, .. } => return Val::unknown(origin, why),
            v => {
                let why = self.defect(v.origin(), "an indexed value left untyped".to_owned());
                return Val::unknown(origin, why);
            }
        };
        let recv = match (&e.ty, chained) {
            (Type::Optional(inner), true) => (**inner).clone(),
            (t, _) => t.clone(),
        };
        let Some((elem, len)) = self.indexed(&e, &recv) else {
            if let Some(why) = self.no_array_indexed(base.origin, &recv) {
                return Val::unknown(origin, why);
            }
            let why = self.defect(
                origin,
                format!("not yet elaborated: an index of {}", self.decls.name(&recv)),
            );
            return Val::unknown(origin, why);
        };
        // A failed index is an Error node; the element's type does not
        // depend on it (part 12 ▸ Unknown is poison; review rv76 F4).
        let index = match self.index_value(iv, &e, &base_text, len, origin) {
            Val::Unknown { why, origin: at } => Val::Typed(self.error_expr(at, why)),
            v => v,
        };
        match index {
            Val::Typed(index) => {
                let ty = if chained { optional(elem) } else { elem };
                Val::Typed(Typed {
                    ty,
                    origin,
                    kind: TKind::Index {
                        base: Box::new(e),
                        index: Box::new(index),
                    },
                })
            }
            Val::Unknown { why, .. } => Val::unknown(origin, why),
            v => {
                let why = self.defect(v.origin(), "an index left untyped".to_owned());
                Val::unknown(origin, why)
            }
        }
    }

    /// Index `iv` of `base` (written `base_text`, `len` elements where
    /// known) in the indexing at `whole`.
    pub(super) fn index_value(
        &mut self,
        iv: Val,
        base: &Typed,
        base_text: &str,
        len: Option<u32>,
        whole: Origin,
    ) -> Val {
        let site = Site::index(base_text);
        if let (Val::Lit { lit, origin }, Some(len)) = (&iv, len)
            && let Some(x) = lit.int()
            && !(0..i64::from(len)).contains(&x)
        {
            let why = self.index_range(x, *origin, base_text, len, whole);
            return Val::unknown(*origin, why);
        }
        // An `if` of literals: each value out of range is refused as that
        // literal alone would be, in the same words (review rv46 S2).
        if let (Val::Pending(p), Some(len)) = (&iv, len) {
            let mut why = None;
            for (x, at) in literal_ints(&p.then, &p.otherwise) {
                if !(0..i64::from(len)).contains(&x) {
                    why = Some(self.index_range(x, at, base_text, len, whole));
                }
            }
            if let Some(why) = why {
                return Val::unknown(p.origin, why);
            }
        }
        // Another array's index, or another table's row, where this
        // array's is expected (question 332).
        if let Val::Typed(i) = &iv
            && let Type::Index(..) | Type::Row(..) = i.ty
            && let Some(own) = self.own_index(base)
            && own != i.ty
        {
            return self.fit(iv, &Want::Exactly(own, site));
        }
        // The array's own index stays itself (part 12 ▸ The typed AST:
        // an index is an integer, an `Index` or a `Row`).
        if let (Val::Typed(i), Some(own)) = (&iv, self.own_index(base))
            && i.ty == own
        {
            return iv;
        }
        // A literal stands for an array's index, but never makes a row
        // (03 ▸ Tables), so a table's literal index is an integer, as
        // today's checker reads `items[0]`.
        let table = matches!(base.kind, TKind::Name(ldh_ir::ast::Name::Table(_)));
        if let Some(own) = self.own_index(base)
            && iv.waiting()
            && !table
        {
            return self.fit(iv, &Want::Exactly(own, site));
        }
        self.fit(iv, &Want::Integer(site))
    }

    /// The typed index of a top-level array read by its name, or the row
    /// of a table (03 ▸ Tables: a row indexes its table).
    fn own_index(&self, base: &Typed) -> Option<Type> {
        let g = match base.kind {
            TKind::Name(ldh_ir::ast::Name::Global(g)) => g,
            TKind::Name(ldh_ir::ast::Name::Table(t)) => return self.decls.row_type(t),
            _ => return None,
        };
        let n = self.decls.index_len(g)?;
        let w = if n <= 256 {
            ldh_ir::ast::IndexWidth::U8
        } else {
            ldh_ir::ast::IndexWidth::U16
        };
        Some(Type::Index(g, w))
    }

    /// D-LITERAL-RANGE at constant index `x` (at `at`) outside an array of
    /// `len` elements written `base_text` (typed_index.rs ▸ range).
    fn index_range(
        &mut self,
        x: i64,
        at: Origin,
        base_text: &str,
        len: u32,
        whole: Origin,
    ) -> super::Reported {
        let (value, ty) = (x.to_string(), format!("an index of {base_text}"));
        let place = self.text(whole).to_owned();
        let d = if len == 0 {
            self.catalog_also(
                Code::LiteralRange,
                at,
                &[("value", &value), ("ty", &ty), ("place", &place)],
            )
        } else {
            let max = (len - 1).to_string();
            self.catalog(
                Code::LiteralRange,
                at,
                &[
                    ("value", &value),
                    ("ty", &ty),
                    ("max", &max),
                    ("place", &place),
                ],
            )
        };
        let d = d.with_remedy(crate::typed_index::remedy(len));
        self.report(d)
    }

    /// What indexing `e`, of type `recv`, gives and how many elements it
    /// has where that is known: an array's or ring's element, or a pool's
    /// `Kind?` (03 ▸ Optional references: a pool subscript is `Kind?`),
    /// its capacity the pool's where `e` names it; a protocol's pool
    /// parameter's `P?`, as its `first` is (03 ▸ Pool parameters, Revision
    /// 143). None for anything else.
    /// Out of line: `index` is on the nested-expression recursion.
    #[inline(never)]
    pub(super) fn indexed(&self, e: &Typed, recv: &Type) -> Option<(Type, Option<u32>)> {
        match recv {
            Type::Array(t, n) => Some(((**t).clone(), Some(*n))),
            Type::Ring(t, _) => Some(((**t).clone(), None)),
            Type::Pool(k) => {
                let cap = match &e.kind {
                    TKind::Name(ldh_ir::ast::Name::Pool(p)) => self
                        .decls
                        .syms
                        .pools
                        .get(self.decls.pools.name(p.0))
                        .and_then(|p| p.capacity),
                    _ => None,
                };
                Some((Type::Optional(Box::new(Type::Kind(*k))), cap))
            }
            Type::ProtocolPool(p) => Some((Type::Optional(Box::new(Type::Protocol(*p))), None)),
            _ => None,
        }
    }
}

/// The integer literal values of an `if` whose values are `then` and
/// `otherwise`, each with its origin, through nested waiting `if`s.
fn literal_ints(then: &Val, otherwise: &Val) -> Vec<(i64, Origin)> {
    let mut out = Vec::new();
    let mut stack = vec![otherwise, then];
    while let Some(v) = stack.pop() {
        match v {
            Val::Lit { lit, origin } => out.extend(lit.int().map(|x| (x, *origin))),
            Val::Pending(p) => {
                stack.push(&p.otherwise);
                stack.push(&p.then);
            }
            _ => {}
        }
    }
    out
}

/// A chain's link value: its type made optional.
fn link(v: Val) -> Val {
    match v {
        Val::Typed(mut e) => {
            e.ty = optional(e.ty);
            e.kind = match e.kind {
                TKind::Field { base, field } => TKind::OptField { base, field },
                TKind::Alive(r) => TKind::OptAlive(r),
                k => k,
            };
            Val::Typed(e)
        }
        v => v,
    }
}

impl Elab<'_, '_> {
    /// Whether `e`, stored with no expected type, may carry a chain's
    /// optional value: it stands in a chain, or is a `??`, optional where
    /// its default is (`h?.hp ?? none`; review rv63 F7).
    pub(super) fn stored_chain(&self, e: &Expr<'_>) -> bool {
        self.in_chain(e) || matches!(e.kind, ExprKind::Coalesce(..))
    }

    /// Whether `e` stands in a chain: a `?.` link, or a member or index of
    /// one (optional_chain.rs ▸ in_chain). Parentheses end a chain (03 ▸
    /// Optional references, Revision 83: `(b?.xs)[0]` reads through what
    /// may be none, the flow walk's D-OPTIONAL-UNCHECKED).
    pub(super) fn in_chain(&self, e: &Expr<'_>) -> bool {
        let mut at = e;
        loop {
            match &at.kind {
                ExprKind::OptField(..) => return true,
                ExprKind::Field(b, _) | ExprKind::Index(b, _) => {
                    if self.base_parenthesized(at.origin, b) {
                        return false;
                    }
                    at = b;
                }
                _ => return false,
            }
        }
    }

    /// Whether `part`, the base of the member or index at `whole`, is
    /// written in parentheses: the Core drops them, so the source between
    /// the two starts says so.
    pub(super) fn base_parenthesized(&self, whole: Origin, part: &Expr<'_>) -> bool {
        let (from, to) = (whole.span.start as usize, part.origin.span.start as usize);
        part.origin.file == whole.file
            && from < to
            && self.files[whole.file.0 as usize]
                .source()
                .get(from..to)
                .is_some_and(|s| s.trim_start().starts_with('('))
    }

    /// Whether `base`, read at `whole` by a member or index, stands in a
    /// chain (and is not parenthesized).
    pub(super) fn chained_at(&self, whole: Origin, base: &Expr<'_>) -> bool {
        !self.base_parenthesized(whole, base) && self.in_chain(base)
    }
}
