//! The rules on a pattern's shape against the type it matches (03 ▸
//! Unions; rulings ▸ Twenty-fifth round 1 and 3), which the elaborator
//! runs where it decides that type (elab/pattern_checks.rs; design part 12
//! ▸ Where the checks no judge owns live): D-PATTERN-MISSING-PAYLOAD,
//! D-BARE-MEMBER at a member written bare in a `match` arm, and a
//! qualified pattern that names nothing (D-UNKNOWN-NAME) or another type
//! than the matched value's (D-TYPE-MISMATCH). The rules on a whole
//! `match` and a `let`'s pattern are match_rules.rs's. They read the CST
//! pattern, the symbols and the matched type, nothing of a body's locals.
//! An Unknown matched type is poison: only what the pattern names alone
//! is judged there.

use ldh_diag::{Code, Diagnostic};
use ldh_syntax::Parse;
use ldh_syntax::ast::{Name, Pattern, PatternShape};

use crate::implicit::Members;
use crate::symbols::{Def, Symbols, VariantSig};
use crate::ty::{AssetKind, Ty};

/// Where a pattern stands. A single name at the root of a `let`, `if let`
/// or `for` pattern only binds, since nothing else could stand there; in a
/// `match` arm or a variant's sub-pattern it could have meant a member,
/// which D-BARE-MEMBER catches (the note under rulings ▸ Twenty-eighth
/// round 4).
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum PatternAt {
    Binding,
    Matching,
}

/// What a pattern path's qualifier names.
pub(crate) enum Qualifier<'a> {
    /// A single name, or a longer path this module does not read.
    None,
    /// An enum or union, by its type name (`Mood`, `lead.Hat`), with the
    /// member written after it.
    Typed(Ty, Name<'a>),
    /// Nothing an enum or union is: D-UNKNOWN-NAME where reported.
    Untyped,
}

/// The rules' view of the program: its symbols as the pattern's file sees
/// them and that file's parse; the diagnostics found, to be reported by
/// the caller (which names the item).
pub(crate) struct Rules<'a, 's> {
    pub syms: &'s Symbols<'a>,
    pub parse: &'a Parse,
    pub diags: Vec<Diagnostic>,
}

impl<'a, 's> Rules<'a, 's> {
    pub fn new(syms: &'s Symbols<'a>, parse: &'a Parse) -> Self {
        Rules {
            syms,
            parse,
            diags: Vec::new(),
        }
    }

    pub(crate) fn catalog(
        &self,
        code: Code,
        start: usize,
        end: usize,
        args: &[(&str, &str)],
    ) -> Diagnostic {
        Diagnostic::from_catalog(code, self.parse.span(start, end), args)
            .expect("08's template, filled with its holes")
    }

    /// The pattern rules on `p`, matched against a value of type `ty` at
    /// `at`, written in a `decl` (`match`, `let`, `if let`, …).
    pub fn pattern(&mut self, p: Pattern<'a>, ty: &Ty, at: PatternAt, decl: &str) {
        let shape = p.shape();
        if let PatternShape::Path { path, subs } = &shape
            && self.matches_nothing(p, path, ty, decl)
        {
            self.subs(subs.clone().unwrap_or_default(), None, decl);
            return;
        }
        match shape {
            PatternShape::Path { path, subs: None } if path.len() == 1 => {
                let name = path[0];
                if let Some(members) = Members::of(ty)
                    && at == PatternAt::Matching
                    && self.has_member(members, name.text)
                {
                    self.bare_member(name, members);
                }
            }
            PatternShape::Path { path, subs } if path.len() == 1 => {
                // `Heal(t)`: never a binder, since a binder has no payload.
                let name = path[0];
                let variant = self.variant_in(ty, name.text);
                if let (Some(members), Some(_)) = (Members::of(ty), &variant) {
                    self.bare_member(name, members);
                }
                self.subs(subs.unwrap_or_default(), variant.as_ref(), decl);
            }
            PatternShape::Path { path, subs: None } => self.missing_payload(p, &path, ty),
            PatternShape::Path {
                path,
                subs: Some(subs),
            } => {
                let variant = self.variant_of(&path, ty).map(|(_, v)| v.clone());
                self.subs(subs, variant.as_ref(), decl);
            }
            PatternShape::Member { name, subs } => {
                let variant = self.member_pattern(p, name, subs.is_some(), ty);
                if let Some(subs) = subs {
                    self.subs(subs, variant.as_ref(), decl);
                }
            }
            PatternShape::Tuple(subs) => {
                for sub in subs {
                    self.pattern(sub, &Ty::Unknown, at, decl);
                }
            }
            _ => {}
        }
    }

    /// Whether qualified path `path` names nothing, or another type than
    /// `ty`: then `p` matches nothing, and its sub-patterns are untyped.
    pub fn matches_nothing(
        &mut self,
        p: Pattern<'a>,
        path: &[Name<'a>],
        ty: &Ty,
        decl: &str,
    ) -> bool {
        self.qualified_names_nothing(path) || self.qualified_of_another_type(p, path, ty, decl)
    }

    /// A variant's sub-patterns, typed by its payload fields in order.
    fn subs(&mut self, subs: Vec<Pattern<'a>>, variant: Option<&VariantSig<'a>>, decl: &str) {
        for (i, sub) in subs.into_iter().enumerate() {
            let fty = variant
                .and_then(|v| v.fields.get(i))
                .map_or(Ty::Unknown, |f| f.ty.clone());
            self.pattern(sub, &fty, PatternAt::Matching, decl);
        }
    }

    /// Whether the enum, union or table has a member, variant or row named
    /// `name`.
    pub(crate) fn has_member(&self, members: Members<'_>, name: &str) -> bool {
        match members {
            Members::Enum(e) => self
                .syms
                .enum_members(e)
                .is_some_and(|ms| ms.contains(&name)),
            Members::Union(u) => self
                .syms
                .unions
                .get(u)
                .is_some_and(|vs| vs.iter().any(|v| v.name == name)),
            Members::Row(t, _) => self
                .syms
                .tables
                .get(t)
                .is_some_and(|s| s.names.contains(&name)),
        }
    }

    /// The variant named `name` of the union `ty` names, if any.
    fn variant_in(&self, ty: &Ty, name: &str) -> Option<VariantSig<'a>> {
        let Some(Members::Union(u)) = Members::of(ty) else {
            return None;
        };
        self.syms
            .unions
            .get(u)?
            .iter()
            .find(|v| v.name == name)
            .cloned()
    }

    /// The variant a qualified pattern path names: in the qualifying union,
    /// else in the matched value's union.
    fn variant_of(&self, path: &[Name<'a>], ty: &Ty) -> Option<(&'a str, &VariantSig<'a>)> {
        let name = path.last()?.text;
        let union = match (path.len(), ty) {
            (2, _) => path[0].text,
            (_, Ty::Union(u)) => u.as_str(),
            _ => return None,
        };
        let (uname, vs) = self.syms.unions.get_key_value(union)?;
        vs.iter().find(|v| v.name == name).map(|v| (*uname, v))
    }

    /// `.name` against the matched type: D-UNKNOWN-NAME when the type lacks
    /// it, D-PATTERN-MISSING-PAYLOAD when a payload variant is written
    /// without sub-patterns. The variant, for its sub-patterns.
    fn member_pattern(
        &mut self,
        p: Pattern<'a>,
        name: Name<'a>,
        has_subs: bool,
        ty: &Ty,
    ) -> Option<VariantSig<'a>> {
        let Some(members) = Members::of(ty) else {
            // `.up` against a `u8`: as an is test's `x is .up` is.
            if has_no_members(ty) {
                let qualified = format!("{}.{}", ty.clone().defaulted(), name.text);
                self.unknown(&qualified, "", name.token.start, name.token.end());
            }
            return None;
        };
        if !self.has_member(members, name.text) {
            self.unknown_member(members.name(), name);
            return None;
        }
        let variant = self.variant_in(ty, name.text)?;
        if !has_subs && !variant.fields.is_empty() {
            let union = members.name().to_owned();
            self.missing_payload_at(p, &union, &variant);
        }
        Some(variant)
    }

    /// D-PATTERN-MISSING-PAYLOAD for `Action.Heal`, a qualified payload
    /// variant with no sub-patterns.
    fn missing_payload(&mut self, p: Pattern<'a>, path: &[Name<'a>], ty: &Ty) {
        if path.len() != 2 {
            return;
        }
        let Some((union, variant)) = self
            .variant_of(path, ty)
            .filter(|(_, v)| !v.fields.is_empty())
            .map(|(u, v)| (u, v.clone()))
        else {
            return;
        };
        self.missing_payload_at(p, union, &variant);
    }

    /// D-PATTERN-MISSING-PAYLOAD on `p`, a pattern for `variant` of `union`
    /// written without its payload; the fix writes one `_` per field.
    fn missing_payload_at(&mut self, p: Pattern<'a>, union: &str, variant: &VariantSig<'a>) {
        let payload = variant
            .fields
            .iter()
            .map(|f| format!("{}: {}", f.name, f.ty))
            .collect::<Vec<_>>()
            .join(", ");
        let binds = variant
            .fields
            .iter()
            .map(|f| f.name)
            .collect::<Vec<_>>()
            .join(", ");
        let (start, end) = p.syntax().range();
        let written = p.syntax().text();
        let wildcards = vec!["_"; variant.fields.len()].join(", ");
        let ignored = format!("{written}({wildcards})");
        let d = self
            .catalog(
                Code::PatternMissingPayload,
                start,
                end,
                &[
                    ("written", written),
                    ("ty", union),
                    ("variant", variant.name),
                    ("payload", &payload),
                    ("ignored", &ignored),
                    ("binds", &binds),
                ],
            )
            .with_fix(self.parse.span(start, end), written, ignored.clone())
            .expect("D-PATTERN-MISSING-PAYLOAD is fixable");
        self.diags.push(d);
    }

    /// D-BARE-MEMBER at `name`, a member of `members` written bare.
    fn bare_member(&mut self, name: Name<'a>, members: Members<'_>) {
        let start = name.token.start;
        let d = self
            .catalog(
                Code::BareMember,
                start,
                name.token.end(),
                &[
                    ("name", name.text),
                    ("what", members.what()),
                    ("ty", members.name()),
                ],
            )
            .with_fix(self.parse.span(start, start), "", ".")
            .expect("D-BARE-MEMBER is fixable");
        self.diags.push(d);
    }

    /// D-UNKNOWN-NAME for `name` over `start..end`, with the nearest names
    /// when `nearest` is not empty, and the `use` that would bring it as
    /// remedy and fix (nearest.rs ▸ report_unknown).
    fn unknown(&mut self, name: &str, nearest: &str, start: usize, end: usize) {
        let span = self.parse.span(start, end);
        let d = if nearest.is_empty() {
            Diagnostic::from_catalog_also(Code::UnknownName, span, &[("name", name)])
                .expect("08's second wording for D-UNKNOWN-NAME")
        } else {
            Diagnostic::from_catalog(
                Code::UnknownName,
                span,
                &[("name", name), ("nearest", nearest)],
            )
            .expect("08's template for D-UNKNOWN-NAME")
        };
        let d = match self.syms.missing_use(name) {
            Some(line) => crate::nearest::missing_use_fix(d, self.parse, &line),
            None => d,
        };
        self.diags.push(d);
    }

    /// D-UNKNOWN-NAME for member `name` that type `ty` lacks, named with its
    /// type (`Dir.sideways`), the nearest members suggested.
    fn unknown_member(&mut self, ty: &str, name: Name<'a>) {
        let members: Vec<&str> = match self.syms.enum_members(ty) {
            Some(ms) => ms.clone(),
            None => match self.syms.unions.get(ty) {
                Some(vs) => vs.iter().map(|v| v.name).collect(),
                None => self
                    .syms
                    .tables
                    .get(ty)
                    .map(|t| t.names.clone())
                    .unwrap_or_default(),
            },
        };
        let qualified = format!("{ty}.{}", name.text);
        let near: Vec<String> = crate::nearest::closest(name.text, members.iter().copied())
            .into_iter()
            .map(|m| format!("{ty}.{m}"))
            .collect();
        self.unknown(
            &qualified,
            &near.join(", "),
            name.token.start,
            name.token.end(),
        );
        if let Some(r) = self.syms.part_variant_remedy(ty, name.text)
            && let Some(d) = self.diags.pop()
        {
            self.diags.push(d.with_remedy(r));
        }
    }

    /// What `path`'s qualifier names, without reporting.
    pub(crate) fn qualifier(&self, path: &[Name<'a>]) -> Qualifier<'a> {
        match path {
            [q, member] => match self.syms.def(q.text) {
                Some(Def::Enum) => Qualifier::Typed(Ty::Enum(q.text.to_owned()), *member),
                Some(Def::Union) => Qualifier::Typed(Ty::Union(q.text.to_owned()), *member),
                // A table's row, `foe_kinds.SLIME` (question 300).
                Some(Def::Table) => match self.syms.row_of(q.text) {
                    Some(t) => Qualifier::Typed(t, *member),
                    None => Qualifier::None,
                },
                _ => Qualifier::Untyped,
            },
            [sprite, ty, member]
                if self.syms.def(sprite.text) == Some(Def::Asset(AssetKind::Sprite)) =>
            {
                match self.syms.part_enum(sprite.text, ty.text) {
                    Some(t) => Qualifier::Typed(t, *member),
                    None => Qualifier::Untyped,
                }
            }
            _ => Qualifier::None,
        }
    }

    /// A qualified pattern that names nothing: `Mod.calm` (no such type),
    /// `Rr.calm` (`Rr` a record), `lead.Cap.bare` (no such part's enum),
    /// `Mood.nosuch` and `lead.Hat.nosuch` (no such member) are
    /// D-UNKNOWN-NAME, and match nothing. True when it names nothing.
    fn qualified_names_nothing(&mut self, path: &[Name<'a>]) -> bool {
        let (ty, member) = match self.qualifier(path) {
            Qualifier::None => return false,
            Qualifier::Untyped => {
                if let [q, member] = path {
                    return self.qualifier_names_nothing(*q, *member);
                }
                if let Some(reported) = self.through_part_field(path) {
                    return reported;
                }
                let (start, end) = (path[0].token.start, path[1].token.end());
                let name = &self.parse.source()[start..end];
                self.unknown(name, "", start, end);
                return true;
            }
            Qualifier::Typed(ty, member) => (ty, member),
        };
        let Some(members) = Members::of(&ty) else {
            return false;
        };
        if self.has_member(members, member.text) {
            return false;
        }
        self.unknown_member(members.name(), member);
        true
    }

    /// `Q.m` where `Q` names nothing an enum or union is: D-UNKNOWN-NAME
    /// for the path where `Q` is declared as something else (a record). An
    /// imported name or a module's member is not read here, and an
    /// undeclared `Q` is the resolver's D-UNKNOWN-NAME, so neither is
    /// reported here. True when `Q` is no enum or union.
    fn qualifier_names_nothing(&mut self, q: Name<'a>, member: Name<'a>) -> bool {
        match self.syms.def(q.text) {
            Some(Def::Enum | Def::Union) => false,
            Some(Def::Imported | Def::Module) | None => true,
            Some(_) => {
                let qualified = format!("{}.{}", q.text, member.text);
                self.unknown(&qualified, "", q.token.start, member.token.end());
                true
            }
        }
    }

    /// `lead.hat.bare` as a pattern, through the part's field where its
    /// enum `lead.Hat` belongs (review rv11 L1): D-UNKNOWN-NAME for the
    /// whole path, the enum's variant suggested. Some(true) when reported;
    /// None where the middle segment is not a part's field.
    fn through_part_field(&mut self, path: &[Name<'a>]) -> Option<bool> {
        let [sprite, field, member] = path else {
            return None;
        };
        let Ty::Enum(enum_name) = self.syms.sprite_member(sprite.text, field.text)? else {
            return None;
        };
        let suggested = if self.has_member(Members::Enum(&enum_name), member.text) {
            format!("{enum_name}.{}", member.text)
        } else {
            enum_name.clone()
        };
        let (start, end) = (sprite.token.start, member.token.end());
        let written = &self.parse.source()[start..end];
        self.unknown(written, &suggested, start, end);
        Some(true)
    }

    /// `Mood.up` matched against a `Dir`: a qualified pattern whose type is
    /// another enum or union than the matched value's is D-TYPE-MISMATCH,
    /// and matches nothing. True when reported.
    fn qualified_of_another_type(
        &mut self,
        p: Pattern<'a>,
        path: &[Name<'a>],
        ty: &Ty,
        decl: &str,
    ) -> bool {
        let Qualifier::Typed(named, _) = self.qualifier(path) else {
            return false;
        };
        let Some(qualifier) = Members::of(&named).map(|m| m.name().to_owned()) else {
            return false;
        };
        // A matched type with no members (`u8`) is another type too, as in
        // an is test; an Unknown one says nothing.
        let want = match Members::of(ty) {
            Some(subject) if qualifier == subject.name() => return false,
            Some(subject) => subject.name().to_owned(),
            None if has_no_members(ty) => ty.clone().defaulted().to_string(),
            None => return false,
        };
        let (start, end) = p.syntax().range();
        let place = pattern_place(decl);
        let d = self.catalog(
            Code::TypeMismatch,
            start,
            end,
            &[
                ("want", &want),
                ("place", &place),
                ("got", &qualifier),
                ("expr", p.syntax().text()),
            ],
        );
        self.diags.push(d);
        true
    }
}

/// D-TYPE-MISMATCH's place for a pattern written in a `decl` (`match`,
/// `if let`, `guard let`, `let`): `a match pattern`, `an if let pattern`.
pub(crate) fn pattern_place(decl: &str) -> String {
    let article = if decl.starts_with('i') { "an" } else { "a" };
    format!("{article} {decl} pattern")
}

/// Whether `ty` is a known type that has no members or variants, against
/// which a member pattern matches nothing: not Unknown (which absorbs),
/// not an enum or union.
fn has_no_members(ty: &Ty) -> bool {
    !matches!(ty, Ty::Unknown | Ty::Unit) && Members::of(ty).is_none()
}
