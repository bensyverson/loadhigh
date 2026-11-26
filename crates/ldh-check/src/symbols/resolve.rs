//! Resolving a written type to a `Ty` against the collected declarations.

use ldh_syntax::ast::{TypeRef, TypeShape};

use super::{Def, Symbols, TypeError};
use crate::ty::{AssetKind, IntTy, Ty};

impl<'a> Symbols<'a> {
    /// Resolves a written type; errors are reported by the caller, and the
    /// type is then Unknown.
    pub fn resolve_type(&self, t: TypeRef<'a>) -> Result<Ty, TypeError<'a>> {
        let (start, end) = t.syntax().range();
        Ok(match t.shape() {
            TypeShape::Keyword(w) => match AssetKind::of_word(w.text) {
                // The one tileset's handle, or a handle of any (map_types.rs).
                Some(AssetKind::Map) => self.map_handle(None),
                Some(k) => Ty::Asset(k),
                None if w.text == "text" => Ty::Text,
                None => Ty::Unknown,
            },
            TypeShape::Array { elem, len } => self.array_type(elem, len)?,
            TypeShape::Ring { elem, len } => {
                Ty::Ring(Box::new(self.resolve_type(elem)?), len.unwrap_or(0))
            }
            TypeShape::Pool { path } => self.pool_param_type(&path),
            TypeShape::Named { path, optional } => {
                let Some(head) = path.first() else {
                    return Ok(Ty::Unknown);
                };
                let base = if let Some(member) = self.std_type(head, &path, t) {
                    member?
                } else if let Some(part) = self.part_type(head, &path, t) {
                    part?
                } else if path.len() > 1 {
                    // `foes.Index`, `tbl.Row`, `tiles.Tile`, the type of a
                    // module ldh-std does not embed: the head must exist,
                    // and so must the member (review rv64a F5: `foes.Nope`
                    // and `R.Index` typed Unknown and passed).
                    let Some(def) = self.def(head.text) else {
                        return Err(TypeError::Unknown {
                            name: head.text,
                            start: head.token.start,
                            end: head.token.end(),
                        });
                    };
                    match self.typed_index(t) {
                        Some(ty) => ty,
                        None if self.untyped_member(def, &path) => Ty::Unknown,
                        None => {
                            let (start, end) = (head.token.start, path[path.len() - 1].token.end());
                            return Err(TypeError::Unknown {
                                name: &t.syntax().source[start..end],
                                start,
                                end,
                            });
                        }
                    }
                } else {
                    self.named_type(head.text).ok_or(TypeError::Unknown {
                        name: head.text,
                        start: head.token.start,
                        end: head.token.end(),
                    })?
                };
                if !optional {
                    return Ok(base);
                }
                match base {
                    Ty::Kind(_) | Ty::Protocol(_) | Ty::Unknown => Ty::Optional(Box::new(base)),
                    Ty::Enum(ref e) if e == "Dir" => Ty::Optional(Box::new(base)),
                    _ => {
                        return Err(TypeError::OptionalValue {
                            text: t.syntax().text().trim_end_matches('?'),
                            start,
                            end,
                        });
                    }
                }
            }
        })
    }

    pub(crate) fn named_type(&self, name: &str) -> Option<Ty> {
        let int = |s, b| Some(Ty::Int(IntTy::new(s, b)));
        match name {
            "u8" => return int(false, 8),
            "i8" => return int(true, 8),
            "u16" => return int(false, 16),
            "i16" => return int(true, 16),
            "u32" => return int(false, 32),
            "i32" => return int(true, 32),
            "bool" => return Some(Ty::Bool),
            "fx" => return Some(Ty::Fx),
            "px" => return Some(Ty::Px),
            "v2" => return Some(Ty::V2),
            "vel2" => return Some(Ty::Vel2),
            "text" => return Some(Ty::Text),
            "Actor" => return Some(Ty::Protocol("Actor".to_owned())),
            _ => {}
        }
        if let Some(q) = self.imported_type(name) {
            return self.named_type(q);
        }
        let owned = name.to_owned();
        Some(match self.def(name)? {
            Def::Record => Ty::Record(owned),
            Def::Union => Ty::Union(owned),
            Def::Enum => Ty::Enum(owned),
            Def::Kind => Ty::Kind(owned),
            Def::Protocol => Ty::Protocol(owned),
            // A sprite's name is the type of its frames (03 ▸ Tile kinds
            // and frames, Revision 1900), as an enum's is of its members.
            Def::Asset(AssetKind::Sprite) => Ty::Frame(owned),
            _ => Ty::Unknown,
        })
    }

    pub(super) fn ty_or_unknown(&self, t: Option<TypeRef<'a>>) -> Ty {
        t.and_then(|t| self.resolve_type(t).ok())
            .unwrap_or(Ty::Unknown)
    }
}
