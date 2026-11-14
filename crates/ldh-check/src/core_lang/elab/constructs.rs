//! Constructions and the forms around them (design part 12 ▸ The core
//! language): `.member` by the expected type (03 ▸ Inference rule 2), a
//! tuple as a `v2`/`vel2` construction (03:28), an array literal (each
//! element `Exactly(element type)`; the array rule is array_rule.rs's),
//! `[]` into a ring and `x is .V`; a template string is template.rs's.
//! Wording is the deleted walk's (implicit.rs, annotation.rs, tuples.rs,
//! chain_misuse.rs ▸ list_items).

use ldh_diag::Code;
use ldh_ir::ast::{Expr as Typed, ExprKind as TKind, Origin, Type};

use super::super::tree::{Expr, Ident};
use super::contextual::target;
use super::members::ident_origin;
use super::work::Upstream;
use super::{Decls, Elab, Lit, Reported, Site, Val, Want};

impl<'a> Elab<'a, '_> {
    /// `.name` against the expected type: an enum's member, a union's
    /// variant with no payload, a table's row.
    pub(super) fn implicit_member(
        &mut self,
        origin: Origin,
        m: Option<Ident<'a>>,
        want: &Want,
    ) -> Val {
        let Some(m) = m else {
            return Val::unknown(origin, Reported::upstream(Upstream::Parser));
        };
        let Some((t, _)) = target(want) else {
            let why = self.member_without_type(origin, m);
            return Val::unknown(origin, why);
        };
        let t = t.clone();
        let at = ident_origin(origin, m.span);
        let typed = |kind: TKind| {
            Val::Typed(Typed {
                ty: t.clone(),
                origin,
                kind,
            })
        };
        let name = self.decls.name(&t);
        match &t {
            Type::Enum(_) | Type::Dir => match self.decls.member(&t, m.text) {
                Some(ix) => typed(TKind::Member(ix)),
                None => self.no_member(&t, &name, m, at),
            },
            Type::Union(_) | Type::Choice => match self.decls.variant(&t, m.text) {
                Some((ix, fields)) if fields.is_empty() => typed(TKind::Variant {
                    variant: ix,
                    payload: Vec::new(),
                }),
                Some((ix, _)) if let Some(v) = self.decls.defaulted_payload(&t, ix, origin) => {
                    Val::Typed(v)
                }
                Some((ix, _)) => self.bare_payload_variant(origin, &t, ix),
                None => self.no_member(&t, &name, m, at),
            },
            Type::Row(table, _) => match self.decls.row(*table, m.text) {
                Some(ix) => typed(TKind::Row(*table, ix)),
                None => {
                    let table_name = self.decls.tables.name(table.0).to_owned();
                    self.no_member(&t, &table_name, m, at)
                }
            },
            // A known type with no members (`let x: u8 = .up`).
            _ => {
                let why = self.memberless(&name, m.text, at);
                Val::unknown(origin, why)
            }
        }
    }

    /// `.name` with no type to take: Unknown after
    /// [`Self::member_without_type`].
    pub(super) fn member_no_type(&mut self, origin: Origin, m: Ident<'a>) -> Val {
        let why = self.member_without_type(origin, m);
        Val::unknown(origin, why)
    }

    /// D-ANNOTATION-NEEDED for `.name` with no expected type, its example
    /// each type declaring it, and its fix qualifying it where one type
    /// does (the walk's wording, annotation.rs, deleted); or
    /// D-UNKNOWN-NAME where no type declares it.
    fn member_without_type(&mut self, origin: Origin, m: Ident<'a>) -> Reported {
        let written = format!(".{}", m.text);
        let owners = self.member_owners(m.text);
        if owners.is_empty() {
            return self.unknown_named(&written, &[], ident_origin(origin, m.span));
        }
        let example = owners
            .iter()
            .map(|t| format!("{t}{written}"))
            .collect::<Vec<_>>()
            .join(" or ");
        let d = self.catalog(
            Code::AnnotationNeeded,
            origin,
            &[
                ("name", &written),
                ("why", "nothing here expects a type"),
                ("example", &example),
            ],
        );
        let d = match owners.as_slice() {
            [only] => {
                // `return.angry` may touch a keyword, which the type must
                // not glue onto (`returnMood.angry`).
                let src = self.files[origin.file.0 as usize].source();
                let start = origin.span.start as usize;
                let touches_word = src[..start]
                    .chars()
                    .next_back()
                    .is_some_and(|c| c.is_alphanumeric() || c == '_');
                let insert = if touches_word {
                    format!(" {only}")
                } else {
                    only.clone()
                };
                let at = ldh_ir::ast::Span {
                    start: origin.span.start,
                    end: origin.span.start,
                };
                d.with_fix(self.span(origin.file.0, at), "", insert)
                    .expect("D-ANNOTATION-NEEDED is fixable when one type declares the member")
            }
            _ => d,
        };
        self.report(d)
    }

    /// A tuple: a `v2` or `vel2` construction by the expected type, each
    /// component `Exactly(px)` or `Exactly(fx)`.
    pub(super) fn tuple(&mut self, origin: Origin, items: &[Expr<'a>], want: &Want) -> Val {
        let vector = match target(want) {
            Some((t @ (Type::V2 | Type::Vel2), _)) if items.len() == 2 => t.clone(),
            None if matches!(want, Want::Nothing) => {
                self.components_alone(items);
                let text = self.text(origin);
                let why = self.needs_annotation(origin, text, &format!("let p: v2 = {text}"));
                return Val::unknown(origin, why);
            }
            _ => {
                for i in items {
                    let _ = self.synth(i);
                }
                let why = self.construction_mismatch(origin, "a tuple", want);
                return Val::unknown(origin, why);
            }
        };
        let comp = if vector == Type::V2 {
            Type::PX
        } else {
            Type::FX
        };
        let text = self.text(origin).to_owned();
        let mut parts = Vec::new();
        for (axis, e) in ["x", "y"].into_iter().zip(items) {
            let site = Site::component(axis, &text, e.origin.span);
            parts.push(self.check(e, &Want::Exactly(comp.clone(), site)));
        }
        let y = parts.pop().expect("two components");
        let x = parts.pop().expect("two components");
        match (x, y) {
            (Val::Typed(x), Val::Typed(y)) => Val::Typed(Typed {
                ty: vector,
                origin,
                kind: TKind::Vector {
                    x: Box::new(x),
                    y: Box::new(y),
                },
            }),
            (x, y) => self.poisoned_parts(origin, &[x, y]),
        }
    }

    /// An array literal, each element `Exactly(element type)` of the
    /// expected array; with no expected type, its elements' one type.
    pub(super) fn list(&mut self, origin: Origin, items: &[Expr<'a>], want: &Want) -> Val {
        // `[]` into a ring is the empty ring (05-kernel-draw: `var todo:
        // ring<Seed, 32> = []`; review rv46 M3).
        if let (Some((t @ Type::Ring(..), _)), []) = (target(want), items) {
            return Val::Typed(Typed {
                ty: t.clone(),
                origin,
                kind: TKind::Array(Vec::new()),
            });
        }
        let Some((Type::Array(elem, n), site)) = target(want) else {
            return self.untyped_list(origin, items, want);
        };
        let (elem, n, site) = ((**elem).clone(), *n, site.clone());
        let vals: Vec<Val> = items
            .iter()
            .enumerate()
            .map(|(i, e)| {
                self.check(
                    e,
                    &Want::Exactly(elem.clone(), Site::element(i, e.origin.span)),
                )
            })
            .collect();
        if items.len() as u64 != u64::from(n) {
            let why = self.length_mismatch(origin, &elem, (n, items.len() as u64), &site);
            return Val::unknown(origin, why);
        }
        self.array_of(origin, vals, Type::Array(Box::new(elem), n))
    }

    /// D-TYPE-MISMATCH for an array of `got` elements where the place
    /// expects `want` (an array literal's, an array rule's B - A).
    pub(super) fn length_mismatch(
        &mut self,
        origin: Origin,
        elem: &Type,
        (want, got): (u32, u64),
        site: &Site,
    ) -> Reported {
        let got = Type::Array(
            Box::new(elem.clone()),
            u32::try_from(got).unwrap_or(u32::MAX),
        );
        let want = Type::Array(Box::new(elem.clone()), want);
        self.array_mismatch(origin, &want, &got, site)
    }

    /// D-TYPE-MISMATCH at `origin`, an array of type `got` where array type
    /// `want` of other lengths is expected.
    pub(super) fn array_mismatch(
        &mut self,
        origin: Origin,
        want: &Type,
        got: &Type,
        site: &Site,
    ) -> Reported {
        let got = self.decls.name(got);
        let want_text = self.decls.name(want);
        let text = self.text(origin);
        let d = self
            .catalog(
                Code::TypeMismatch,
                origin,
                &[
                    ("want", &want_text),
                    ("place", &site.place),
                    ("got", &got),
                    ("expr", text),
                ],
            )
            .with_remedy("use an array of the expected length, or change the declaration");
        self.report(d)
    }

    /// An array literal with no expected array type: under `Nothing`, its
    /// elements' one type where each is typed alike; else refused.
    fn untyped_list(&mut self, origin: Origin, items: &[Expr<'a>], want: &Want) -> Val {
        let vals: Vec<Val> = items
            .iter()
            .enumerate()
            .map(|(i, e)| {
                let v = self.synth(e);
                // A chain's optional value is no element (chain_misuse.rs
                // ▸ list_items).
                match v {
                    Val::Typed(x) => match super::fit_typed::chained_value(&x.ty) {
                        Some(inner) => {
                            let site = Site::element(i, e.origin.span);
                            let why = self.optional_result(x.origin, inner, &site);
                            Val::unknown(x.origin, why)
                        }
                        None => Val::Typed(x),
                    },
                    v => v,
                }
            })
            .collect();
        if !matches!(want, Want::Nothing) {
            let why = self.construction_mismatch(origin, "an array", want);
            return Val::unknown(origin, why);
        }
        // The elements' one type: a typed element's, which a literal
        // adapts to as beside a partner; with literals alone, the type
        // holding every value, as for an `if` of literals (review rv46).
        let first = vals.iter().find_map(|v| match v {
            Val::Typed(e) => Some(e.ty.clone()),
            _ => None,
        });
        let first = first.or_else(|| {
            let lits: Vec<Lit> = vals.iter().flat_map(super::operands::literals).collect();
            let all_waiting = !vals.is_empty() && vals.iter().all(Val::waiting);
            all_waiting
                .then(|| super::if_expr::default_scalar(&lits))
                .flatten()
                .map(Type::Scalar)
        });
        let vals: Vec<Val> = match &first {
            Some(t) if super::operands::number(t) => vals
                .into_iter()
                .zip(items)
                .enumerate()
                .map(|(i, (v, e))| {
                    if v.waiting() {
                        let w = Want::Exactly(t.clone(), Site::element(i, e.origin.span));
                        self.fit(v, &w)
                    } else {
                        v
                    }
                })
                .collect(),
            _ => vals,
        };
        // Map handles of several tilesets meet as a bare `map` (tile_calls.rs).
        let first = first.map(|t| Decls::elements_meet(t, &vals));
        match first {
            Some(t)
                if vals
                    .iter()
                    .all(|v| matches!(v, Val::Typed(e) if Decls::holds(&t, e))) =>
            {
                let n = vals.len() as u32;
                self.array_of(origin, vals, Type::Array(Box::new(t), n))
            }
            _ if vals.iter().any(|v| matches!(v, Val::Unknown { .. })) => {
                self.poisoned_parts(origin, &vals)
            }
            _ => {
                let text = self.text(origin);
                let why = self.needs_annotation(origin, text, &format!("let a: u8[N] = {text}"));
                Val::unknown(origin, why)
            }
        }
    }

    fn array_of(&mut self, origin: Origin, vals: Vec<Val>, ty: Type) -> Val {
        if vals.iter().any(|v| !matches!(v, Val::Typed(_))) {
            return self.poisoned_parts(origin, &vals);
        }
        let items = vals
            .into_iter()
            .map(|v| match v {
                Val::Typed(e) => e,
                _ => unreachable!("every element typed"),
            })
            .collect();
        Val::Typed(Typed {
            ty,
            origin,
            kind: TKind::Array(items),
        })
    }

    /// `x is .V` or `x is U.V`: the variant is looked up in the subject's
    /// own type (03 ▸ Inference rule 2); a qualifier naming another type
    /// is D-TYPE-MISMATCH (implicit.rs ▸ is_test).
    #[inline(never)]
    pub(super) fn is_test(
        &mut self,
        origin: Origin,
        subject: &Expr<'a>,
        union: Option<Ident<'a>>,
        variant: Option<Ident<'a>>,
    ) -> Val {
        let v = self.synth(subject);
        let v = self.settle(v);
        let Some(variant) = variant else {
            return Val::unknown(origin, Reported::upstream(Upstream::Parser));
        };
        let value = match v {
            Val::Typed(e) => e,
            Val::Unknown { why, .. } => return Val::unknown(origin, why),
            v => {
                let why = self.defect(v.origin(), "an is subject left untyped".to_owned());
                return Val::unknown(origin, why);
            }
        };
        let t = value.ty.clone();
        let name = self.decls.name(&t);
        let at = ident_origin(origin, variant.span);
        if let Some(q) = union
            && q.text != name
        {
            let why = self.is_of_another_type(origin, &name, q, variant);
            return Val::unknown(origin, why);
        }
        match &t {
            Type::Union(_) | Type::Choice => match self.decls.variant(&t, variant.text) {
                Some((ix, _)) => Val::Typed(Typed {
                    ty: Type::BOOL,
                    origin,
                    kind: TKind::Is {
                        value: Box::new(value),
                        variant: ix,
                    },
                }),
                None => self.no_member(&t, &name, variant, at),
            },
            // An optional `Dir` too (review rv50 F7): `is` tests a union.
            Type::Enum(_) | Type::Dir => {
                let why = self.is_on_an_enum(origin, &name, subject.origin);
                Val::unknown(origin, why)
            }
            Type::Optional(inner) if matches!(**inner, Type::Enum(_) | Type::Dir) => {
                let why = self.is_on_an_enum(origin, &name, subject.origin);
                Val::unknown(origin, why)
            }
            _ => {
                let why = self.unknown_named(&format!("{name}.{}", variant.text), &[], at);
                Val::unknown(origin, why)
            }
        }
    }

    /// D-TYPE-MISMATCH for `x is .V` on a value of enum `name` (or `Dir`),
    /// at the whole test: 03 defines `is` for unions only (rulings ▸
    /// Sixty-fifth round 1).
    fn is_on_an_enum(&mut self, origin: Origin, name: &str, subject: Origin) -> Reported {
        let d = self
            .catalog(
                Code::TypeMismatch,
                origin,
                &[
                    ("want", "a union"),
                    ("place", "an is test"),
                    ("got", name),
                    ("expr", self.text(subject)),
                ],
            )
            .with_remedy("compare an enum with ==");
        self.report(d)
    }

    /// D-TYPE-MISMATCH for `x is Q.V` where `Q` is not `x`'s type `want`.
    fn is_of_another_type(
        &mut self,
        origin: Origin,
        want: &str,
        q: Ident<'a>,
        v: Ident<'a>,
    ) -> Reported {
        let src = self.files[origin.file.0 as usize].source();
        let written = &src[q.span.start as usize..v.span.end as usize];
        let d = self.catalog(
            Code::TypeMismatch,
            origin,
            &[
                ("want", want),
                ("place", "an is test"),
                ("got", q.text),
                ("expr", written),
            ],
        );
        self.report(d)
    }

    /// Unknown after a part's error, or a defect where a part was left
    /// waiting.
    pub(super) fn poisoned_parts(&mut self, origin: Origin, parts: &[Val]) -> Val {
        if let Some(why) = parts.iter().find_map(|v| match v {
            Val::Unknown { why, .. } => Some(*why),
            _ => None,
        }) {
            return Val::unknown(origin, why);
        }
        let why = self.defect(origin, "a part left untyped".to_owned());
        Val::unknown(origin, why)
    }
}

/// Whether `t`, or the type it makes optional, has members a `.name` can
/// name: an enum, `Dir`, a union, a choice, a table's row.
pub(super) fn has_members(t: &Type) -> bool {
    let t = match t {
        Type::Optional(t) => t,
        t => t,
    };
    matches!(
        t,
        Type::Enum(_) | Type::Dir | Type::Union(_) | Type::Choice | Type::Row(..)
    )
}

/// Whether a `.member` beside a partner of type `t` under operator `at`
/// takes no type: arithmetic gives it none where `t` has no members; a
/// comparison names the partner's, and so does a compound assignment to a
/// number (`n += .up`), whose right side is the place's type.
pub(super) fn member_untyped_by(at: &super::operands::At, t: &Type) -> bool {
    let compound =
        at.whole.link == ldh_ir::ast::Link::Hidden(ldh_ir::ast::Hidden::CompoundOperator);
    !at.compares() && !has_members(t) && !(compound && matches!(t, Type::Scalar(_)))
}
