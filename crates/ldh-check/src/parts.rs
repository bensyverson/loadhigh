//! A sprite's parts (03 ▸ A sprite's parts, and a scene's `loading`; 04 §7
//! ▸ Sprite parts): each part declares an enum of its variants, named for
//! the part with a capital (`lead.Hat` for `part hat`), and a field of that
//! type on the sprite's name; a parted sprite also has a read-only
//! `pending`. Here: collecting them, D-PART-NAME-TAKEN, and
//! D-PART-TYPE-WRITTEN (a part's enum is inferred and never written in
//! edition 1, open question 96).

use ldh_diag::Code;
use ldh_syntax::ast::{Item, Name, Node, PlaceSeg};

use crate::check::Checker;
use crate::symbols::Symbols;
use crate::ty::Ty;

/// The read-only field every parted sprite has.
pub const PENDING: &str = "pending";

/// One part of a sprite.
#[derive(Debug, Clone)]
pub struct PartSig<'a> {
    pub name: &'a str,
    /// Its enum's name, `lead.Hat`.
    pub enum_name: String,
    pub variants: Vec<&'a str>,
}

/// `lead.Hat` for part `hat` of sprite `lead`.
pub fn enum_name(sprite: &str, part: &str) -> String {
    let mut chars = part.chars();
    let head: String = chars
        .next()
        .map(|c| c.to_uppercase().collect())
        .unwrap_or_default();
    format!("{sprite}.{head}{}", chars.as_str())
}

impl<'a> Symbols<'a> {
    /// Collects sprite `item`'s parts, if it has any.
    pub(crate) fn fill_sprite(&mut self, name: &'a str, item: &Item<'a>) {
        let parts: Vec<PartSig<'a>> = item
            .sprite_parts()
            .iter()
            .filter_map(|p| {
                let part = p.name()?.text;
                Some(PartSig {
                    name: part,
                    enum_name: enum_name(name, part),
                    variants: p.variants().iter().map(|v| v.text).collect(),
                })
            })
            .collect();
        if !parts.is_empty() {
            self.sprite_parts.insert(name, parts);
        }
    }

    /// Part `field` of sprite `sprite`; the first, if two share the name.
    pub fn sprite_part(&self, sprite: &str, field: &str) -> Option<&PartSig<'a>> {
        self.sprite_parts
            .get(sprite)?
            .iter()
            .find(|p| p.name == field)
    }

    /// The type of member `field` of sprite `sprite` where it is a part or
    /// a parted sprite's `pending`; None for anything else (a frame).
    pub fn sprite_member(&self, sprite: &str, field: &str) -> Option<Ty> {
        if field == PENDING && self.sprite_parts.contains_key(sprite) {
            return Some(Ty::Bool);
        }
        self.sprite_part(sprite, field)
            .map(|p| Ty::Enum(p.enum_name.clone()))
    }

    /// The members of enum `name`: a declared enum's, a `std` module's, or
    /// a sprite part's.
    pub fn enum_members(&self, name: &str) -> Option<&Vec<&'a str>> {
        if let Some(ms) = self.enums.get(name) {
            return Some(ms);
        }
        let (sprite, _) = name.split_once('.')?;
        self.sprite_parts
            .get(sprite)?
            .iter()
            .find(|p| p.enum_name == name)
            .map(|p| &p.variants)
    }

    /// The part whose enum a written type path names, `lead.Hat`: (sprite,
    /// part).
    pub fn part_of_type(&self, path: &[Name<'a>]) -> Option<(&'a str, &'a str)> {
        let [sprite, ty] = path else {
            return None;
        };
        let want = format!("{}.{}", sprite.text, ty.text);
        self.sprite_parts
            .get(sprite.text)?
            .iter()
            .find(|p| p.enum_name == want)
            .map(|p| (sprite.text, p.name))
    }
}

impl<'a> Checker<'a, '_> {
    /// A place on sprite `sprite` whose first segment is a part or its
    /// `pending`: that member's type, refusing a write to `pending`
    /// (D-BUILTIN-READONLY). None where the first segment is neither.
    pub fn sprite_place(
        &mut self,
        sprite: &str,
        segs: &[PlaceSeg<'a>],
        text: &str,
        place: Node<'a>,
        write: bool,
    ) -> Option<Ty> {
        let Some(PlaceSeg::Field(f)) = segs.first() else {
            return None;
        };
        let ty = self.syms.sprite_member(sprite, f.text)?;
        if write && f.text == PENDING && segs.len() == 1 {
            self.report_at(Code::BuiltinReadonly, place, &[("place", text)]);
        }
        Some(ty)
    }

    /// D-PART-TYPE-WRITTEN at `start..end`, where a type names part
    /// `part`'s enum; the type is then Unknown.
    pub fn part_type_written(&mut self, sprite: &str, part: &str, start: usize, end: usize) -> Ty {
        let ty = enum_name(sprite, part);
        self.report(
            Code::PartTypeWritten,
            start,
            end,
            &[("ty", &ty), ("sprite", sprite), ("part", part)],
        );
        Ty::Unknown
    }

    /// D-PART-NAME-TAKEN: a part named `pending`, like one of the sprite's
    /// frames or animations, or like an earlier part (02 ▸ Revision 23).
    pub fn part_names(&mut self, item: &Item<'a>, sprite: &str) {
        let frames = item.sprite_frames();
        let anims = item.sprite_anims();
        let mut seen: Vec<&str> = Vec::new();
        for part in item.sprite_parts() {
            let Some(name) = part.name() else { continue };
            let n = name.text;
            let other = if n == PENDING {
                Some(format!("its built-in {n}"))
            } else if frames.iter().any(|f| f.text == n) {
                Some(format!("its frame {n}"))
            } else if anims.iter().any(|a| a.text == n) {
                Some(format!("its animation {n}"))
            } else if seen.contains(&n) {
                Some(format!("its part {n}"))
            } else {
                None
            };
            if let Some(other) = other {
                self.report(
                    Code::PartNameTaken,
                    name.token.start,
                    name.token.end(),
                    &[("part", n), ("sprite", sprite), ("other", &other)],
                );
            }
            seen.push(n);
        }
    }
}
