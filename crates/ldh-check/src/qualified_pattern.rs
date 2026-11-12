//! A qualified pattern path, `Mood.calm` or a part's `lead.Hat.bare`
//! (03 ▸ Unions; 03 ▸ A sprite's parts, Revision 30): what its qualifier
//! names, D-UNKNOWN-NAME when it names nothing or the type lacks the
//! member, and D-TYPE-MISMATCH when it names another type than the matched
//! value's. A pattern reads no frame, so a sprite's frame named like a
//! part's enum leaves `lead.Hat.bare` the enum's variant there.

use ldh_diag::Code;
use ldh_syntax::ast::{Name, Pattern};

use crate::check::Checker;
use crate::implicit::Members;
use crate::symbols::Def;
use crate::ty::{AssetKind, Ty};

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

impl<'a> Checker<'a, '_> {
    /// What `path`'s qualifier names, without reporting.
    pub(crate) fn pattern_qualifier(&self, path: &[Name<'a>]) -> Qualifier<'a> {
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
            [sprite, ty, member] if self.is_sprite(sprite.text) => {
                match self.syms.part_enum(sprite.text, ty.text) {
                    Some(t) => Qualifier::Typed(t, *member),
                    None => Qualifier::Untyped,
                }
            }
            _ => Qualifier::None,
        }
    }

    fn is_sprite(&self, name: &str) -> bool {
        self.syms.def(name) == Some(Def::Asset(AssetKind::Sprite))
    }

    /// A qualified pattern that names nothing: `Mod.calm` (no such type),
    /// `Rr.calm` (`Rr` a record), `lead.Cap.bare` (no such part's enum),
    /// `Mood.nosuch` and `lead.Hat.nosuch` (no such member) are
    /// D-UNKNOWN-NAME, and match nothing. True when reported.
    pub(crate) fn qualified_names_nothing(&mut self, path: &[Name<'a>]) -> bool {
        let (ty, member) = match self.pattern_qualifier(path) {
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
                self.report_unknown(name, "", start, end);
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
        self.report_unknown(written, &suggested, start, end);
        Some(true)
    }

    /// `Mood.up` matched against a `Dir`: a qualified pattern whose type is
    /// another enum or union than the matched value's is D-TYPE-MISMATCH,
    /// and matches nothing. True when reported.
    pub(crate) fn qualified_of_another_type(
        &mut self,
        p: Pattern<'a>,
        path: &[Name<'a>],
        ty: &Ty,
        decl: &str,
    ) -> bool {
        let Qualifier::Typed(named, _) = self.pattern_qualifier(path) else {
            return false;
        };
        let Some(qualifier) = Members::of(&named).map(|m| m.name().to_owned()) else {
            return false;
        };
        // A matched type with no members (`u8`) is another type too, as in
        // an is test (implicit.rs ▸ is_test); an Unknown one says nothing.
        let want = match Members::of(ty) {
            Some(subject) if qualifier == subject.name() => return false,
            Some(subject) => subject.name().to_owned(),
            None if has_no_members(ty) => ty.clone().defaulted().to_string(),
            None => return false,
        };
        let (start, end) = p.syntax().range();
        let place = format!("{} {decl} pattern", article(decl));
        let d = self.diagnostic(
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
        self.out.diags.push(d);
        true
    }
}

/// Whether `ty` is a known type that has no members or variants, against
/// which a member pattern matches nothing: not Unknown (which absorbs),
/// not an enum or union.
pub(crate) fn has_no_members(ty: &Ty) -> bool {
    !matches!(ty, Ty::Unknown | Ty::Unit) && Members::of(ty).is_none()
}

/// The article for a pattern's site: `an if let pattern`, `a match pattern`.
fn article(decl: &str) -> &'static str {
    if decl.starts_with('i') { "an" } else { "a" }
}
