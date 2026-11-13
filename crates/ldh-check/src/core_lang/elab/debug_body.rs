//! The elaborator's body probe, for the forms that need a frame: the
//! statements of `fn probe` or `proc probe` (its parameters and annotated
//! locals bound in the frame, each assignment's place elaborated by
//! `place`, each call statement by `check`), or the default of an
//! actor's field `probe` (the actor the frame's owner). The statements
//! themselves are the statements leaf's; this walks only what a test of
//! places, calls and owner names needs.

use ldh_ir::ast::{KindId, Owner, Printer, Type};
use ldh_syntax::Parse;
use ldh_syntax::ast::ItemKind;

use super::super::resolve::Res;
use super::super::stmt::{Item, ItemBody, Param, PatternKind, StmtKind};
use super::debug::{Probe, names_of, printed, program};
use super::place::Access;
use super::{Decls, Elab, Site, Val, Want};
use crate::symbols::Symbols;

/// Elaborates the body probe of `files` (the module doc says which).
pub fn probe_body(files: &[Parse]) -> Probe {
    let symbols = Symbols::collect(files);
    let (core, _) = super::super::desugar(files, &symbols);
    let resolved = super::super::resolve::resolve(files, &symbols, &core);
    let names = names_of(&resolved);
    let decls = Decls::new(&symbols)
        .with_constants(files)
        .with_assets(files);
    let prog = program(&decls);
    // Boxed: the elaborator sits under the whole walk (project/gotchas.md).
    let mut elab = Box::new(Elab::new(files, &decls, &names));
    elab.core = Some(&core);
    let typed = |t: Option<ldh_syntax::ast::TypeRef<'_>>| {
        let t = t.expect("a probe's types are written");
        let t = symbols.resolve_type(t).expect("a probe's type resolves");
        decls.ty(&t).expect("a probe's type is a typed AST's")
    };
    let mut last: Option<String> = None;
    let mut value: Option<Val> = None;
    for item in &core.files[0] {
        // A test's `set`s: each place typed as a write, no write rule
        // applied.
        if let ItemBody::Test { script, .. } = &item.body {
            for st in &script.stmts {
                if let StmtKind::Set { place, .. } = &st.kind {
                    last = Some(match elab.place(place, Access::Set) {
                        Ok(p) => {
                            format!("{}: {}", Printer::new(&prog).place(&p), decls.name(&p.ty))
                        }
                        Err(_) => "<unknown>".to_owned(),
                    });
                }
            }
            continue;
        }
        if !item.name.is_some_and(|n| n.text == "probe") {
            if let Some(v) = owner_probe(&mut elab, item, &typed) {
                value = Some(v);
            }
            continue;
        }
        let ItemBody::Callable {
            params,
            body: Some(block),
            ..
        } = &item.body
        else {
            continue;
        };
        elab.label = format!("{} probe", keyword(item.kind));
        elab.frame.callable = "probe".to_owned();
        for p in params {
            let name = p.name.map_or("", |n| n.text).to_owned();
            elab.frame.params.push(typed(p.ty));
            elab.frame.param_names.push((name, p.inout));
        }
        for st in &block.stmts {
            match &st.kind {
                StmtKind::Let {
                    mutable,
                    pattern,
                    ty: Some(t),
                    ..
                } => {
                    let PatternKind::Name(id) = &pattern.kind else {
                        continue;
                    };
                    let slot = resolved.names.iter().find_map(|n| match n.res {
                        Res::Local(s) if n.text == id.text => Some(s),
                        _ => None,
                    });
                    if let Some(s) = slot {
                        elab.frame.locals.insert(s, typed(Some(*t)));
                        if !mutable {
                            elab.frame.fixed.insert(s);
                        }
                    }
                }
                StmtKind::Assign { place, .. } => {
                    last = Some(match elab.place(place, Access::Write) {
                        Ok(p) => {
                            format!("{}: {}", Printer::new(&prog).place(&p), decls.name(&p.ty))
                        }
                        Err(_) => "<unknown>".to_owned(),
                    });
                }
                StmtKind::Call(c) => {
                    let v = elab.call(c, &Want::Nothing);
                    value = Some(v);
                    last = None;
                }
                _ => {}
            }
        }
    }
    let v = value.unwrap_or_else(|| Val::unknown(fake_origin(), super::Reported::issued()));
    let mut probe = printed(files, &decls, &elab, &v);
    if let Some(l) = last {
        probe.expr = l;
    }
    probe
}

/// The default of field `probe` of actor `item`, checked against the
/// field's type with the actor the frame's owner.
fn owner_probe<'a>(
    elab: &mut Elab<'a, '_>,
    item: &Item<'a>,
    typed: &dyn Fn(Option<ldh_syntax::ast::TypeRef<'a>>) -> Type,
) -> Option<Val> {
    let ItemBody::Owner { fields, .. } = &item.body else {
        return None;
    };
    let f: &Param<'a> = fields
        .iter()
        .find(|f| f.name.is_some_and(|n| n.text == "probe"))?;
    let kind = elab.decls.kinds.id(item.name?.text)?;
    elab.frame.owner = Some(Owner::Kind(KindId(kind)));
    elab.label = format!("actor {}", item.name?.text);
    let ty = typed(f.ty);
    let init = f.default.as_ref()?;
    Some(elab.check(
        init,
        &Want::Exactly(ty, Site::named("field", "probe", f.origin.span)),
    ))
}

fn keyword(k: ItemKind) -> &'static str {
    match k {
        ItemKind::Proc => "proc",
        _ => "fn",
    }
}

fn fake_origin() -> ldh_ir::ast::Origin {
    ldh_ir::ast::Origin::hidden(
        ldh_ir::ast::FileId(0),
        ldh_ir::ast::Span { start: 0, end: 0 },
        ldh_ir::ast::Hidden::Implied,
    )
}
