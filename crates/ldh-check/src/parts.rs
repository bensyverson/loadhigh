//! A sprite's parts (03 ▸ A sprite's parts, and a scene's `loading`; 04 §7
//! ▸ Sprite parts): each part declares an enum of its variants, named for
//! the part with a capital (`lead.Hat` for `part hat`), and a field of that
//! type on the sprite's name; a parted sprite also has a read-only
//! `pending`. Here: collecting them, D-PART-NAME-TAKEN, and a part's enum
//! as a type wherever a type stands (open question 96, option b) and as
//! the qualifier of a variant, `lead.Hat.narrow`.

use ldh_diag::{Code, Diagnostic};
use ldh_syntax::ast::{Item, Name, Node, PlaceSeg, TypeRef};

use crate::check::Checker;
use crate::symbols::{Def, Symbols, TypeError};
use crate::ty::{AssetKind, Ty};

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
    /// Collects sprite `item`'s parts, if it has any. A part whose enum's
    /// name an earlier part's has is D-PART-NAME-TAKEN and left out, so
    /// its uses are untyped rather than read as the earlier part's.
    pub(crate) fn fill_sprite(&mut self, name: &'a str, item: &Item<'a>) {
        let looks = item.sprite_frames().into_iter().chain(item.sprite_anims());
        self.sprite_looks
            .insert(name, looks.map(|n| n.text).collect());
        let mut parts: Vec<PartSig<'a>> = Vec::new();
        for p in item.sprite_parts() {
            let Some(part) = p.name().map(|n| n.text) else {
                continue;
            };
            let enum_name = enum_name(name, part);
            if parts.iter().any(|q| q.enum_name == enum_name) {
                continue;
            }
            parts.push(PartSig {
                name: part,
                enum_name,
                variants: p.variants().iter().map(|v| v.text).collect(),
            });
        }
        if !parts.is_empty() {
            self.sprite_parts.insert(name, parts);
        }
    }

    /// Part `field` of sprite `sprite`.
    pub fn sprite_part(&self, sprite: &str, field: &str) -> Option<&PartSig<'a>> {
        self.sprite_parts
            .get(sprite)?
            .iter()
            .find(|p| p.name == field)
    }

    /// Whether `field` is one of sprite `sprite`'s frames or animations.
    /// Such a member is that frame or animation whatever it is named
    /// (04 §7 ▸ Sprite parts, Revision 29), so it is asked first.
    pub fn sprite_look(&self, sprite: &str, field: &str) -> bool {
        self.sprite_looks
            .get(sprite)
            .is_some_and(|ls| ls.contains(&field))
    }

    /// The type of member `field` of sprite `sprite` where it is a part or
    /// a parted sprite's `pending`; None for anything else (a frame or an
    /// animation).
    pub fn sprite_member(&self, sprite: &str, field: &str) -> Option<Ty> {
        if self.sprite_look(sprite, field) {
            return None;
        }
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

    /// The sprite and part whose enum is `name`, `lead.Hat`.
    pub fn part_of_enum(&self, name: &str) -> Option<(&'a str, &PartSig<'a>)> {
        let (sprite, _) = name.split_once('.')?;
        let (sprite, parts) = self.sprite_parts.get_key_value(sprite)?;
        Some((*sprite, parts.iter().find(|p| p.enum_name == name)?))
    }

    /// D-UNKNOWN-NAME's remedy for `.member` that part enum `ty` lacks
    /// (08's wording for that case): a variant is declared only in the
    /// sprite's part list.
    pub fn part_variant_remedy(&self, ty: &str, member: &str) -> Option<String> {
        let (sprite, part) = self.part_of_enum(ty)?;
        Some(format!(
            "use one of its variants ({}), or add {member} to the list of part {} of sprite {sprite}",
            part.variants.join(", "),
            part.name
        ))
    }

    /// A written type path whose head is a sprite: the part's enum it
    /// names, `lead.Hat`, or D-UNKNOWN-NAME for the whole path, since a
    /// sprite's only types are its parts' enums (a frame is no type). None
    /// where the head is not a sprite.
    pub(crate) fn part_type(
        &self,
        head: &Name<'a>,
        path: &[Name<'a>],
        t: TypeRef<'a>,
    ) -> Option<Result<Ty, TypeError<'a>>> {
        if path.len() < 2 || self.def(head.text) != Some(Def::Asset(AssetKind::Sprite)) {
            return None;
        }
        let found = match path {
            [_, ty] => self.part_enum(head.text, ty.text),
            _ => None,
        };
        Some(found.ok_or_else(|| {
            let (start, end) = (head.token.start, path[path.len() - 1].token.end());
            TypeError::Unknown {
                name: &t.syntax().source[start..end],
                start,
                end,
            }
        }))
    }

    /// The enum of sprite `sprite`'s part whose enum's last segment is
    /// `ty` (`Hat` in `lead.Hat`), as a type.
    pub fn part_enum(&self, sprite: &str, ty: &str) -> Option<Ty> {
        let want = format!("{sprite}.{ty}");
        self.sprite_parts
            .get(sprite)?
            .iter()
            .find(|p| p.enum_name == want)
            .map(|p| Ty::Enum(p.enum_name.clone()))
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
        let Some(ty) = self.syms.sprite_member(sprite, f.text) else {
            return self.sprite_lacks(sprite, *f, place.range().0);
        };
        if write && f.text == PENDING && segs.len() == 1 {
            self.report_at(Code::BuiltinReadonly, place, &[("place", text)]);
        }
        Some(ty)
    }

    /// Whether `name` is a frame or animation of the sprite the enclosing
    /// actor is drawn with (03 ▸ Asset handles): bare inside the actor,
    /// found after its locals, fields and every declaration (open question
    /// 134).
    pub fn own_sprite_look(&self, name: &str) -> bool {
        let crate::check::Owner::Actor(k) = self.owner else {
            return false;
        };
        self.syms
            .kinds
            .get(k)
            .and_then(|k| k.sprite)
            .is_some_and(|s| self.syms.sprite_look(s, name))
    }

    /// `sprite.member` read in an expression, from `start`: a part, a
    /// parted sprite's `pending`, or Unknown (a frame).
    pub fn sprite_field(&mut self, sprite: &str, member: Name<'a>, start: usize) -> Ty {
        self.syms
            .sprite_member(sprite, member.text)
            .or_else(|| self.sprite_lacks(sprite, member, start))
            .unwrap_or(Ty::Unknown)
    }

    /// Member `m` of a sprite that has no such part, from `start`, as a
    /// place or a value: `pending` on a sprite without parts is
    /// D-UNKNOWN-NAME, and so is a part's enum named alone (`lead.Hat`), a
    /// type, which is no value and no place; each is Unknown. None for
    /// anything else, and for a frame or an animation first, whatever its
    /// name.
    fn sprite_lacks(&mut self, sprite: &str, m: Name<'a>, start: usize) -> Option<Ty> {
        if self.syms.sprite_look(sprite, m.text) {
            return None;
        }
        if m.text == PENDING {
            self.report_unknown(&format!("{sprite}.{PENDING}"), "", start, m.token.end());
            return Some(Ty::Unknown);
        }
        let (enum_name, part) = self
            .syms
            .part_of_enum(&format!("{sprite}.{}", m.text))
            .map(|(_, p)| (p.enum_name.clone(), p.clone()))?;
        let field = format!("{sprite}.{}", part.name);
        self.report_unknown(&enum_name, &field, start, m.token.end());
        let variant = part.variants.first().copied().unwrap_or("…");
        let remedy = format!(
            "{enum_name} is the enum of part {}, a type: write the part, {field}, or one of its variants, {enum_name}.{variant}",
            part.name
        );
        if let Some(d) = self.out.diags.pop() {
            self.out.diags.push(d.with_remedy(remedy));
        }
        Some(Ty::Unknown)
    }

    /// `sprite.Ty.member` in a value position, where `Ty` names one of the
    /// sprite's parts' enums and is neither a frame, an animation nor a part
    /// field (each of which wins): the variant, typed as `Dir.up` is. None
    /// where `Ty` is any of those, or no part's enum.
    pub fn qualified_part_variant(
        &mut self,
        sprite: &str,
        ty: &str,
        member: Name<'a>,
    ) -> Option<Ty> {
        if self.syms.sprite_member(sprite, ty).is_some() || self.syms.sprite_look(sprite, ty) {
            return None;
        }
        let Ty::Enum(name) = self.syms.part_enum(sprite, ty)? else {
            return None;
        };
        Some(self.qualified_member(Def::Enum, &name, member))
    }

    /// D-BUILTIN-READONLY for a write to `pending` on map `map`, where it
    /// is a `double` map (04 §7 ▸ A back buffer).
    pub fn map_place(&mut self, map: &str, segs: &[PlaceSeg<'a>], text: &str, place: Node<'a>) {
        if let [PlaceSeg::Field(f)] = segs
            && f.text == PENDING
            && self.syms.double_maps.contains(map)
        {
            self.report_at(Code::BuiltinReadonly, place, &[("place", text)]);
        }
    }

    /// D-MEMBER-TWICE at each of `names` an earlier one repeats, in
    /// `owner` (`enum Dir`, `union Act`, `record Point`, `part hat of
    /// sprite lead`).
    pub fn names_twice(&mut self, names: &[Name<'a>], owner: &str) {
        for (i, n) in names.iter().enumerate() {
            if names[..i].iter().any(|m| m.text == n.text) {
                self.report(
                    Code::MemberTwice,
                    n.token.start,
                    n.token.end(),
                    &[("member", n.text), ("owner", owner)],
                );
            }
        }
    }

    /// D-PART-NAME-TAKEN: a part named `pending`, like one of the sprite's
    /// frames or animations, or like an earlier part, or whose enum's name
    /// an earlier part's has (02 ▸ Revision 23); and D-MEMBER-TWICE for a
    /// variant named twice in one part.
    pub fn part_names(&mut self, item: &Item<'a>, sprite: &str) {
        let frames = item.sprite_frames();
        let anims = item.sprite_anims();
        let mut seen: Vec<&str> = Vec::new();
        for part in item.sprite_parts() {
            let Some(name) = part.name() else { continue };
            let n = name.text;
            self.names_twice(&part.variants(), &format!("part {n} of sprite {sprite}"));
            let enum_of = enum_name(sprite, n);
            let same_enum = seen.iter().find(|s| enum_name(sprite, s) == enum_of);
            let other = if n == PENDING {
                Some(format!("its built-in {n}"))
            } else if frames.iter().any(|f| f.text == n) {
                Some(format!("its frame {n}"))
            } else if anims.iter().any(|a| a.text == n) {
                Some(format!("its animation {n}"))
            } else if seen.contains(&n) {
                Some(format!("its part {n}"))
            } else {
                same_enum.map(|s| format!("its part {s} (both enums would be {enum_of})"))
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
        if !seen.is_empty() {
            self.look_named_pending(&frames, "frame", sprite);
            self.look_named_pending(&anims, "animation", sprite);
        }
    }

    /// D-PART-NAME-TAKEN's second wording for a frame or an animation (its
    /// `kind`) named `pending` on a sprite with parts, which would hide the
    /// built-in a program waits on: the builder's choice awaiting Ben (open
    /// question 113, option a). A sprite without parts may have one.
    fn look_named_pending(&mut self, looks: &[Name<'a>], kind: &str, sprite: &str) {
        for look in looks.iter().filter(|l| l.text == PENDING) {
            let d = Diagnostic::from_catalog_also(
                Code::PartNameTaken,
                self.parse.span(look.token.start, look.token.end()),
                &[("kind", kind), ("sprite", sprite)],
            )
            .expect("08's second wording for D-PART-NAME-TAKEN")
            .with_remedy(format!("rename the {kind}"))
            .with_item(self.label.clone());
            self.out.diags.push(d);
        }
    }
}
