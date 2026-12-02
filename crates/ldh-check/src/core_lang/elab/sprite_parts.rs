//! A sprite's parts (03 ▸ A sprite's parts, and a scene's `loading`; 04 §7
//! ▸ Sprite parts): each part declares an enum of its variants, `lead.Hat`
//! for `part hat`, numbered after the program's own enums, and a field of
//! that type on the sprite's name, `Name::Part`, read anywhere and written
//! as a place; a parted sprite also has a read-only `pending`,
//! `Name::Pending`. Where a part may be written (where `settile` may be
//! called) is not judged here.

use ldh_ir::ast::{
    AssetId, EnumDecl, EnumId, Expr as Typed, ExprKind as TKind, FrameShift, Name, Origin,
    PartDecl, ShiftDecl, Type,
};

use super::super::resolve::Res;
use super::super::tree::{Expr, ExprKind, Ident};
use super::{Decls, Elab, Reported, Val};
use crate::parts::{PENDING, PartSig, enum_name};
use crate::symbols::Def;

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
                    path: p.file.map(super::asset_forms::unquote),
                    shifts: p
                        .shifts
                        .iter()
                        .map(|s| ShiftDecl {
                            when: s.when,
                            frames: s
                                .frames
                                .iter()
                                .map(|&(frame, dx, dy)| FrameShift { frame, dx, dy })
                                .collect(),
                            except: s.except.clone(),
                        })
                        .collect(),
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
    /// sprite's `pending`, or of a map declared `double` where it is that
    /// map's read-only `pending` (symbols.rs ▸ double_maps):
    /// its name and type. None for anything else (a frame or an animation
    /// is asked first, parts.rs ▸ sprite_member).
    pub fn sprite_part_member(&self, sprite: &str, id: AssetId, m: &str) -> Option<(Name, Type)> {
        if m == PENDING && self.syms.double_maps.contains(sprite) {
            return Some((Name::Pending(id), Type::BOOL));
        }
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
    /// `sprite.E.m` (`lead.Hat.narrow`, `inner` naming the sprite and `e`
    /// the enum's last word): variant `m` of a part's enum, its type that
    /// enum (03: "a variant may be written qualified"). None where
    /// `sprite.E` is no part's enum: a frame of the name wins (04 §7 ▸
    /// Sprite parts: "`lead.Hat.bare` there is the frame's member").
    #[inline(never)]
    pub(super) fn part_variant(
        &mut self,
        origin: Origin,
        inner: &Expr<'a>,
        e: &str,
        m: Ident<'a>,
    ) -> Option<Val> {
        let ExprKind::Name(sprite) = inner.kind else {
            return None;
        };
        let res = *self.names.by_origin.get(&inner.origin)?;
        if !matches!(res, Res::Item(Def::Asset(_))) || self.decls.syms.sprite_look(sprite, e) {
            return None;
        }
        let name = format!("{sprite}.{e}");
        let part = self
            .decls
            .syms
            .sprite_parts
            .get(sprite)?
            .iter()
            .find(|p| p.enum_name == name)?;
        let ty = Type::Enum(self.decls.part_enum_id(&part.enum_name)?);
        self.resolved(inner.origin, res);
        let at = super::members::ident_origin(origin, m.span);
        Some(match self.decls.member(&ty, m.text) {
            Some(ix) => Val::Typed(Typed {
                ty,
                origin,
                kind: TKind::Member(ix),
            }),
            None => self.no_member(&ty, &name, m, at),
        })
    }

    /// `m.pending` read on map `m` (`map`), declared `double`; a defect for
    /// any other member, which no leaf has elaborated.
    pub(super) fn map_member(&mut self, origin: Origin, map: &str, m: Ident<'a>) -> Val {
        let found = self
            .decls
            .asset(map)
            .and_then(|(id, _)| self.decls.sprite_part_member(map, id, m.text));
        match found {
            Some((name, ty)) => Val::Typed(Typed {
                ty,
                origin,
                kind: TKind::Name(name),
            }),
            None => {
                let why = self.defect(
                    origin,
                    format!("not yet elaborated: member {} of the map {map}", m.text),
                );
                Val::unknown(origin, why)
            }
        }
    }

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
