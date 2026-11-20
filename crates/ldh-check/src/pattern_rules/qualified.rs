//! Qualified patterns (`Mood.calm`, `lead.Hat.bare`): what the qualifier
//! names, and the two rules on one that names nothing or another type.

use ldh_diag::Code;
use ldh_syntax::ast::{Name, Pattern};

use crate::implicit::Members;
use crate::symbols::Def;
use crate::ty::{AssetKind, Ty};

use super::{Qualifier, Rules, has_no_members, pattern_place};

impl<'a> Rules<'a, '_> {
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
    pub(super) fn qualified_names_nothing(&mut self, path: &[Name<'a>]) -> bool {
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
    pub(super) fn qualified_of_another_type(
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
        // A row's members are named by its table, its type `tb.Row`.
        let got = match &named {
            Ty::Row(..) => named.to_string(),
            _ => qualifier,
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
                ("got", &got),
                ("expr", p.syntax().text()),
            ],
        );
        self.diags.push(d);
        true
    }
}
