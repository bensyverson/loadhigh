//! A whole program into the typed AST (design part 12 ▸ The typed AST):
//! every declaration's body and defaults elaborated (a default once, at its
//! declaration, in the declaration's scope, 03:75), the declarations'
//! facts filled from the symbols (program_decls.rs). The program is always
//! given, with an Error node wherever typing failed (part 12 ▸ The typed
//! AST, Revision 65); it is `failed` when anything was refused: a
//! diagnostic of error severity, from the elaborator or the stages before
//! it, a checker defect, or a part dropped.

use ldh_diag::{Diagnostic, Severity};
use ldh_ir::ast::{
    Body, CallableDecl, CallableKind, GlobalDecl, Handler as IrHandler, Local, Mutability, Owner,
    Program, TestDecl, Type,
};
use ldh_syntax::Parse;
use ldh_syntax::ast::ItemKind;

use super::super::Today;
use super::super::stmt::{Item, ItemBody, Param};
use super::{Decls, Elab, Output, Reported, Site, Want};
use crate::symbols::Symbols;

/// What elaborating a program gives: the typed AST, and what the
/// elaborator wrote.
pub(crate) struct Elaborated {
    /// The typed AST, an Error node wherever typing failed.
    pub program: Program,
    /// Whether anything was refused or dropped: the tree may hold an Error
    /// node, or lack a part.
    pub failed: bool,
    pub out: Output,
    /// The desugarer's and the resolver's diagnostics.
    pub earlier: Vec<Diagnostic>,
    /// The resolver's disagreements with the desugarer (resolve/drift.rs).
    pub drift: Vec<String>,
    /// The resolver's `resolutions` entries, by CST node.
    pub resolved: std::collections::HashMap<ldh_ir::ast::CstKey, crate::Resolution>,
}

/// Elaborates `files`, weighing what today's checker found.
pub(crate) fn elaborate(files: &[Parse], symbols: &Symbols<'_>, today: Today<'_>) -> Elaborated {
    let (core, mut earlier) = super::super::desugar(files, symbols);
    let resolved = super::super::resolve::resolve(files, symbols, &core);
    earlier.extend(resolved.diags.iter().cloned());
    let names = super::debug::names_of(&resolved);
    let decls = Decls::new(symbols)
        .with_constants(files)
        .with_assets(files)
        .with_pool_params(files)
        .with_std_pool_params();
    // Boxed: the elaborator sits under the whole walk (project/gotchas.md).
    let mut elab = Box::new(Elab::new(files, &decls, &names));
    elab.out.kept.extend(resolved.kept.iter().cloned());
    elab.old_clean = today.old_clean;
    elab.core = Some(&core);
    elab.param_writes = crate::exclusivity::program_writes(symbols, files);
    elab.lent_overlaps = today.effects.lent_overlaps.clone();
    elab.wait_nodes = today.effects.wait_nodes.clone();
    elab.killable = today.effects.killable.clone();
    elab.per_file_symbols();
    elab.map_tiles_options();
    elab.asset_refusals();
    elab.type_untyped_globals(&core);
    elab.note_failed_globals(&core);
    elab.number_events();
    elab.second_manifests(&core);
    elab.manifest_fonts();
    let (mut prog, field_gaps) =
        super::program_decls::skeleton(&decls, &core, &elab.events, &elab.event_ids);
    let gaps = super::program_facts::fill(files, &decls, &mut prog);
    let mut failed = !resolved.drift.is_empty();
    // A callable declared again is D-MEMBER-TWICE, today's checker's, and
    // the symbols hold the first's signature, so the second's body is
    // never typed against it (review rv19 L2; rulings ▸ Fifty-eighth round:
    // one fault, one error).
    let mut callables = std::collections::HashSet::new();
    for (fi, items) in core.files.iter().enumerate() {
        for item in items {
            if let (ItemBody::Callable { .. }, Some(n)) = (&item.body, item.name)
                && !callables.insert(n.text)
            {
                continue;
            }
            failed |= elab.item(fi as u32, item, &mut prog).is_err();
        }
    }
    // After the items: a gap in a declaration refused before elaboration (a
    // written type, an rng's seed past a `u16`) is that refusal's.
    // A field's whose written type its default's judging reported is
    // that report's (review rv77b F4).
    let field_gaps = field_gaps
        .into_iter()
        .filter(|g| {
            !elab
                .field_types_reported
                .contains(&(g.owner.clone(), g.field.clone()))
        })
        .map(|g| g.gap)
        .collect::<Vec<_>>();
    for (origin, what) in field_gaps.into_iter().chain(gaps) {
        if !elab.refused_decls_at.contains(&(origin.file, origin.span)) {
            elab.gap(origin, what);
        }
    }
    failed |= !super::std_merge::merge(files, &decls, &mut elab, &mut prog);
    let withdrawn = std::mem::take(&mut elab.out.withdrawn);
    earlier.retain(|d| {
        d.code != ldh_diag::Code::UnknownName
            || !withdrawn.contains(&(d.primary.file.clone(), d.primary.start))
    });
    let refused = elab
        .out
        .diags
        .iter()
        .chain(&earlier)
        .any(|d| d.severity == Severity::Error);
    // A part dropped as the parser's error that the parser never reported
    // would vanish silently: a defect (rulings ▸ Fifty-eighth round).
    if failed && !refused && elab.out.defects.is_empty() && today.old_clean {
        let origin = core.files.iter().flatten().next().map_or_else(
            || {
                ldh_ir::ast::Origin::hidden(
                    ldh_ir::ast::FileId(0),
                    ldh_ir::ast::Span { start: 0, end: 0 },
                    ldh_ir::ast::Hidden::Implied,
                )
            },
            |i| i.origin,
        );
        elab.defect(origin, "a part dropped with no diagnostic".to_owned());
    }
    failed |= !elab.out.defects.is_empty() || refused || elab.errors > 0;
    Elaborated {
        program: prog,
        failed,
        out: elab.out,
        earlier,
        drift: resolved.drift.clone(),
        resolved: resolved.table,
    }
}

impl<'a> Elab<'a, '_> {
    /// Elaborates item `item` of file `file` into `prog`.
    pub(super) fn item(
        &mut self,
        file: u32,
        item: &Item<'a>,
        prog: &mut Program,
    ) -> Result<(), Reported> {
        self.enter_item(file, item);
        // A callable's or an owner's body is typed around a written type
        // that failed, an Error type (review rv70 F1; the walk typed an
        // owner's body so too); any other item stops at it.
        let declared = self.declared_types(item);
        if !matches!(
            item.body,
            ItemBody::Callable { .. } | ItemBody::Owner { .. }
        ) {
            declared?;
        }
        let name = item.name.map_or("", |n| n.text);
        let pool_placed = self.pool_places(item);
        let done = match &item.body {
            ItemBody::Callable { params, body, .. } => {
                self.callable(item, name, params, body.as_ref(), prog)
            }
            ItemBody::Binding { init, ty } => {
                self.global(item, name, init.as_ref(), ty.is_some(), prog)
            }
            ItemBody::Owner {
                fields,
                settings,
                handlers,
                script,
            } => self.owner(
                item,
                name,
                (fields, settings.as_slice()),
                handlers,
                script,
                prog,
            ),
            ItemBody::Table { columns, rows } => self.table(item.origin, name, columns, rows, prog),
            ItemBody::Raster { target, bands } => {
                self.raster(item.origin, name, target, bands, prog)
            }
            ItemBody::Test { scene, script } => {
                let scene = self.test_frame(name, *scene);
                let block = self.body_block(script);
                prog.tests.push(TestDecl {
                    name: name.to_owned(),
                    origin: item.origin,
                    description: super::program_decls::description(self.text(item.origin)),
                    scene,
                    body: Body {
                        locals: Vec::new(),
                        block: Vec::new(),
                    },
                });
                let locals = self.locals();
                if let Some(t) = prog.tests.last_mut() {
                    t.body = Body { locals, block };
                }
                Ok(())
            }
            ItemBody::Record { fields } => {
                self.label = format!("record {name}");
                let Some(r) = self.decls.records.id(name) else {
                    return Ok(());
                };
                let defaults = self.defaults(fields, "field", name);
                if let Some(rec) = prog.records.get_mut(r as usize) {
                    for ((f, d), p) in rec.fields.iter_mut().zip(defaults).zip(fields) {
                        f.default = d;
                        f.origin = p.origin;
                    }
                }
                Ok(())
            }
            ItemBody::Union { variants } => {
                self.label = format!("union {name}");
                let Some(u) = self.decls.unions.id(name) else {
                    return Ok(());
                };
                for (vi, (_, fields)) in variants.iter().enumerate() {
                    let ds = self.defaults(fields, "field", name);
                    if let Some(v) = prog
                        .unions
                        .get_mut(u as usize)
                        .and_then(|u| u.variants.get_mut(vi))
                    {
                        for ((f, d), p) in v.fields.iter_mut().zip(ds).zip(fields) {
                            f.default = d;
                            f.origin = p.origin;
                        }
                    }
                }
                Ok(())
            }
            ItemBody::Game { edition } => self.game_edition(item, edition.as_ref(), prog),
            ItemBody::Map { raw, spawns } => self.legend_args(name, *raw, spawns, prog),
            ItemBody::Other if item.kind == ItemKind::Pool => self.pool_kind(item, name),
            ItemBody::Other | ItemBody::Event { .. } => Ok(()),
        };
        let done = done.and(declared);
        pool_placed.map_or(done, Err)
    }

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
    fn defaults(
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

    fn callable(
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
    fn global(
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
        let saved = self
            .text(item.origin)
            .split_whitespace()
            .any(|w| w == "saved");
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
    fn constant_overflow(&mut self, name: &str, init: ldh_ir::ast::Origin) {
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
    fn owner(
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
