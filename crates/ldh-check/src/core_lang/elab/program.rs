//! A whole program into the typed AST (design part 12 ▸ The typed AST):
//! every declaration's body and defaults elaborated (a default once, at its
//! declaration, in the declaration's scope, 03:75), the declarations'
//! facts filled from the symbols (program_decls.rs). The program is always
//! given, with an Error node wherever typing failed (part 12 ▸ The typed
//! AST, Revision 65); it is `failed` when anything was refused: a
//! diagnostic of error severity, from the elaborator or the stages before
//! it, a checker defect, or a part dropped.

use ldh_diag::{Diagnostic, Severity};
use ldh_ir::ast::{Body, Program, TestDecl};
use ldh_syntax::Parse;
use ldh_syntax::ast::ItemKind;

use super::super::Today;
use super::super::stmt::{Item, ItemBody};
use super::{Decls, Elab, Output, Reported};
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
    elab.variable_game_fonts();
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
    // Once every body is typed: the draws of the code each scene runs.
    elab.callee_fixed_rows(&prog);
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
}
