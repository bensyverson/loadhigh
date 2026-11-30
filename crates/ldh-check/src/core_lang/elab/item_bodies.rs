//! The bodies of a program's items, one at a time: a callable's, a global's,
//! an actor's or scene's fields, handlers and script, and the frame each body
//! starts in (called by program.rs ▸ `item`).

use ldh_ir::ast::{
    Body, CallableDecl, CallableKind, GlobalDecl, Handler as IrHandler, Local, Mutability, Owner,
    Program, Type,
};
use ldh_syntax::ast::ItemKind;

use super::super::stmt::{Item, Param};
use super::{Elab, Reported, Site, Want};

impl<'a> Elab<'a, '_> {
    /// Starts a body whose resolver slots are counted under (file, `start`):
    /// no local of the body before it is in its frame.
    pub(super) fn new_body(&mut self, start: u32) {
        let key = (self.frame.file, start);
        self.frame.next_slot = self.names.item_slots.get(&key).copied().unwrap_or(0);
        self.frame.decl_locals.clear();
        self.frame.locals.clear();
        self.frame.fixed.clear();
        self.frame.narrowed.clear();
        self.frame.untyped.clear();
        self.frame.spawned.clear();
        self.frame.exits.clear();
    }

    /// The body's locals, in slot order; a slot no binding declared (one
    /// the resolver numbered for a name the elaborator gave another slot)
    /// is a hidden `()` nothing reads.
    pub(super) fn locals(&self) -> Vec<Local> {
        let n = (self.frame.next_slot as usize).max(self.frame.decl_locals.len());
        (0..n)
            .map(|i| {
                self.frame
                    .decl_locals
                    .get(i)
                    .cloned()
                    .flatten()
                    .unwrap_or(Local {
                        name: None,
                        ty: Type::Unit,
                        mutability: Mutability::Let,
                    })
            })
            .collect()
    }

    /// Each default of `params`, `Exactly` its declared type, worded as a
    /// `what` (`parameter`, `field`) default; one that failed an Error.
    pub(super) fn defaults(
        &mut self,
        params: &[Param<'a>],
        what: &str,
        owner: &str,
    ) -> Vec<Option<ldh_ir::ast::Expr>> {
        let mut out = Vec::new();
        for p in params {
            let Some(d) = &p.default else {
                out.push(None);
                continue;
            };
            let name = p.name.map_or("", |n| n.text);
            let ty = match p.ty {
                Some(t) => self.written_type(t, p.origin),
                None => Err(super::stmts::parser()),
            };
            if ty.is_err() && !self.quiet {
                self.field_types_reported
                    .insert((owner.to_owned(), name.to_owned()));
            }
            let r = ty.and_then(|t| {
                self.checked(d, Want::Exactly(t, Site::named(what, name, p.origin.span)))
            });
            let e = r.unwrap_or_else(|why| self.error_expr(d.origin, why));
            out.push(Some(e));
        }
        out
    }

    pub(super) fn callable(
        &mut self,
        item: &Item<'a>,
        name: &str,
        params: &[Param<'a>],
        body: Option<&super::super::stmt::Block<'a>>,
        prog: &mut Program,
    ) -> Result<(), Reported> {
        let kind = match item.kind {
            ItemKind::Fn => CallableKind::Fn,
            ItemKind::Task => CallableKind::Task,
            _ => CallableKind::Proc,
        };
        let word = match kind {
            CallableKind::Fn => "fn",
            CallableKind::Task => "task",
            CallableKind::Proc => "proc",
        };
        self.label = format!("{word} {name}");
        let (Some(id), Some(sig)) = (
            self.decls.callables.id(name),
            self.decls.syms.callable(name),
        ) else {
            return Ok(());
        };
        let defaults = self.defaults(params, "parameter", name);
        let (mut decl_params, returns, failed) = self.callable_frame(item, name, params, sig);
        let block = body.map(|b| self.body_block(b)).unwrap_or_default();
        for (p, d) in decl_params.iter_mut().zip(defaults) {
            p.default = d;
        }
        let locals = self.locals();
        if let Some(slot) = prog.callables.get_mut(id as usize) {
            *slot = CallableDecl {
                name: name.to_owned(),
                origin: item.origin,
                kind,
                params: decl_params,
                returns,
                body: Body { locals, block },
            };
        }
        failed.map_or(Ok(()), Err)
    }

    /// A top-level `let` or `var`: typed against its annotation, or, for an
    /// untyped `let`, its value's own type.
    pub(super) fn global(
        &mut self,
        item: &Item<'a>,
        name: &str,
        init: Option<&super::super::tree::Expr<'a>>,
        annotated: bool,
        prog: &mut Program,
    ) -> Result<(), Reported> {
        let var = item.kind == ItemKind::Var;
        let word = if var { "var" } else { "let" };
        self.label = format!("{word} {name}");
        let Some(id) = self.decls.globals.id(name) else {
            return Ok(());
        };
        if let (false, Some(e)) = (var, init) {
            // Reported as written, parentheses and all (review rv55 F7).
            self.constant_overflow(name, self.parenthesized_origin(e.origin));
        }
        let declared = if annotated {
            self.decls.global(name).map(|(_, t)| t)
        } else {
            None
        };
        let mut failed = None;
        let (value, untyped) = match (init, declared.clone()) {
            (Some(e), Some(t)) => {
                let site = Site::named(word, name, item.origin.span);
                let v = self.checked(e, Want::Exactly(t, site));
                let v = v.unwrap_or_else(|why| {
                    failed = Some(why);
                    self.error_expr(e.origin, why)
                });
                (Some(v), None)
            }
            // A written type that failed with no report of its own (one
            // refused where it is written never reaches here).
            (Some(e), None) if annotated => {
                return Err(self.failed_global_decl(item, id, e, prog));
            }
            (Some(e), None) => {
                if let Some(why) = item
                    .name
                    .and_then(|n| self.binder_needs_annotation(word, n, e))
                {
                    return Err(why);
                }
                let (t, v) = self.untyped_global_value(e, name)?;
                (v, Some(t))
            }
            (None, _) => (None, None),
        };
        let ty = match (declared, untyped) {
            (Some(t), _) => t,
            (None, Some(t)) => t,
            (None, None) => {
                return Err(self.defect(item.origin, format!("a global with no type: {name}")));
            }
        };
        if let Some(why) = item.name.and_then(|n| self.pool_global(word, n, &ty)) {
            return Err(why);
        }
        // The parser's `saved` word, as save_ram.rs reads it: a comment or a
        // string in the initializer that says "saved" is not it (rv150 F1).
        let saved = self
            .cst_node(item.origin)
            .is_some_and(|n| ldh_syntax::ast::Binding(n).is_saved());
        if let Some(slot) = prog.globals.get_mut(id as usize) {
            *slot = GlobalDecl {
                name: name.to_owned(),
                origin: item.origin,
                ty,
                mutability: if var {
                    Mutability::Var
                } else {
                    Mutability::Let
                },
                value,
                saved,
            };
        }
        failed.map_or(Ok(()), Err)
    }

    /// D-LITERAL-RANGE at `init`, top-level `let` `name`'s initializer,
    /// where an integer `+`, `-`, `*` or `/` const_values.rs folds there
    /// does not fit its type (question 401, built as (a) provisionally, as
    /// today's checker does: the run would stop at its first read). Not a
    /// judge's refusal, so the value is still elaborated and typed.
    pub(super) fn constant_overflow(&mut self, name: &str, init: ldh_ir::ast::Origin) {
        let Some(t) = self.decls.overflows.get(name).copied() else {
            return;
        };
        let (ty, max) = (t.to_string(), t.max().to_string());
        let place = format!("let {name}");
        let d = self
            .catalog(
                ldh_diag::Code::LiteralRange,
                init,
                &[
                    ("value", self.text(init)),
                    ("ty", &ty),
                    ("max", &max),
                    ("place", &place),
                ],
            )
            .with_remedy(format!(
                "use smaller values, or cast the operands to a wider type than {ty} first"
            ));
        self.report(d);
    }

    /// An actor or a scene: its fields' defaults, a scene's settings, its
    /// handlers and script, its fields named bare.
    pub(super) fn owner(
        &mut self,
        item: &Item<'a>,
        name: &str,
        (fields, settings): (&[Param<'a>], &[super::super::stmt::Setting<'a>]),
        handlers: &[super::super::stmt::Handler<'a>],
        script: &super::super::stmt::Block<'a>,
        prog: &mut Program,
    ) -> Result<(), Reported> {
        let actor = item.kind == ItemKind::Actor;
        let Some(owner) = self.owner_frame(item, name) else {
            return Ok(());
        };
        let base = format!("{} {name}", if actor { "actor" } else { "scene" });
        self.label = base.clone();
        let defaults = self.defaults(fields, "field", name);
        let scene_settings = self.scene_settings((!actor).then_some(name), settings, prog);
        self.scene_layer = match (&owner, &scene_settings) {
            (Owner::Scene(_), Ok(s)) => Some(super::hud_overlay::SceneLayer {
                name: name.to_owned(),
                layer: ldh_ir::ast::fixed_layer(s),
                default: ldh_ir::ast::default_text_layer(s),
                owns_pulse2: super::sfx_voice::owns_pulse2(s),
                box_font: super::hud_overlay::box_font(s, &prog.assets),
            }),
            _ => None,
        };
        let mut done = Vec::new();
        let mut failed = None;
        // Each handler and the script is a body with locals of its own,
        // numbered from 0 by the resolver (resolve/items.rs).
        for h in handlers {
            let trigger = h.trigger.map_or("", |t| t.text());
            self.label = format!("{base}, handler {trigger}");
            self.new_body(h.origin.span.start);
            match self.handler(h) {
                Ok((origin, trigger, when, block)) => done.push(IrHandler {
                    origin,
                    trigger,
                    when,
                    body: Body {
                        locals: self.locals(),
                        block,
                    },
                }),
                Err(why) => failed = Some(why),
            }
        }
        self.label = base;
        self.new_body(item.origin.span.start);
        let block = self.body_block(script);
        self.scene_layer = None;
        // A handler that failed whole (its trigger) is left out, and the
        // owner is refused; a failed statement in one is an Error node.
        let scene_settings = scene_settings.unwrap_or_else(|why| {
            failed = Some(why);
            Vec::new()
        });
        let handlers = done;
        let script = Body {
            locals: self.locals(),
            block,
        };
        let named: Vec<(&str, ldh_ir::ast::Origin, Option<ldh_ir::ast::Expr>)> = fields
            .iter()
            .zip(defaults)
            .map(|(f, d)| (f.name.map_or("", |n| n.text), f.origin, d))
            .collect();
        match owner {
            Owner::Kind(k) => {
                if let Some(kd) = prog.kinds.get_mut(k.0 as usize) {
                    for (n, origin, d) in named {
                        if let Some(f) = kd.fields.iter_mut().find(|f| f.decl.name == n) {
                            f.decl.default = d;
                            f.decl.origin = origin;
                        }
                    }
                    kd.handlers = handlers;
                    kd.script = script;
                    kd.size = super::program_decls::size_of(self.text(item.origin));
                }
            }
            Owner::Scene(s) => {
                if let Some(sd) = prog.scenes.get_mut(s.0 as usize) {
                    for (n, origin, d) in named {
                        if let Some(f) = sd.fields.iter_mut().find(|f| f.name == n) {
                            f.default = d;
                            f.origin = origin;
                        }
                    }
                    sd.handlers = handlers;
                    sd.script = script;
                    sd.settings = scene_settings;
                    sd.allow_tear = super::scene_settings::allows_tear(self.text(item.origin));
                }
            }
        }
        failed.map_or(Ok(()), Err)
    }
}
