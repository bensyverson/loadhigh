//! The declarations' facts (design part 12 ▸ The typed AST 7): each list of
//! `ldh_ir::ast::Program` in its id order (decls.rs: names sorted), with
//! the types the symbols give, each kind's fields with the root `Actor`
//! fields it does not declare, its size, sprite and conformances, pool
//! capacities and asset handles. Bodies, defaults, a table's columns and
//! rows, a raster's bands and a scene's settings are program.rs's;
//! `start`, seeds, hitboxes and the other facts read from the CST are
//! program_facts.rs's. A field whose type the typed AST cannot say is a
//! gap, which the elaborator records as a defect (review rv47 S2), never a
//! silent `()` or `u8`.

use std::collections::HashMap;

use ldh_ir::ast::{
    AssetDecl, Body, CallableDecl, CallableKind, Conformance, EnumDecl, EventDecl, FieldDecl,
    FieldIx, FileId, GlobalDecl, Hidden, KindDecl, KindField, Mutability, Origin, PoolDecl,
    Program, ProtocolDecl, RecordDecl, RngDecl, RootField, SceneDecl, Size, Span, TableDecl, Type,
    UnionDecl, VariantDecl,
};
use ldh_syntax::Parse;
use ldh_syntax::ast::Node;

use super::super::stmt::Program as Core;
use super::Decls;
use crate::symbols::Def;
use crate::ty::Ty;

fn hidden() -> Origin {
    Origin::hidden(FileId(0), Span { start: 0, end: 0 }, Hidden::Implied)
}

/// The line of the first `emit` of each event, which D-EMIT-MISMATCH names
/// as the one that fixed its payload.
pub(super) fn event_lines(files: &[Parse]) -> HashMap<String, u32> {
    let mut out = HashMap::new();
    for f in files {
        let mut stack = vec![Node::new(f.root(), f.source())];
        let mut found = Vec::new();
        while let Some(n) = stack.pop() {
            if n.kind() == ldh_syntax::NodeKind::EmitStmt
                && let Some(w) = n.words().nth(1)
            {
                found.push((n.range().0, w.text.to_owned()));
            }
            stack.extend(n.children());
        }
        found.sort();
        for (start, name) in found {
            let line = f.span(start, start).line;
            out.entry(name).or_insert(line);
        }
    }
    out
}

/// The program's declarations, bodies and defaults empty, and each field
/// whose type the typed AST cannot say.
pub(super) fn skeleton(
    decls: &Decls<'_, '_>,
    core: &Core<'_>,
    events: &HashMap<String, Vec<Option<Type>>>,
) -> (Program, Vec<super::program_facts::Gap>) {
    let origins: HashMap<&str, Origin> = core
        .files
        .iter()
        .flatten()
        .filter_map(|i| Some((i.name?.text, i.origin)))
        .collect();
    let at = |n: &str| origins.get(n).copied().unwrap_or_else(hidden);
    let gaps = std::cell::RefCell::new(Vec::new());
    let untyped = |owner: &str, f: &str| {
        let what = format!("a field with no type: {f} of {owner}");
        gaps.borrow_mut().push((at(owner), what));
        Type::Unit
    };
    let typed = |owner: &str, f: &str, t: &Ty| decls.ty(t).unwrap_or_else(|| untyped(owner, f));
    let field = |name: &str, ty: Type| FieldDecl {
        name: name.to_owned(),
        origin: at(name),
        ty,
        default: None,
    };
    let fields_of = |owner: &str, t: &Type| -> Vec<FieldDecl> {
        decls
            .field_names(t)
            .unwrap_or_default()
            .iter()
            .map(|n| {
                let ty = root_type(decls, t, n).unwrap_or_else(|| untyped(owner, n));
                field(n, ty)
            })
            .collect()
    };
    let enums = decls
        .enums
        .names()
        .iter()
        .map(|n| EnumDecl {
            name: (*n).to_owned(),
            origin: at(n),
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
            origin: at(n),
            variants: decls.syms.unions[n]
                .iter()
                .map(|v| VariantDecl {
                    name: v.name.to_owned(),
                    origin: at(n),
                    fields: v
                        .fields
                        .iter()
                        .map(|f| field(f.name, typed(n, f.name, &f.ty)))
                        .collect(),
                })
                .collect(),
        })
        .collect();
    let records = decls
        .records
        .names()
        .iter()
        .map(|n| RecordDecl {
            name: (*n).to_owned(),
            origin: at(n),
            fields: decls.syms.records[n]
                .iter()
                .map(|f| field(f.name, typed(n, f.name, &f.ty)))
                .collect(),
        })
        .collect();
    let protocols = (0..decls.protocols.names().len() as u32)
        .map(|i| ProtocolDecl {
            name: decls.protocols.name(i).to_owned(),
            origin: at(decls.protocols.name(i)),
            fields: fields_of(
                decls.protocols.name(i),
                &Type::Protocol(ldh_ir::ast::ProtocolId(i)),
            ),
        })
        .collect();
    let kinds = (0..decls.kinds.names().len() as u32)
        .map(|i| kind(decls, i, at(decls.kinds.name(i)), &fields_of))
        .collect();
    let scenes = decls
        .scenes
        .names()
        .iter()
        .map(|n| SceneDecl {
            name: (*n).to_owned(),
            origin: at(n),
            allow_tear: false,
            settings: Vec::new(),
            fields: decls.syms.scenes[n]
                .iter()
                .map(|f| field(f.name, typed(n, f.name, &f.ty)))
                .collect(),
            handlers: Vec::new(),
            script: Body::default(),
        })
        .collect();
    let globals = decls
        .globals
        .names()
        .iter()
        .map(|n| GlobalDecl {
            name: (*n).to_owned(),
            origin: at(n),
            ty: decls.global(n).map_or(Type::Unit, |(_, t)| t),
            mutability: Mutability::Let,
            value: None,
            saved: false,
        })
        .collect();
    let tables = decls
        .tables
        .names()
        .iter()
        .map(|n| table(decls, n, at(n)))
        .collect();
    let assets = decls
        .assets
        .names()
        .iter()
        .map(|n| AssetDecl {
            name: (*n).to_owned(),
            origin: at(n),
            kind: decls
                .asset(n)
                .map_or(ldh_ir::ast::AssetKind::Sprite, |(_, k)| k),
            path: None,
            frames: 0,
            anims: super::stmt_forms::anim_names(decls.syms, n)
                .iter()
                .map(|a| (*a).to_owned())
                .collect(),
        })
        .collect();
    let callables = decls
        .callables
        .names()
        .iter()
        .map(|n| CallableDecl {
            name: (*n).to_owned(),
            origin: at(n),
            kind: CallableKind::Fn,
            params: Vec::new(),
            returns: Type::Unit,
            body: Body::default(),
        })
        .collect();
    let pools = decls
        .pools
        .names()
        .iter()
        .filter_map(|n| {
            let (k, cap) = decls.syms.pools.get(n)?;
            Some(PoolDecl {
                name: (*n).to_owned(),
                origin: at(n),
                kind: ldh_ir::ast::KindId(decls.kinds.id(k)?),
                capacity: cap.and_then(|c| u16::try_from(c).ok()).unwrap_or(0),
                recycle: false,
            })
        })
        .collect();
    let mut event_names: Vec<&String> = events.keys().collect();
    event_names.sort();
    let events = event_names
        .into_iter()
        .map(|n| EventDecl {
            name: n.clone(),
            origin: hidden(),
            payload: events[n]
                .iter()
                .map(|t| t.clone().unwrap_or_else(|| untyped(n, "its payload")))
                .collect(),
        })
        .collect();
    let mut rngs: Vec<&str> = decls
        .syms
        .defs
        .iter()
        .filter(|(_, d)| **d == Def::Rng)
        .map(|(n, _)| *n)
        .collect();
    rngs.sort_unstable();
    let prog = Program {
        enums,
        unions,
        records,
        protocols,
        kinds,
        scenes,
        globals,
        rngs: rngs
            .into_iter()
            .map(|n| RngDecl {
                name: n.to_owned(),
                origin: at(n),
                seed: None,
            })
            .collect(),
        tables,
        assets,
        callables,
        pools,
        events,
        rasters: super::tables::rasters(core),
        ..Program::default()
    };
    (prog, gaps.into_inner())
}

/// Field `name` of `t`'s type, a root `Actor` field 03 does not type given
/// the type its sprite implies (`frame` a `Frame` of it, `anim` an optional
/// `Anim` of it; `pal` a palette handle), or `u8` with no sprite, where 03
/// is open (part 12 ▸ What this retires; rulings ▸ Sixty-first round 2
/// makes reading them there an error).
fn root_type(decls: &Decls<'_, '_>, t: &Type, name: &str) -> Option<Type> {
    if let Some(ty) = decls.field(t, name).and_then(|f| f.ty) {
        return Some(ty);
    }
    let sprite = match t {
        Type::Kind(k) => decls
            .syms
            .kinds
            .get(decls.kinds.name(k.0))
            .and_then(|s| s.sprite)
            .and_then(|s| decls.asset(s))
            .map(|(a, _)| a),
        _ => None,
    };
    match (name, sprite) {
        ("frame", Some(a)) => Some(Type::Frame(a)),
        ("anim", Some(a)) => Some(Type::Optional(Box::new(Type::Anim(a)))),
        ("pal", _) => Some(Type::Asset(ldh_ir::ast::AssetKind::Palette)),
        // A spriteless kind's `frame` and `anim`, which reading refuses
        // (rulings ▸ Sixty-first round 2): a placeholder nothing reads.
        ("frame" | "anim", None) => Some(Type::U8),
        _ => None,
    }
}

fn kind(
    decls: &Decls<'_, '_>,
    i: u32,
    origin: Origin,
    fields_of: &dyn Fn(&str, &Type) -> Vec<FieldDecl>,
) -> KindDecl {
    let k = ldh_ir::ast::KindId(i);
    let name = decls.kinds.name(i);
    let sig = decls.syms.kinds.get(name);
    let own: Vec<&str> = sig
        .map(|s| s.fields.iter().map(|f| f.name).collect())
        .unwrap_or_default();
    let fields = fields_of(name, &Type::Kind(k))
        .into_iter()
        .map(|decl| {
            let root = RootField::ALL
                .iter()
                .copied()
                .find(|r| r.name() == decl.name && !own.contains(&decl.name.as_str()));
            let decl = match root {
                Some(_) => FieldDecl {
                    origin: hidden(),
                    ..decl
                },
                None => decl,
            };
            KindField { decl, root }
        })
        .collect::<Vec<_>>();
    let conforms = sig
        .map(|s| {
            s.conforms
                .iter()
                .filter_map(|p| {
                    let pid = decls.protocols.id(p)?;
                    let pf = decls.field_names(&Type::Protocol(ldh_ir::ast::ProtocolId(pid)))?;
                    let ixs = pf
                        .iter()
                        .filter_map(|f| fields.iter().position(|kf| kf.decl.name == *f))
                        .map(|i| FieldIx(i as u32))
                        .collect();
                    Some(Conformance {
                        protocol: ldh_ir::ast::ProtocolId(pid),
                        fields: ixs,
                    })
                })
                .collect()
        })
        .unwrap_or_default();
    KindDecl {
        name: name.to_owned(),
        origin,
        size: Size {
            width: 8,
            height: 8,
        },
        hitbox: None,
        sprite: sig
            .and_then(|s| s.sprite)
            .and_then(|s| decls.asset(s))
            .map(|(a, _)| a),
        fields,
        conforms,
        handlers: Vec::new(),
        script: Body::default(),
    }
}

fn table(decls: &Decls<'_, '_>, name: &str, origin: Origin) -> TableDecl {
    let id = ldh_ir::ast::TableId(decls.tables.id(name).unwrap_or(0));
    TableDecl {
        name: name.to_owned(),
        origin,
        record: decls.row_record(id).unwrap_or(ldh_ir::ast::RecordId(0)),
        columns: Vec::new(),
        rows: Vec::new(),
    }
}

/// The events the program's handlers name (`on E(…)`), which may have no
/// `emit`.
pub(super) fn handler_events(core: &super::super::stmt::Program<'_>) -> Vec<String> {
    let mut out = Vec::new();
    for item in core.files.iter().flatten() {
        if let super::super::stmt::ItemBody::Owner { handlers, .. } = &item.body {
            for h in handlers {
                let Some(t) = h.trigger else { continue };
                let words: Vec<&str> = t.words().map(|w| w.text).collect();
                if let ["on", e, ..] = words.as_slice()
                    && !matches!(*e, "press" | "release" | "hit")
                    && e.chars().next().is_some_and(char::is_uppercase)
                {
                    out.push((*e).to_owned());
                }
            }
        }
    }
    out
}

/// An actor's size, `16x16` in its header; 8x8 where none is written.
pub(super) fn size_of(header: &str) -> ldh_ir::ast::Size {
    let header = header.split('{').next().unwrap_or("");
    for w in header.split_whitespace() {
        if let Some((a, b)) = w.split_once('x')
            && let (Ok(width), Ok(height)) = (a.parse(), b.parse())
        {
            return ldh_ir::ast::Size { width, height };
        }
    }
    ldh_ir::ast::Size {
        width: 8,
        height: 8,
    }
}

/// A test's description: its first string, unquoted.
pub(super) fn description(text: &str) -> String {
    let Some(open) = text.find('"') else {
        return String::new();
    };
    let rest = &text[open + 1..];
    rest.find('"')
        .map_or(String::new(), |close| rest[..close].to_owned())
}
