//! The members a declaration gives a type, by ldh-ir index: a record's,
//! kind's and protocol's fields (a kind's or protocol's own, then the root
//! `Actor` fields it does not declare, as `FieldIx` orders them), a
//! vector's `x` and `y`, an enum's members, a union's variants and a
//! table's rows. A member whose type ldh-ir cannot say (a root `Actor`
//! field with no type there, `frame` or `anim` with no sprite) has `None`
//! for its type.

use ldh_ir::ast::{
    DefaultOf, Expr as Typed, ExprKind, FieldIx, Hidden, MemberIx, Origin, RowIx, Type, VariantIx,
};

use super::Decls;
use crate::builtins;
use crate::symbols::FieldSig;

/// The members of `Dir`, in ldh-ir's order (its printer's DIR_MEMBERS).
pub(super) const DIR_MEMBERS: [&str; 4] = ["up", "down", "left", "right"];

/// A variant's payload fields and their types.
pub(crate) type Payload<'a> = Vec<(&'a str, Option<Type>)>;

/// A field found on a type: its index, and its type where ldh-ir has one.
pub(crate) struct Found {
    pub ix: FieldIx,
    pub ty: Option<Type>,
    /// Declared with `let`, which a protocol's conformers may not write
    /// (D-PROTOCOL-FIELD-READONLY).
    pub marked: bool,
    /// Declared in its owner, not a root `Actor` field: with no type, its
    /// written type failed, which its declaration reported (program_decls.rs),
    /// so a use is poison (part 12 ▸ Unknown is poison).
    pub declared: bool,
}

impl<'a> Decls<'a, '_> {
    /// The field names of a value of type `t`, None where its members are
    /// not all known (03: a record, a kind, a protocol, a vector, a row).
    pub fn field_names(&self, t: &Type) -> Option<Vec<&'a str>> {
        let actor = |own: &[FieldSig<'a>]| {
            let mut v: Vec<&'a str> = own.iter().map(|f| f.name).collect();
            for n in builtins::ACTOR_FIELDS {
                if !v.contains(n) {
                    v.push(n);
                }
            }
            v
        };
        Some(match t {
            Type::Record(r) => self
                .syms
                .records
                .get(self.records.name(r.0))?
                .iter()
                .map(|f| f.name)
                .collect(),
            Type::Kind(k) => actor(&self.syms.kinds.get(self.kinds.name(k.0))?.fields),
            Type::Protocol(p) => match self.protocols.name(p.0) {
                "Actor" => actor(&[]),
                name => actor(self.syms.protocols.get(name)?),
            },
            Type::V2 | Type::Vel2 => vec!["x", "y"],
            Type::TileProps => self
                .syms
                .records
                .get(crate::symbols::TILE_PROPS)?
                .iter()
                .map(|f| f.name)
                .collect(),
            Type::Row(t, _) => {
                let r = self.row_record(*t)?;
                return self.field_names(&Type::Record(r));
            }
            Type::Scalar(_) => Vec::new(),
            _ => return None,
        })
    }

    /// Field `name` of a value of type `t`.
    pub fn field(&self, t: &Type, name: &str) -> Option<Found> {
        let found = |i: usize, f: Option<&FieldSig<'_>>, ty: Option<Type>| Found {
            ix: FieldIx(i as u32),
            ty,
            marked: f.is_some_and(|f| f.marked),
            declared: f.is_some(),
        };
        match t {
            Type::V2 | Type::Vel2 => {
                let i = ["x", "y"].iter().position(|n| *n == name)?;
                let ty = if *t == Type::V2 { Type::PX } else { Type::FX };
                Some(found(i, None, Some(ty)))
            }
            Type::Row(table, _) => self.field(&Type::Record(self.row_record(*table)?), name),
            Type::Record(r) => {
                let fs = self.syms.records.get(self.records.name(r.0))?;
                let i = fs.iter().position(|f| f.name == name)?;
                Some(found(i, Some(&fs[i]), self.ty(&fs[i].ty)))
            }
            Type::Kind(_) | Type::Protocol(_) => {
                let own: &[FieldSig<'a>] = match t {
                    Type::Kind(k) => &self.syms.kinds.get(self.kinds.name(k.0))?.fields,
                    Type::Protocol(p) if self.is_root_protocol(*p) => &[],
                    Type::Protocol(p) => self.syms.protocols.get(self.protocols.name(p.0))?,
                    _ => unreachable!("a reference type"),
                };
                if let Some(i) = own.iter().position(|f| f.name == name) {
                    return Some(found(i, Some(&own[i]), self.ty(&own[i].ty)));
                }
                let names = self.field_names(t)?;
                let i = names.iter().position(|n| *n == name)?;
                Some(found(i, None, self.root_field(t, name)))
            }
            Type::TileProps => {
                let fs = self.syms.records.get(crate::symbols::TILE_PROPS)?;
                let i = fs.iter().position(|f| f.name == name)?;
                Some(found(i, Some(&fs[i]), self.ty(&fs[i].ty)))
            }
            _ => None,
        }
    }

    /// Root `Actor` field `name`'s type on a value of type `t` (03 ▸
    /// Actors): `frame` a `Frame` of the kind's sprite, `anim` an optional
    /// `Anim` of it, `pal` an optional palette, `none` the sprite's own
    /// (rulings ▸ Sixty-seventh round 4 (4)); a spriteless kind's or a protocol's
    /// `frame` and `anim` have none (rulings ▸ Sixty-first round 2 refuses
    /// reading them).
    pub fn root_field(&self, t: &Type, name: &str) -> Option<Type> {
        let sprite = match t {
            Type::Kind(k) => self
                .syms
                .kinds
                .get(self.kinds.name(k.0))
                .and_then(|s| s.sprite)
                .and_then(|s| self.asset(s))
                .map(|(a, _)| a),
            _ => None,
        };
        match (name, sprite) {
            ("frame", Some(a)) => Some(Type::Frame(a)),
            ("anim", Some(a)) => Some(Type::Optional(Box::new(Type::Anim(a)))),
            ("pal", _) => Some(Type::Optional(Box::new(Type::Asset(
                ldh_ir::ast::AssetKind::Palette,
            )))),
            _ => builtins::actor_field(name).and_then(|ty| self.ty(&ty)),
        }
    }

    /// Member `name` of enum type `t` (an enum or `Dir`).
    pub fn member(&self, t: &Type, name: &str) -> Option<MemberIx> {
        let i = match t {
            Type::Dir => DIR_MEMBERS.iter().position(|m| *m == name)?,
            Type::Enum(e) => self.enum_members(*e)?.iter().position(|m| *m == name)?,
            _ => return None,
        };
        Some(MemberIx(i as u32))
    }

    /// The member names of enum type `t`.
    pub fn member_names(&self, t: &Type) -> Vec<&'a str> {
        match t {
            Type::Dir => DIR_MEMBERS.to_vec(),
            Type::Enum(e) => self.enum_members(*e).unwrap_or_default(),
            _ => Vec::new(),
        }
    }

    /// Variant `name` of union type `t` (a union or `Choice`), with its
    /// payload's fields and their types.
    pub fn variant(&self, t: &Type, name: &str) -> Option<(VariantIx, Payload<'a>)> {
        match t {
            Type::Choice => match name {
                "Pick" => Some((VariantIx(0), vec![("index", Some(Type::U8))])),
                "Back" => Some((VariantIx(1), Vec::new())),
                _ => None,
            },
            Type::Union(u) => {
                let vs = self.syms.unions.get(self.unions.name(u.0))?;
                let i = vs.iter().position(|v| v.name == name)?;
                let fields = vs[i]
                    .fields
                    .iter()
                    .map(|f| (f.name, self.ty(&f.ty)))
                    .collect();
                Some((VariantIx(i as u32), fields))
            }
            _ => None,
        }
    }

    /// The variant names of union type `t`.
    pub fn variant_names(&self, t: &Type) -> Vec<&'a str> {
        match t {
            Type::Choice => vec!["Pick", "Back"],
            Type::Union(u) => self
                .syms
                .unions
                .get(self.unions.name(u.0))
                .map(|vs| vs.iter().map(|v| v.name).collect())
                .unwrap_or_default(),
            _ => Vec::new(),
        }
    }

    /// Field `i` of variant `ix` of `t`, left out, as its default (03 ▸
    /// Unions: a payload field with a default may be left out), at
    /// `origin`; None when it declares none or has no type.
    pub fn payload_default(
        &self,
        t: &Type,
        ix: VariantIx,
        i: usize,
        origin: Origin,
    ) -> Option<Typed> {
        let Type::Union(u) = t else {
            return None;
        };
        let f = self
            .syms
            .unions
            .get(self.unions.name(u.0))?
            .get(ix.0 as usize)?
            .fields
            .get(i)?;
        let ty = self.ty(&f.ty).filter(|_| f.defaulted)?;
        Some(Typed {
            ty,
            origin: Origin::hidden(origin.file, origin.span, Hidden::DefaultRef),
            kind: ExprKind::Default(DefaultOf::Payload(*u, ix, FieldIx(i as u32))),
        })
    }

    /// Variant `ix` of `t` named bare, every field its default (03 ▸
    /// Unions: "A variant whose every field has a default may be written
    /// bare"); None when a field declares none.
    pub fn defaulted_payload(&self, t: &Type, ix: VariantIx, origin: Origin) -> Option<Typed> {
        let n = match t {
            Type::Union(u) => self
                .syms
                .unions
                .get(self.unions.name(u.0))?
                .get(ix.0 as usize)?,
            _ => return None,
        }
        .fields
        .len();
        let payload = (0..n)
            .map(|i| self.payload_default(t, ix, i, origin))
            .collect::<Option<Vec<_>>>()?;
        Some(Typed {
            ty: t.clone(),
            origin,
            kind: ExprKind::Variant {
                variant: ix,
                payload,
            },
        })
    }

    /// Row `name` of table `t`.
    pub fn row(&self, t: ldh_ir::ast::TableId, name: &str) -> Option<RowIx> {
        let sig = self.syms.tables.get(self.tables.name(t.0))?;
        let i = sig.names.iter().position(|n| *n == name)?;
        Some(RowIx(i as u32))
    }

    /// The row type of table `t`, `t.Row`.
    pub fn row_type(&self, t: ldh_ir::ast::TableId) -> Option<Type> {
        self.ty(&self.syms.row_of(self.tables.name(t.0))?)
    }
}
