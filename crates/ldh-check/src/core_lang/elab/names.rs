//! A name read as a value (part 12 ▸ The typed AST, guarantee 3): what
//! the resolver over Core made of it (core_lang/resolve/, never the old
//! checker's `resolutions` table), typed from the frame or the
//! declarations. A name the resolver could not find stands after its
//! D-UNKNOWN-NAME; one it found but this leaf cannot type yet (an owner's
//! field, a kind, a table) is a defect.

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
        match self.name_type(text, res) {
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
        let key = (file, origin.span.start as usize, origin.span.end as usize);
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

    /// What `res`, the resolution of `text`, names and its type, or why
    /// this leaf cannot say.
    fn name_type(&self, text: &str, res: Res) -> Result<(Name, Type), String> {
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
            Res::Item(Def::Var | Def::Const) => {
                let (g, ty) = self.decls.global(text).ok_or_else(missing)?;
                Ok((Name::Global(g), ty))
            }
            Res::Item(Def::Asset(_)) => {
                let (a, k) = self.decls.asset(text).ok_or_else(missing)?;
                Ok((Name::Asset(a), Type::Asset(k)))
            }
            Res::Item(Def::Pool) => {
                let (p, k) = self.decls.pool(text).ok_or_else(missing)?;
                Ok((Name::Pool(p), Type::Pool(k)))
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
}
