//! A name read as a value (part 12 ▸ The typed AST, guarantee 3): what
//! the resolver over Core made of it (core_lang/resolve/, never the old
//! checker's `resolutions` table), typed from the frame or the
//! declarations, an owner's field, a root `Actor` field and `self` from
//! the frame's owner. A name the resolver could not find stands after its
//! D-UNKNOWN-NAME; an enum or union alone is D-TYPE-AS-VALUE; one it found
//! that ldh-ir has no value for (a table, a protocol's actors, a scene) is
//! a defect.

use ldh_ir::ast::{
    BuiltinValue, Expr as Typed, ExprKind as TKind, LocalSlot, Name, Origin, ParamIx, Type,
};

use super::super::resolve::Res;
use super::work::Upstream;
use super::{Elab, Reported, Val};
use crate::symbols::Def;

impl<'a> Elab<'a, '_> {
    #[inline(never)]
    pub(super) fn name(&mut self, text: &str, origin: Origin) -> Val {
        let Some(&res) = self.names.by_origin.get(&origin) else {
            return self.unresolved(text, origin);
        };
        self.resolved(origin, res);
        if let Some(why) = self.untyped_poisoned(res) {
            return Val::unknown(origin, why);
        }
        if let Some((slot, ty)) = self.narrowed_as(res) {
            self.unnarrowed(origin, &ty);
            return Val::Typed(Typed {
                ty,
                origin,
                kind: TKind::Name(Name::Local(slot)),
            });
        }
        if matches!(res, Res::OwnerField | Res::ActorField | Res::SelfActor) {
            return match self.owner_name(text, res, origin) {
                Ok((name, ty)) => Val::Typed(Typed {
                    ty,
                    origin,
                    kind: TKind::Name(name),
                }),
                Err(why) => Val::unknown(origin, why),
            };
        }
        if res == Res::Builtin
            && let Some(v) = self.builtin_name(text, origin)
        {
            return v;
        }
        if let Res::Item(def @ (Def::Enum | Def::Union)) = res {
            let why = self.type_as_value(text, def, origin);
            return Val::unknown(origin, why);
        }
        if res == Res::Item(Def::Imported)
            && let Some(v) = self.imported_register_read(text, origin)
        {
            return v;
        }
        if res == Res::Item(Def::Module) {
            let why = self.module_as_value(text, origin);
            return Val::unknown(origin, why);
        }
        if let Res::Item(def @ (Def::Rng | Def::Raster | Def::Event)) = res
            && let Some(why) = self.no_value(text, def, origin)
        {
            return Val::unknown(origin, why);
        }
        // A record's name, or one `use std.m { R }` brought.
        let record = res == Res::Item(Def::Record)
            || (res == Res::Item(Def::Imported)
                && matches!(self.imported_member(text), Some((_, Def::Record))));
        if record {
            let why = self.record_as_value(text, origin);
            return Val::unknown(origin, why);
        }
        match self.name_type(text, res) {
            // A parameter or global whose written type failed: poison
            // (Revision 65).
            Ok((_, Type::Error)) => Val::unknown(origin, super::stmts::refused_type()),
            Ok((name, ty)) => Val::Typed(Typed {
                ty,
                origin,
                kind: TKind::Name(name),
            }),
            Err(what) => {
                let why = self.defect(origin, what);
                Val::unknown(origin, why)
            }
        }
    }

    /// A desugarer's hidden local, read: its slot is the resolver's.
    #[inline(never)]
    pub(super) fn temp(&mut self, origin: Origin) -> Val {
        self.name("<temp>", origin)
    }

    /// A name the resolver recorded nothing for: after its D-UNKNOWN-NAME,
    /// or a defect.
    fn unresolved(&mut self, text: &str, origin: Origin) -> Val {
        let file = self.files[origin.file.0 as usize].span(0, 0).file;
        let key = (file, origin.span.start as usize);
        let why = if self.names.unknown.contains(&key) {
            Reported::upstream(Upstream::Resolver)
        } else {
            self.defect(
                origin,
                format!("a name the resolver did not record: {text}"),
            )
        };
        Val::unknown(origin, why)
    }

    /// An owner's field, a root `Actor` field or `self`, named bare in the
    /// body of the frame's owner.
    pub(super) fn owner_name(
        &mut self,
        text: &str,
        res: Res,
        origin: Origin,
    ) -> Result<(Name, Type), Reported> {
        use ldh_ir::ast::Owner;
        let found = match (self.frame.owner, res) {
            (Some(Owner::Kind(k)), Res::SelfActor) => {
                return Ok((Name::SelfActor, Type::Kind(k)));
            }
            (Some(Owner::Kind(k)), Res::OwnerField | Res::ActorField) => {
                if let Some(why) = self.spriteless_look(&Type::Kind(k), text, origin) {
                    return Err(why);
                }
                self.decls
                    .field(&Type::Kind(k), text)
                    .map(|f| (f.ix, f.ty, f.declared))
            }
            (Some(Owner::Scene(s)), Res::OwnerField) => self
                .decls
                .syms
                .scenes
                .get(self.decls.scenes.name(s.0))
                .and_then(|fs| {
                    let i = fs.iter().position(|f| f.name == text)?;
                    let ty = self.decls.ty(&fs[i].ty);
                    Some((ldh_ir::ast::FieldIx(i as u32), ty, true))
                }),
            _ => None,
        };
        match found {
            Some((ix, Some(ty), _)) => Ok((Name::OwnerField(ix), ty)),
            Some((_, None, declared)) => Err(self.untyped_field(declared, text, origin)),
            None => Err(self.defect(origin, format!("no owner field {text} in this frame"))),
        }
    }

    /// D-TYPE-AS-VALUE: enum or union `name` written alone where a value
    /// stands (implicit.rs ▸ type_as_value).
    fn type_as_value(&mut self, name: &str, def: Def, origin: Origin) -> Reported {
        let (kind, what, first) = match def {
            Def::Enum => (
                "enum",
                "members",
                self.decls
                    .syms
                    .enums
                    .get(name)
                    .and_then(|m| m.first().map(|m| (*m).to_owned())),
            ),
            _ => ("union", "variants", union_example(self.decls.syms, name)),
        };
        let example = format!("{name}.{}", first.as_deref().unwrap_or("…"));
        let d = self.catalog(
            ldh_diag::Code::TypeAsValue,
            origin,
            &[
                ("name", name),
                ("kind", kind),
                ("what", what),
                ("example", &example),
            ],
        );
        self.report(d)
    }

    /// What `res`, the resolution of `text`, names and its type, or why
    /// this leaf cannot say.
    pub(super) fn name_type(&self, text: &str, res: Res) -> Result<(Name, Type), String> {
        let missing = || format!("no type for {text}");
        match res {
            Res::Local(s) | Res::Temp(s) => {
                let ty = self.frame.locals.get(&s).cloned().ok_or_else(missing)?;
                Ok((Name::Local(LocalSlot(s.0)), ty))
            }
            Res::Param(i) => {
                let ty = self
                    .frame
                    .params
                    .get(i as usize)
                    .cloned()
                    .ok_or_else(missing)?;
                Ok((Name::Param(ParamIx(i)), ty))
            }
            Res::Item(Def::Var | Def::Const) => match self.global_named(text) {
                Some((g, ty)) => Ok((Name::Global(g), ty)),
                // Its written type failed: poison, as a parameter's is.
                None => {
                    let g = self.failed_global(text).ok_or_else(missing)?;
                    Ok((Name::Global(g), Type::Error))
                }
            },
            // A constant `use std.m { NAME }` brought: the module's global.
            Res::Item(Def::Imported) => match self.imported_member(text) {
                Some((q, Def::Var)) if let Some((r, _, ty)) = self.decls.register(q) => {
                    Ok((Name::Register(r), ty))
                }
                Some((q, Def::Var | Def::Const)) => {
                    let (g, ty) = self.decls.global(q).ok_or_else(missing)?;
                    Ok((Name::Global(g), ty))
                }
                _ => Err(format!("not yet elaborated: the name {text}")),
            },
            Res::Item(Def::Asset(_)) => {
                let (a, k) = self.decls.asset(text).ok_or_else(missing)?;
                // A map's name is its tileset's handle (tile_calls.rs).
                let ty = match k {
                    ldh_ir::ast::AssetKind::Map => self.decls.map_named(text),
                    k => Type::Asset(k),
                };
                Ok((Name::Asset(a), ty))
            }
            // A table read as a value: "a ROM array of records" (03 ▸
            // Tables), subscripted by its row (chains.rs ▸ own_index) and
            // passed where an array of its row record is expected, as
            // today's checker passes it.
            Res::Item(Def::Table) => self.table_value(text).ok_or_else(missing),
            Res::Item(Def::Pool) => match self.decls.pool(text) {
                Some((p, k)) => Ok((Name::Pool(p), Type::Pool(k))),
                // Its kind is no actor kind: poison, as a failed global is.
                None => {
                    let p = self.decls.refused_pool(text).ok_or_else(missing)?;
                    Ok((Name::Pool(p), Type::Error))
                }
            },
            // `K` alone, a single kind's one live actor (03:44).
            Res::Item(Def::Kind) => {
                let k = self.decls.kinds.id(text).ok_or_else(missing)?;
                let k = ldh_ir::ast::KindId(k);
                Ok((Name::Single(k), Type::Kind(k)))
            }
            Res::Builtin => match text {
                "ticks" => Ok((Name::Builtin(BuiltinValue::Ticks), Type::U32)),
                "loading" => Ok((Name::Builtin(BuiltinValue::Loading), Type::BOOL)),
                "camera" => Ok((Name::Builtin(BuiltinValue::Camera), Type::V2)),
                _ => Err(format!("not yet elaborated: the built-in {text}")),
            },
            Res::Unknown => Err(format!("an unknown name with no diagnostic: {text}")),
            Res::OwnerField | Res::ActorField | Res::SelfActor | Res::Item(_) => {
                Err(format!("not yet elaborated: the name {text}"))
            }
        }
    }

    /// Table `text` read as a value: "a ROM array of records" (03 ▸
    /// Tables), an array of its row record as long as its rows.
    pub(super) fn table_value(&self, text: &str) -> Option<(Name, Type)> {
        let t = ldh_ir::ast::TableId(self.decls.tables.id(text)?);
        let record = self.decls.row_record(t)?;
        let rows = self.decls.syms.tables.get(text)?.rows?;
        Some((
            Name::Table(t),
            Type::Array(Box::new(Type::Record(record)), rows),
        ))
    }
}

/// A variant of union `u` as a remedy writes it: the first that needs no
/// payload (`Back`), else the first with its payload's fields that have no
/// default (`Pick(index: …)`), since a payload variant written bare is
/// D-ARG-COUNT (review rv13 M4).
fn union_example(syms: &crate::symbols::Symbols<'_>, u: &str) -> Option<String> {
    let vs = syms.unions.get(u)?;
    if let Some(v) = vs.iter().find(|v| v.fields.iter().all(|f| f.defaulted)) {
        return Some(v.name.to_string());
    }
    let v = vs.first()?;
    let fields: Vec<String> = v
        .fields
        .iter()
        .filter(|f| !f.defaulted)
        .map(|f| format!("{}: …", f.name))
        .collect();
    Some(format!("{}({})", v.name, fields.join(", ")))
}
