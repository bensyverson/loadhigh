//! A scene's field named from outside the scene's own body, `Level.won`
//! (03 ▸ Naming a scene's field), read or written: `Name::SceneField`.
//! Whether the scene is current where it is named (D-SCENE-NOT-CURRENT)
//! is today's checker's rule (scene_current.rs), not a judge's.

use ldh_ir::ast::{Expr as Typed, ExprKind as TKind, FieldIx, Name, Origin, SceneId, Type};

use super::super::tree::Ident;
use super::{Elab, Reported, Val};

impl<'a> Elab<'a, '_> {
    /// Field `f` of scene `scene`: the name and its type; D-UNKNOWN-NAME
    /// for a field the scene lacks.
    pub(super) fn scene_field(
        &mut self,
        scene: &str,
        f: Ident<'a>,
        at: Origin,
    ) -> Result<(Name, Type), Reported> {
        let (Some(id), Some(fields)) = (
            self.decls.scenes.id(scene),
            self.decls.syms.scenes.get(scene),
        ) else {
            return Err(self.defect(at, format!("a scene with no id: {scene}")));
        };
        let Some(i) = fields.iter().position(|x| x.name == f.text) else {
            let names: Vec<&str> = fields.iter().map(|x| x.name).collect();
            let near = crate::nearest::closest(f.text, names.iter().copied())
                .into_iter()
                .map(|n| format!("{scene}.{n}"))
                .collect::<Vec<_>>();
            return Err(self.unknown_named(&format!("{scene}.{}", f.text), &near, at));
        };
        // Its written type failed: poison (members.rs ▸ untyped_field).
        let Some(ty) = self.decls.ty(&fields[i].ty) else {
            return Err(super::stmts::refused_type());
        };
        Ok((Name::SceneField(SceneId(id), FieldIx(i as u32)), ty))
    }

    /// `Scene.f` read as a value.
    pub(super) fn scene_value(
        &mut self,
        origin: Origin,
        scene: &str,
        f: Ident<'a>,
        at: Origin,
    ) -> Val {
        match self.scene_field(scene, f, at) {
            Ok((name, ty)) => Val::Typed(Typed {
                ty,
                origin,
                kind: TKind::Name(name),
            }),
            Err(why) => Val::unknown(origin, why),
        }
    }
}
