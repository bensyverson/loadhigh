//! The elaborator's test hook: the value of a program's probe, the last
//! top-level `let`/`var probe` of its first file, checked under one want,
//! with what the elaborator wrote. The declarations above it are read
//! from the symbols (decls.rs), so a probe can name any top-level `let` or
//! `var`.

use ldh_diag::{Code, Diagnostic};
use ldh_ir::ast::{
    Body, CallableDecl, CallableKind, EnumDecl, FieldDecl, GlobalDecl, KindDecl, KindField,
    Mutability, Origin, Printer, Program, ProtocolDecl, RecordDecl, Size, Span, TableDecl,
    TableRow, Type, UnionDecl, VariantDecl,
};
use ldh_syntax::Parse;
use ldh_syntax::ast::ItemKind;

use super::super::resolve::Res;
use super::super::stmt::{Item, ItemBody};
use super::{Decls, Elab, Names, Region, Site, Val, Want};
use crate::symbols::Symbols;

/// The want a probe is checked under.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProbeWant {
    /// `Exactly` the probe's annotation, worded as a top-level binding.
    Declared,
    /// `Bool`, worded as an `if`'s condition.
    Bool,
    /// `Integer`, worded as `repeat`'s count.
    Integer,
    /// `Unsigned`, worded as `wait`'s count.
    Unsigned,
    /// `Nothing`: a literal stays waiting.
    Nothing,
    /// `Nothing`, then the default a literal takes with no context.
    Settled,
    /// `Exactly` the annotation, worded as argument `k` of `take`.
    Argument,
    /// `Exactly` the annotation, worded as the `return` of `f`.
    Return,
    /// `Exactly` the annotation, worded as value 1 of `emit Scored`, whose
    /// payload the `emit` at line 40 fixed.
    Emit,
}

/// What the elaborator gave for a probe.
#[derive(Debug, Default)]
pub struct Probe {
    /// The typed-AST expression and its type, `<literal T>` for a literal
    /// still waiting, `<unknown>` after an error.
    pub expr: String,
    /// Each diagnostic as `CODE [text] message | remedy`, then ` fix:
    /// replacement` for each fix.
    pub diags: Vec<String>,
    /// Each checker defect as `[text] what`.
    pub defects: Vec<String>,
    /// The side-table entries, sorted: `[text] ty` for `expr_types`,
    /// `[text] -> resolution` for `resolutions`.
    pub tables: Vec<String>,
}

/// Elaborates the probe of `files` under `want`, with a quiet sink when
/// `quiet`.
pub fn probe(files: &[Parse], want: ProbeWant, quiet: bool) -> Probe {
    probe_passes(files, want, &[quiet], Region::Body)
}

/// As [`probe`], loud, the probe's value standing in `region` (a test, a
/// raster band).
pub fn probe_in(files: &[Parse], want: ProbeWant, region: Region) -> Probe {
    probe_passes(files, want, &[false], region)
}

/// Elaborates the probe twice on one elaborator, first with a quiet sink
/// (as the inferences do, part 12 ▸ Inference that stays), then loud: what
/// the loud pass reports.
pub fn probe_twice(files: &[Parse], want: ProbeWant) -> Probe {
    probe_passes(files, want, &[true, false], Region::Body)
}

fn probe_passes(files: &[Parse], want: ProbeWant, passes: &[bool], region: Region) -> Probe {
    let symbols = Symbols::collect(files);
    let (program, _) = super::super::desugar(files, &symbols);
    let resolved = super::super::resolve::resolve(files, &symbols, &program);
    let names = names_of(&resolved);
    let decls = Decls::new(&symbols)
        .with_constants(files)
        .with_assets(files);
    let Some((item, ty, init)) = probe_item(&program.files[0]) else {
        panic!("no top-level probe with a value");
    };
    let keyword = if item.kind == ItemKind::Var {
        "var"
    } else {
        "let"
    };
    // Boxed: the elaborator sits under the whole walk (project/gotchas.md).
    let mut elab = Box::new(Elab::new(files, &decls, &names));
    elab.core = Some(&program);
    elab.label = format!("{keyword} probe");
    elab.frame.region = region;
    let settle = want == ProbeWant::Settled;
    let declared = || {
        let t = ty.expect("a declared probe has a type");
        let t = symbols.resolve_type(t).expect("the probe's type resolves");
        decls.ty(&t).expect("the probe's type is a typed AST's")
    };
    let want = match want {
        ProbeWant::Declared => {
            Want::Exactly(declared(), Site::named(keyword, "probe", item.origin.span))
        }
        ProbeWant::Argument => Want::Exactly(declared(), Site::argument("k", "take")),
        ProbeWant::Return => Want::Exactly(declared(), Site::returned("f")),
        ProbeWant::Emit => Want::Exactly(declared(), Site::emit("Scored", 1, ":40".to_owned())),
        ProbeWant::Bool => Want::Bool(Site::condition("if")),
        ProbeWant::Integer => Want::Integer(Site::count("repeat")),
        ProbeWant::Unsigned => {
            Want::Unsigned(Site::wait(&format!("wait {}", elab.text(init.origin))))
        }
        ProbeWant::Nothing | ProbeWant::Settled => Want::Nothing,
    };
    let (last, before) = passes.split_last().expect("one pass");
    for quiet in before {
        elab.quiet = *quiet;
        let v = elab.check(init, &want);
        if settle {
            elab.settle(v);
        }
    }
    elab.quiet = *last;
    let mut v = elab.check(init, &want);
    if settle {
        v = elab.settle(v);
    }
    printed(files, &decls, &elab, &v)
}

/// The resolver's names as the elaborator reads them.
pub(super) fn names_of(resolved: &super::super::resolve::Resolved<'_>) -> Names {
    let mut names = Names::default();
    for n in &resolved.names {
        names.by_origin.insert(n.origin, n.res);
        if let Res::Local(slot) = n.res {
            let at = (n.origin.file.0, slot);
            names.by_slot.entry(at).or_default().push(n.origin);
        }
    }
    for v in names.by_slot.values_mut() {
        v.sort_by_key(|o| (o.span.start, o.span.end));
        v.dedup();
    }
    for d in resolved
        .diags
        .iter()
        .filter(|d| d.code == Code::UnknownName)
    {
        let s = &d.primary;
        names.unknown.insert((s.file.clone(), s.start));
    }
    names.binders = resolved.binders.clone();
    names.temps = resolved.temps.clone();
    names.item_slots = resolved.item_slots.clone();
    names
}

/// The last top-level binding named `probe` with a value.
fn probe_item<'i, 'a>(
    items: &'i [Item<'a>],
) -> Option<(
    &'i Item<'a>,
    Option<ldh_syntax::ast::TypeRef<'a>>,
    &'i super::super::tree::Expr<'a>,
)> {
    items.iter().rev().find_map(|item| match &item.body {
        ItemBody::Binding {
            ty,
            init: Some(init),
        } if item.name.is_some_and(|n| n.text == "probe") => Some((item, *ty, init)),
        _ => None,
    })
}

pub(super) fn printed(
    files: &[Parse],
    decls: &Decls<'_, '_>,
    elab: &Elab<'_, '_>,
    v: &Val,
) -> Probe {
    let text =
        |file: usize, start: usize, end: usize| files[file].source()[start..end].trim().to_owned();
    let program = program(decls);
    let expr = match v {
        // The printer recurses, so a tree deeper than the desugarer's limit
        // (a long left chain) is shown by its type alone.
        Val::Typed(e) if deeper_than(e, crate::expr::MAX_EXPR_DEPTH) => {
            format!("<deep>: {}", decls.name(&e.ty))
        }
        Val::Typed(e) => {
            let scope = ldh_ir::ast::Scope {
                owner: elab.frame.owner,
                ..Default::default()
            };
            let printer = Printer::new(&program).in_scope(scope);
            format!("{}: {}", printer.expr(e), decls.name(&e.ty))
        }
        Val::Lit { origin, .. } => format!("<literal {}>", elab.text(*origin)),
        Val::Pending(p) => format!("<literal {}>", elab.text(p.origin)),
        Val::Set(s) => format!("<literal {}>", elab.text(s.origin)),
        Val::Unknown { .. } => "<unknown>".to_owned(),
    };
    let diags = elab.out.diags.iter().map(|d| diag_line(files, d)).collect();
    let defects = elab
        .out
        .defects
        .iter()
        .map(|d| format!("[{}] {}", elab.text(d.origin), d.what))
        .collect();
    let mut tables: Vec<String> = elab
        .out
        .expr_types
        .iter()
        .map(|(k, t)| format!("[{}] {t}", text(k.file, k.start, k.end)))
        .chain(
            elab.out
                .resolutions
                .iter()
                .map(|(k, r)| format!("[{}] -> {r:?}", text(k.file, k.start, k.end))),
        )
        .collect();
    tables.sort();
    Probe {
        expr,
        diags,
        defects,
        tables,
    }
}

/// Whether `e` nests more than `limit` operator levels, walked by a loop
/// down its left spine and right operands.
fn deeper_than(e: &ldh_ir::ast::Expr, limit: usize) -> bool {
    use ldh_ir::ast::ExprKind as K;
    let mut stack = vec![(e, 0usize)];
    while let Some((e, d)) = stack.pop() {
        if d > limit {
            return true;
        }
        match &e.kind {
            K::Binary { lhs, rhs, .. } => {
                stack.push((lhs, d + 1));
                stack.push((rhs, d + 1));
            }
            K::Unary { operand: x, .. } | K::Convert { value: x, .. } => stack.push((x, d + 1)),
            K::If {
                cond,
                then,
                otherwise,
            } => {
                stack.push((cond, d + 1));
                stack.push((then, d + 1));
                stack.push((otherwise, d + 1));
            }
            _ => {}
        }
    }
    false
}

pub(super) fn diag_line(files: &[Parse], d: &Diagnostic) -> String {
    let file = files
        .iter()
        .find(|f| f.span(0, 0).file == d.primary.file)
        .expect("a diagnostic in a parsed file");
    let at = file.source()[d.primary.start..d.primary.end].trim();
    let mut line = format!(
        "{} [{at}] {} | {}",
        d.code.name(),
        d.message,
        d.remedy.as_deref().unwrap_or("")
    );
    for f in &d.fixes {
        line.push_str(&format!(" fix: {}", f.replacement));
    }
    line
}

/// The declarations the printer names: globals, records, enums, unions,
/// protocols, kinds, tables and callables, each member by name.
pub(super) fn program(decls: &Decls<'_, '_>) -> Program {
    let origin = Origin::hidden(
        ldh_ir::ast::FileId(0),
        Span { start: 0, end: 0 },
        ldh_ir::ast::Hidden::Implied,
    );
    let field = |name: &str, ty: Type| FieldDecl {
        name: name.to_owned(),
        origin,
        ty,
        default: None,
    };
    let typed = |t: &crate::ty::Ty| decls.ty(t).unwrap_or(Type::Unit);
    let globals = decls
        .globals
        .names()
        .iter()
        .map(|n| GlobalDecl {
            name: (*n).to_owned(),
            origin,
            ty: decls.global(n).map_or(Type::Unit, |(_, t)| t),
            mutability: Mutability::Var,
            value: None,
            saved: false,
        })
        .collect();
    let records = decls
        .records
        .names()
        .iter()
        .map(|n| RecordDecl {
            name: (*n).to_owned(),
            origin,
            fields: decls.syms.records[n]
                .iter()
                .map(|f| field(f.name, typed(&f.ty)))
                .collect(),
        })
        .collect();
    let enums = decls
        .enums
        .names()
        .iter()
        .map(|n| EnumDecl {
            name: (*n).to_owned(),
            origin,
            members: decls.syms.enums[n]
                .iter()
                .map(|m| (*m).to_owned())
                .collect(),
        })
        .collect();
    let unions = decls
        .unions
        .names()
        .iter()
        .map(|n| UnionDecl {
            name: (*n).to_owned(),
            origin,
            variants: decls.syms.unions[n]
                .iter()
                .map(|v| VariantDecl {
                    name: v.name.to_owned(),
                    origin,
                    fields: v
                        .fields
                        .iter()
                        .map(|f| field(f.name, typed(&f.ty)))
                        .collect(),
                })
                .collect(),
        })
        .collect();
    let names_of = |t: &Type| decls.field_names(t).unwrap_or_default();
    let protocols = (0..decls.protocols.names().len() as u32)
        .map(|i| {
            let t = Type::Protocol(ldh_ir::ast::ProtocolId(i));
            ProtocolDecl {
                name: decls.protocols.name(i).to_owned(),
                origin,
                fields: names_of(&t).iter().map(|f| field(f, Type::Unit)).collect(),
            }
        })
        .collect();
    let kinds = (0..decls.kinds.names().len() as u32)
        .map(|i| {
            let t = Type::Kind(ldh_ir::ast::KindId(i));
            KindDecl {
                name: decls.kinds.name(i).to_owned(),
                origin,
                size: Size {
                    width: 8,
                    height: 8,
                },
                hitbox: None,
                sprite: None,
                fields: names_of(&t)
                    .iter()
                    .map(|f| KindField {
                        decl: field(f, Type::Unit),
                        root: None,
                    })
                    .collect(),
                conforms: Vec::new(),
                handlers: Vec::new(),
                script: Body::default(),
            }
        })
        .collect();
    let tables = decls
        .tables
        .names()
        .iter()
        .map(|n| TableDecl {
            name: (*n).to_owned(),
            origin,
            record: decls
                .row_record(ldh_ir::ast::TableId(decls.tables.id(n).unwrap_or(0)))
                .unwrap_or(ldh_ir::ast::RecordId(0)),
            columns: Vec::new(),
            rows: decls.syms.tables[n]
                .names
                .iter()
                .map(|r| TableRow {
                    name: Some((*r).to_owned()),
                    origin,
                    cells: Vec::new(),
                })
                .collect(),
        })
        .collect();
    let callables = decls
        .callables
        .names()
        .iter()
        .map(|n| CallableDecl {
            name: (*n).to_owned(),
            origin,
            kind: CallableKind::Fn,
            params: Vec::new(),
            returns: Type::Unit,
            body: Body::default(),
        })
        .collect();
    Program {
        globals,
        records,
        enums,
        unions,
        protocols,
        kinds,
        tables,
        callables,
        ..Program::default()
    }
}
