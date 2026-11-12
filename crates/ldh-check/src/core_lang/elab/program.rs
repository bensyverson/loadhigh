//! A whole program into the typed AST (design part 12 ▸ The typed AST):
//! every declaration's body and defaults elaborated (a default once, at its
//! declaration, in the declaration's scope, 03:75), the declarations'
//! facts filled from the symbols (program_decls.rs). The checker gives the
//! program only when nothing was refused: no diagnostic of error severity,
//! from the elaborator or the stages before it, and no checker defect.

use std::collections::HashMap;

use ldh_diag::{Diagnostic, Severity};
use ldh_ir::ast::{
    Body, CallableDecl, CallableKind, GlobalDecl, Handler as IrHandler, KindId, Local, Mutability,
    Owner, Param as IrParam, Pass, Program, SceneId, TestDecl, Type,
};
use ldh_syntax::Parse;
use ldh_syntax::ast::ItemKind;

use super::super::stmt::{Item, ItemBody, Param};
use super::{Decls, Elab, Frame, Output, Reported, Site, Want};
use crate::symbols::Symbols;
use crate::ty::Ty;

/// What elaborating a program gives: the typed AST when nothing was
/// refused, and what the elaborator wrote.
pub(crate) struct Elaborated {
    pub program: Option<Program>,
    pub out: Output,
    /// The desugarer's and the resolver's diagnostics.
    pub earlier: Vec<Diagnostic>,
    /// Whether the program needs part 12 ▸ Inference that stays.
    pub inference: bool,
    /// The resolver's disagreements with the desugarer (resolve/drift.rs).
    pub drift: Vec<String>,
}

/// Elaborates `files`, whose events carry `events`' payload types
/// (event_types.rs); `old_clean` says today's checker accepted them.
pub(crate) fn elaborate(
    files: &[Parse],
    symbols: &Symbols<'_>,
    events: &HashMap<String, Vec<Ty>>,
    old_clean: bool,
) -> Elaborated {
    let (core, mut earlier) = super::super::desugar(files, symbols);
    let resolved = super::super::resolve::resolve(files, symbols, &core);
    earlier.extend(resolved.diags.iter().cloned());
    let names = super::debug::names_of(&resolved);
    let decls = Decls::new(symbols).with_constants(files);
    let mut elab = Elab::new(files, &decls, &names);
    elab.old_clean = old_clean;
    let mut events = events.clone();
    for name in super::program_decls::handler_events(&core) {
        events.entry(name).or_default();
    }
    let events = &events;
    elab.events = events.clone();
    let mut names: Vec<&String> = events.keys().collect();
    names.sort();
    elab.event_ids = names
        .into_iter()
        .enumerate()
        .map(|(i, n)| (n.clone(), i as u32))
        .collect();
    elab.event_lines = super::program_decls::event_lines(files);
    let mut prog = super::program_decls::skeleton(&decls, &core, events);
    let mut failed = !resolved.drift.is_empty();
    for (fi, items) in core.files.iter().enumerate() {
        for item in items {
            failed |= elab.item(fi as u32, item, &mut prog).is_err();
        }
    }
    let refused = elab
        .out
        .diags
        .iter()
        .chain(&earlier)
        .any(|d| d.severity == Severity::Error);
    // A part dropped as the parser's error that the parser never reported
    // would vanish silently: a defect (rulings ▸ Fifty-eighth round).
    if failed && !refused && elab.out.defects.is_empty() && old_clean {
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
    failed |= !elab.out.defects.is_empty() || refused;
    Elaborated {
        program: (!failed).then_some(prog),
        out: elab.out,
        earlier,
        inference: elab.inference,
        drift: resolved.drift.clone(),
    }
}

impl<'a> Elab<'a, '_> {
    /// Elaborates item `item` of file `file` into `prog`.
    fn item(&mut self, file: u32, item: &Item<'a>, prog: &mut Program) -> Result<(), Reported> {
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
        let name = item.name.map_or("", |n| n.text);
        match &item.body {
            ItemBody::Callable { params, body, .. } => {
                self.callable(item, name, params, body.as_ref(), prog)
            }
            ItemBody::Binding { init, ty } => {
                self.global(item, name, init.as_ref(), ty.is_some(), prog)
            }
            ItemBody::Owner {
                fields,
                handlers,
                script,
            } => self.owner(item, name, fields, handlers, script, prog),
            ItemBody::Test { scene, script } => {
                self.label = format!("test {name}");
                let scene = scene
                    .and_then(|s| self.decls.scenes.id(s.text))
                    .map(SceneId);
                self.frame.owner = scene.map(Owner::Scene);
                self.frame.region = super::Region::Test;
                let block = self.block(script);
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
                let block = block?;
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
                let defaults = self.defaults(fields, "field")?;
                if let Some(rec) = prog.records.get_mut(r as usize) {
                    for (f, d) in rec.fields.iter_mut().zip(defaults) {
                        f.default = d;
                    }
                }
                Ok(())
            }
            ItemBody::Union { variants } => {
                self.label = format!("union {name}");
                let Some(u) = self.decls.unions.id(name) else {
                    return Ok(());
                };
                let mut failed = None;
                for (vi, (_, fields)) in variants.iter().enumerate() {
                    match self.defaults(fields, "field") {
                        Ok(ds) => {
                            if let Some(v) = prog
                                .unions
                                .get_mut(u as usize)
                                .and_then(|u| u.variants.get_mut(vi))
                            {
                                for (f, d) in v.fields.iter_mut().zip(ds) {
                                    f.default = d;
                                }
                            }
                        }
                        Err(why) => failed = Some(why),
                    }
                }
                failed.map_or(Ok(()), Err)
            }
            ItemBody::Other => Ok(()),
        }
    }

    /// Starts a body whose resolver slots are counted under (file, `start`):
    /// no local of the body before it is in its frame.
    fn new_body(&mut self, start: u32) {
        let key = (self.frame.file, start);
        self.frame.next_slot = self.names.item_slots.get(&key).copied().unwrap_or(0);
        self.frame.decl_locals.clear();
        self.frame.locals.clear();
        self.frame.fixed.clear();
        self.frame.narrowed.clear();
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
    /// `what` (`parameter`, `field`) default.
    fn defaults(
        &mut self,
        params: &[Param<'a>],
        what: &str,
    ) -> Result<Vec<Option<ldh_ir::ast::Expr>>, Reported> {
        let mut out = Vec::new();
        let mut failed = None;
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
            let r = ty.and_then(|t| {
                self.checked(d, Want::Exactly(t, Site::named(what, name, p.origin.span)))
            });
            match r {
                Ok(e) => out.push(Some(e)),
                Err(why) => {
                    out.push(None);
                    failed = Some(why);
                }
            }
        }
        failed.map_or(Ok(out), Err)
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
        let defaults = self.defaults(params, "parameter");
        let mut decl_params = Vec::new();
        for (i, p) in params.iter().enumerate() {
            let pname = p.name.map_or("", |n| n.text);
            let ty = sig.params.get(i).and_then(|s| self.decls.ty(&s.ty));
            let Some(ty) = ty else {
                return Err(self.defect(p.origin, format!("a parameter with no type: {pname}")));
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
        let Some(returns) = returns else {
            return Err(self.defect(item.origin, format!("no result type for {name}")));
        };
        self.frame.callable = name.to_owned();
        self.frame.returns = Some(returns.clone());
        let block = body.map(|b| self.block(b)).transpose();
        for (p, d) in decl_params.iter_mut().zip(defaults?) {
            p.default = d;
        }
        let block = block?.unwrap_or_default();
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
        Ok(())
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
        let declared = if annotated {
            self.decls.global(name).map(|(_, t)| t)
        } else {
            None
        };
        let value = match (init, declared.clone()) {
            (Some(e), Some(t)) => Some(self.checked(
                e,
                Want::Exactly(t, Site::named(word, name, item.origin.span)),
            )?),
            (Some(e), None) => Some(self.untyped_value(e, name)?),
            (None, _) => None,
        };
        let ty = match (declared, &value) {
            (Some(t), _) => t,
            (None, Some(v)) => v.ty.clone(),
            (None, None) => {
                return Err(self.defect(item.origin, format!("a global with no type: {name}")));
            }
        };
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
        Ok(())
    }

    /// An actor or a scene: its fields' defaults, handlers and script, its
    /// fields named bare.
    fn owner(
        &mut self,
        item: &Item<'a>,
        name: &str,
        fields: &[Param<'a>],
        handlers: &[super::super::stmt::Handler<'a>],
        script: &super::super::stmt::Block<'a>,
        prog: &mut Program,
    ) -> Result<(), Reported> {
        let actor = item.kind == ItemKind::Actor;
        let owner = if actor {
            self.decls.kinds.id(name).map(|k| Owner::Kind(KindId(k)))
        } else {
            self.decls.scenes.id(name).map(|s| Owner::Scene(SceneId(s)))
        };
        let Some(owner) = owner else { return Ok(()) };
        self.frame.owner = Some(owner);
        let base = format!("{} {name}", if actor { "actor" } else { "scene" });
        self.label = base.clone();
        let defaults = self.defaults(fields, "field");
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
        let block = self.block(script);
        let defaults = defaults?;
        if let Some(why) = failed {
            return Err(why);
        }
        let block = block?;
        let handlers = done;
        let script = Body {
            locals: self.locals(),
            block,
        };
        let named: Vec<(&str, Option<ldh_ir::ast::Expr>)> = fields
            .iter()
            .zip(defaults)
            .map(|(f, d)| (f.name.map_or("", |n| n.text), d))
            .collect();
        match owner {
            Owner::Kind(k) => {
                if let Some(kd) = prog.kinds.get_mut(k.0 as usize) {
                    for (n, d) in named {
                        if let Some(f) = kd.fields.iter_mut().find(|f| f.decl.name == n) {
                            f.decl.default = d;
                        }
                    }
                    kd.handlers = handlers;
                    kd.script = script;
                    kd.size = super::program_decls::size_of(self.text(item.origin));
                }
            }
            Owner::Scene(s) => {
                if let Some(sd) = prog.scenes.get_mut(s.0 as usize) {
                    for (n, d) in named {
                        if let Some(f) = sd.fields.iter_mut().find(|f| f.name == n) {
                            f.default = d;
                        }
                    }
                    sd.handlers = handlers;
                    sd.script = script;
                }
            }
        }
        Ok(())
    }
}
