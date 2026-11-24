//! The embedded std modules a program uses, merged into its typed AST (03
//! ▸ How `use std.m` resolves; the integrator's shape, 2026-11-12): each
//! module's declarations are the program's under their qualified names
//! (`sound.stop`), as the symbols already hold them, so their ids are the
//! program's; each module's file is numbered after the program's files
//! (its origins' file id), and its bodies and defaults are elaborated in
//! the module's own namespace, where `stop` names `sound.stop`.
//!
//! A module is merged once however many paths reach it, keyed by its path
//! (rulings ▸ Sixty-seventh round 8): std.sequencer's `sound.pulse` is the
//! program's own `sound.pulse`, as today's checker declares it. A module's elaborator diagnostics and defects are the program's
//! defects: ldh-std keeps each module clean, so one is a toolchain bug.

use ldh_ir::ast::Program;
use ldh_syntax::Parse;
use ldh_syntax::ast::ItemKind;

use super::super::stmt::Item;
use super::{Decls, Defect, Elab};
use crate::std_modules::StdModule;
use crate::symbols::Symbols;

/// Each std module the program reaches, directly or through another
/// module, once, with the prefix its items have in the program's symbols
/// (`sound.`), in power-on order: a module after the modules it uses, and
/// otherwise in the prefixes' order (04 ▸ Power-on; rulings ▸
/// Hundred-fifth round 1). The typed AST numbers their files so, which is
/// how the interpreter starts their `var`s first and in that order.
pub(crate) fn reached(syms: &Symbols<'_>) -> Vec<(String, &'static StdModule)> {
    let mut seen = std::collections::BTreeMap::new();
    let mut todo: Vec<&'static StdModule> = syms.modules.values().copied().collect();
    while let Some(m) = todo.pop() {
        if seen.insert(format!("{}.", m.module.name()), m).is_none() {
            todo.extend(m.program.symbols.modules.values().copied());
        }
    }
    // A depth-first post-order over the modules each uses, roots and uses
    // taken in the prefixes' order. std's modules use one another without
    // a cycle and only a few deep, so an explicit stack is not needed.
    fn visit(
        m: &'static StdModule,
        done: &mut std::collections::BTreeSet<ldh_std::Module>,
        out: &mut Vec<(String, &'static StdModule)>,
    ) {
        if !done.insert(m.module) {
            return;
        }
        let mut uses: Vec<&'static StdModule> =
            m.program.symbols.modules.values().copied().collect();
        uses.sort_by_key(|u| u.module.name());
        for u in uses {
            visit(u, done, out);
        }
        out.push((format!("{}.", m.module.name()), m));
    }
    let mut done = std::collections::BTreeSet::new();
    let mut out = Vec::with_capacity(seen.len());
    for m in seen.into_values() {
        visit(m, &mut done, &mut out);
    }
    out
}

/// Merges every std module `files`' program reaches into `prog`, typed
/// with the program's declarations `decls`; the defects go to `elab`.
/// False when a module failed.
pub(super) fn merge(
    files: &[Parse],
    decls: &Decls<'_, '_>,
    elab: &mut Elab<'_, '_>,
    prog: &mut Program,
) -> bool {
    let modules = reached(decls.syms);
    if modules.is_empty() {
        return true;
    }
    let mut all: Vec<Parse> = files.to_vec();
    all.extend(modules.iter().map(|(_, m)| m.program.files[0].clone()));
    let mut ok = true;
    for (i, (prefix, m)) in modules.iter().enumerate() {
        let first = files.len() + i;
        let defects = module(&all, first, prefix, m, decls, elab.old_clean, prog);
        ok &= defects.is_empty();
        elab.out.defects.extend(defects);
    }
    ok
}

/// Elaborates module `m`, file `first` of `all`, into `prog`: its defects,
/// its diagnostics among them.
fn module(
    all: &[Parse],
    first: usize,
    prefix: &str,
    m: &'static StdModule,
    main: &Decls<'_, '_>,
    old_clean: bool,
    prog: &mut Program,
) -> Vec<Defect> {
    let own = &all[first..=first];
    let syms = &m.program.symbols;
    let (core, earlier) = super::super::desugar::desugar_at(own, syms, first as u32);
    let resolved = super::super::resolve::resolve_at(own, syms, &core, first as u32);
    let names = super::debug::names_of(&resolved);
    let decls = Decls {
        syms,
        enums: main.enums.within(prefix),
        unions: main.unions.within(prefix),
        records: main.records.within(prefix),
        protocols: main.protocols.within(prefix),
        kinds: main.kinds.within(prefix),
        globals: main.globals.within(prefix),
        tables: main.tables.within(prefix),
        assets: main.assets.within(prefix),
        pools: main.pools.within(prefix),
        scenes: main.scenes.within(prefix),
        callables: main.callables.within(prefix),
        rngs: main.rngs.within(prefix),
        constants: Default::default(),
        zeros: Default::default(),
        overflows: Default::default(),
        members: Default::default(),
        member_index: Default::default(),
        map_sets: Default::default(),
        picture_tiles: Default::default(),
        canvas_sizes: Default::default(),
        pool_params: Default::default(),
        part_enums: super::sprite_parts::part_enums(syms),
        tones: Default::default(),
    }
    .with_constants(own)
    .with_assets(own)
    .with_pool_params(own);
    let mut elab = Box::new(Elab::new(all, &decls, &names));
    elab.old_clean = old_clean;
    elab.core = Some(&core);
    elab.param_writes = crate::exclusivity::program_writes(syms, own);
    elab.type_untyped_globals(&core);
    let mut failed = !resolved.drift.is_empty();
    for item in core.files.iter().flatten() {
        failed |= elab.item(first as u32, item, prog).is_err();
        place(main, &decls, item, prog);
    }
    let origin = core.files.iter().flatten().next().map(|i| i.origin);
    let mut out = elab.out.defects;
    let diags = earlier.iter().chain(&resolved.diags).chain(&elab.out.diags);
    if let Some(origin) = origin {
        out.extend(diags.map(|d| Defect {
            origin,
            what: format!(
                "std module {}: {} {}",
                m.module.path(),
                d.code.name(),
                d.message
            ),
        }));
        if failed && out.is_empty() {
            out.push(Defect {
                origin,
                what: format!(
                    "std module {}: a part dropped with no diagnostic",
                    m.module.path()
                ),
            });
        }
    }
    out
}

/// Gives item `item`'s declaration in `prog` the item's origin, which the
/// skeleton could not (it reads the program's files alone), and its
/// qualified name (program.rs names a callable as its body does).
fn place(main: &Decls<'_, '_>, decls: &Decls<'_, '_>, item: &Item<'_>, prog: &mut Program) {
    let Some(name) = item.name.map(|n| n.text) else {
        return;
    };
    macro_rules! set {
        ($ids:ident, $list:ident) => {
            if let Some(i) = decls.$ids.id(name)
                && let Some(d) = prog.$list.get_mut(i as usize)
            {
                d.origin = item.origin;
                d.name = main.$ids.name(i).to_owned();
            }
        };
    }
    match item.kind {
        ItemKind::Record => set!(records, records),
        ItemKind::Enum => set!(enums, enums),
        ItemKind::Union => set!(unions, unions),
        ItemKind::Table => set!(tables, tables),
        ItemKind::Const | ItemKind::Var => set!(globals, globals),
        ItemKind::Fn | ItemKind::Proc | ItemKind::Task => set!(callables, callables),
        // A protocol's fields have no body to give them their own origins
        // (program.rs), so each takes the protocol's, as the skeleton gives
        // a program's (review rv52 F2).
        ItemKind::Protocol => {
            set!(protocols, protocols);
            if let Some(i) = decls.protocols.id(name)
                && let Some(d) = prog.protocols.get_mut(i as usize)
            {
                for f in &mut d.fields {
                    f.origin = item.origin;
                }
            }
        }
        ItemKind::Actor => set!(kinds, kinds),
        ItemKind::Pool => set!(pools, pools),
        ItemKind::Scene => set!(scenes, scenes),
        _ => {}
    }
}
