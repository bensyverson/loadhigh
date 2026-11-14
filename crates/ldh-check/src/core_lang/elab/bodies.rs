//! Each kind of body's frame (design part 12 ▸ The typed AST, guarantee 3):
//! what an item's elaboration sets up before its body, shared by the
//! program's pass (program.rs) and the quiet typing of untyped top-level
//! `let`s (untyped_globals.rs), so both see one frame.

use ldh_ir::ast::{KindId, Owner, Param as IrParam, Pass, SceneId, Type};
use ldh_syntax::ast::ItemKind;

use super::super::stmt::{Item, Param};
use super::super::tree::Ident;
use super::{Elab, Frame, Reported};
use crate::symbols::CallableSig;
use crate::ty::Ty;

impl<'a> Elab<'a, '_> {
    /// A fresh frame for item `item` of file `file`.
    pub(super) fn enter_item(&mut self, file: u32, item: &Item<'a>) {
        let start = item.origin.span.start;
        self.frame = Frame {
            file,
            item_start: start,
            next_slot: self
                .names
                .item_slots
                .get(&(file, start))
                .copied()
                .unwrap_or(0),
            ..Frame::default()
        };
        self.too_deep_reported = false;
    }

    /// Test `name`'s frame, in `scene` when it names one: its scene.
    pub(super) fn test_frame(&mut self, name: &str, scene: Option<Ident<'a>>) -> Option<SceneId> {
        self.label = format!("test {name}");
        let scene = scene
            .and_then(|s| self.decls.scenes.id(s.text))
            .map(SceneId);
        self.frame.owner = scene.map(Owner::Scene);
        self.frame.region = super::Region::Test;
        scene
    }

    /// Actor or scene `name`'s frame: its owner, when it is declared.
    pub(super) fn owner_frame(&mut self, item: &Item<'a>, name: &str) -> Option<Owner> {
        let owner = if item.kind == ItemKind::Actor {
            self.decls.kinds.id(name).map(|k| Owner::Kind(KindId(k)))
        } else {
            self.decls.scenes.id(name).map(|s| Owner::Scene(SceneId(s)))
        };
        self.frame.owner = owner;
        owner
    }

    /// Callable `name`'s frame, with signature `sig`: its parameters and
    /// result in the frame; the parameters' declarations, the result, and
    /// why any of them failed. A type that failed is an Error type, poison
    /// to the body, which is still typed around it (part 12 ▸ The typed
    /// AST, Revision 65; review rv70 F1).
    pub(super) fn callable_frame(
        &mut self,
        item: &Item<'a>,
        name: &str,
        params: &[Param<'a>],
        sig: &CallableSig<'_>,
    ) -> (Vec<IrParam>, Type, Option<Reported>) {
        let mut decl_params = Vec::new();
        let mut failed = None;
        // A written type the elaborator refused before (decl_types.rs) is
        // that refusal's; any other it cannot say is a defect.
        let refused = self
            .refused_decls_at
            .contains(&(item.origin.file, item.origin.span));
        for (i, p) in params.iter().enumerate() {
            let pname = p.name.map_or("", |n| n.text);
            let ty = sig
                .params
                .get(i)
                .and_then(|s| self.decls.param_ty(name, i, &s.ty));
            let ty = match (self.unknown_pool(name, i, p.origin), ty) {
                (None, Some(ty)) => ty,
                (Some(why), _) => {
                    failed = Some(why);
                    self.error_type(why)
                }
                (None, None) => {
                    let why = if refused {
                        super::stmts::refused_type()
                    } else {
                        self.defect(p.origin, format!("a parameter with no type: {pname}"))
                    };
                    failed = Some(why);
                    self.error_type(why)
                }
            };
            self.frame.params.push(ty.clone());
            self.frame.param_names.push((pname.to_owned(), p.inout));
            decl_params.push(IrParam {
                name: pname.to_owned(),
                origin: p.origin,
                ty,
                pass: if p.inout { Pass::Inout } else { Pass::Value },
                default: None,
            });
        }
        let returns = match &sig.ret {
            Ty::Unit => Some(Type::Unit),
            t => self.decls.ty(t),
        };
        let returns = match returns {
            Some(t) => t,
            None => {
                let why = if refused {
                    super::stmts::refused_type()
                } else {
                    self.defect(item.origin, format!("no result type for {name}"))
                };
                failed = Some(why);
                self.error_type(why)
            }
        };
        self.frame.callable = name.to_owned();
        self.frame.returns = Some(returns.clone());
        (decl_params, returns, failed)
    }
}
