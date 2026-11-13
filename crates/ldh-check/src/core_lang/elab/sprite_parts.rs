//! A sprite's parts (03 ▸ A sprite's parts, and a scene's `loading`; 04 §7
//! ▸ Sprite parts): each part declares an enum of its variants, `lead.Hat`
//! for `part hat`, numbered after the program's own enums, and a field of
//! that type on the sprite's name, `Name::Part`, read anywhere and written
//! as a place; a parted sprite also has a read-only `pending`,
//! `Name::Pending`. Where a part may be written (where `settile` may be
//! called) is not judged here.

use ldh_ir::ast::{AssetId, EnumDecl, EnumId, Name, Origin, PartDecl, Type};

use super::{Decls, Elab, Reported};
use crate::parts::{PENDING, PartSig, enum_name};

/// Each sprite's parts, as (sprite, part) in their enums' name order: part
/// enum `i` is `EnumId(declared enums + i)`.
pub(super) fn part_enums<'a>(syms: &crate::symbols::Symbols<'a>) -> Vec<(&'a str, &'a str)> {
    let mut out: Vec<(&'a str, &'a str)> = syms
        .sprite_parts
        .iter()
        .flat_map(|(s, ps)| ps.iter().map(move |p| (*s, p.name)))
        .collect();
    out.sort_by_key(|(s, p)| enum_name(s, p));
    out
}

impl<'a, 's> Decls<'a, 's> {
    /// The id of part enum `name` (`lead.Hat`).
    pub fn part_enum_id(&self, name: &str) -> Option<EnumId> {
        let i = self
            .part_enums
            .iter()
            .position(|(s, p)| enum_name(s, p) == name)?;
        Some(EnumId((self.enums.names().len() + i) as u32))
    }

    /// The part whose enum `id` is, where it is a part's.
    fn part_of(&self, id: EnumId) -> Option<(&'a str, &'s PartSig<'a>)> {
        let i = id.index().checked_sub(self.enums.names().len())?;
        let (sprite, part) = self.part_enums.get(i)?;
        Some((sprite, self.syms.sprite_part(sprite, part)?))
    }

    /// Enum `id`'s name: a declared enum's, or a part's (`lead.Hat`).
    pub fn enum_name(&self, id: EnumId) -> String {
        match self.part_of(id) {
            Some((_, p)) => p.enum_name.clone(),
            None => self.enums.name(id.0).to_owned(),
        }
    }

    /// Enum `id`'s members: a declared enum's, or a part's variants.
    pub fn enum_members(&self, id: EnumId) -> Option<Vec<&'a str>> {
        match self.part_of(id) {
            Some((_, p)) => Some(p.variants.clone()),
            None => self.syms.enums.get(self.enums.name(id.0)).cloned(),
        }
    }

    /// Sprite `sprite`'s parts, for its `AssetDecl`.
    pub fn part_decls(&self, sprite: &str) -> Vec<PartDecl> {
        let Some(parts) = self.syms.sprite_parts.get(sprite) else {
            return Vec::new();
        };
        parts
            .iter()
            .filter_map(|p| {
                Some(PartDecl {
                    name: p.name.to_owned(),
                    ty: self.part_enum_id(&p.enum_name)?,
                })
            })
            .collect()
    }

    /// Each part's enum, in id order, for the program's enums.
    pub fn part_enum_decls(&self, at: impl Fn(&str) -> Origin) -> Vec<EnumDecl> {
        self.part_enums
            .iter()
            .filter_map(|(s, p)| {
                let part = self.syms.sprite_part(s, p)?;
                Some(EnumDecl {
                    name: part.enum_name.clone(),
                    origin: at(s),
                    members: part.variants.iter().map(|v| (*v).to_owned()).collect(),
                })
            })
            .collect()
    }

    /// Member `m` of sprite `sprite` (`id`) where it is a part or a parted
    /// sprite's `pending`: its name and type. None for anything else (a
    /// frame or an animation is asked first, parts.rs ▸ sprite_member).
    pub fn sprite_part_member(&self, sprite: &str, id: AssetId, m: &str) -> Option<(Name, Type)> {
        if self.syms.sprite_look(sprite, m) {
            return None;
        }
        let parts = self.syms.sprite_parts.get(sprite)?;
        if m == PENDING {
            return Some((Name::Pending(id), Type::BOOL));
        }
        let i = parts.iter().position(|p| p.name == m)?;
        let ty = Type::Enum(self.part_enum_id(&parts[i].enum_name)?);
        Some((
            Name::Part {
                sprite: id,
                part: u16::try_from(i).ok()?,
            },
            ty,
        ))
    }
}

impl<'a> Elab<'a, '_> {
    /// The base of a place on sprite `sprite`, `lead.hat = …`: the part, or
    /// D-BUILTIN-READONLY at `at` where the place, written whole as
    /// `written_whole`, is its `pending`; None where the member is no part.
    pub(super) fn sprite_part_place(
        &mut self,
        sprite: &str,
        m: &str,
        at: Origin,
        written_whole: Option<&str>,
    ) -> Option<Result<(Name, Type), Reported>> {
        let (id, _) = self.decls.asset(sprite)?;
        let (name, ty) = self.decls.sprite_part_member(sprite, id, m)?;
        if let (Some(text), Name::Pending(_)) = (written_whole, name) {
            let d = self.catalog(ldh_diag::Code::BuiltinReadonly, at, &[("place", text)]);
            return Some(Err(self.report(d)));
        }
        Some(Ok((name, ty)))
    }
}
