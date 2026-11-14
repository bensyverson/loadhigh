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

use ldh_syntax::ast::ItemKind;

use super::super::stmt::Program as Core;
use super::Decls;
use crate::ty::Ty;

/// A field whose type the typed AST cannot say: the gap, at its owner,
/// and the owner's and field's names.
pub(super) struct FieldGap {
    pub gap: super::program_facts::Gap,
    pub owner: String,
    pub field: String,
}

fn hidden() -> Origin {
    Origin::hidden(FileId(0), Span { start: 0, end: 0 }, Hidden::Implied)
}

/// The program's declarations, bodies and defaults empty, and each field
/// whose type the typed AST cannot say. Each event of `ids` is listed, a
/// declared one with its payload and origin (`events`); a value whose
/// written type failed was reported at its declaration, so is no gap.
pub(super) fn skeleton(
    decls: &Decls<'_, '_>,
    core: &Core<'_>,
    events: &HashMap<String, super::events::Declared>,
    ids: &HashMap<String, u32>,
) -> (Program, Vec<FieldGap>) {
    let origins: HashMap<&str, Origin> = core
        .files
        .iter()
        .flatten()
        // `start Level`, `tileprops ts` and `tilepal ts` name a declaration
        // and declare none: the declaration's origin is its own item's. A
        // `test` and the `game` manifest are named in namespaces of their
        // own, so neither is the declaration a scene or kind of its name is.
        .filter(|i| {
            !matches!(
                i.kind,
                ItemKind::Start
                    | ItemKind::Tileprops
                    | ItemKind::Tilepal
                    | ItemKind::Test
                    | ItemKind::Game
            )
        })
        .filter_map(|i| Some((i.name?.text, i.origin)))
        .collect();
    let at = |n: &str| origins.get(n).copied().unwrap_or_else(hidden);
    let gaps = std::cell::RefCell::new(Vec::new());
    let untyped = |owner: &str, f: &str| {
        let what = format!("a field with no type: {f} of {owner}");
        gaps.borrow_mut().push(FieldGap {
            gap: (at(owner), what),
            owner: owner.to_owned(),
            field: f.to_owned(),
        });
        Type::Unit
    };
    let typed = |owner: &str, f: &str, t: &Ty| decls.ty(t).unwrap_or_else(|| untyped(owner, f));
    // A field starts at its owner's origin, never at a top-level item that
    // shares its name (review rv52 F1); program.rs gives a declared field
    // its own.
    let field = |owner: &str, name: &str, ty: Type| FieldDecl {
        name: name.to_owned(),
        origin: at(owner),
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
                field(owner, n, ty)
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
        .chain(decls.part_enum_decls(|n| at(n)))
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
                        .map(|f| field(n, f.name, typed(n, f.name, &f.ty)))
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
                .map(|f| field(n, f.name, typed(n, f.name, &f.ty)))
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
                .map(|f| field(n, f.name, typed(n, f.name, &f.ty)))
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
            members: decls
                .members
                .get(n)
                .map_or_else(Vec::new, |m| m.iter().map(|s| (*s).to_owned()).collect()),
            anims: super::stmt_forms::anim_names(decls.syms, n)
                .iter()
                .map(|a| (*a).to_owned())
                .collect(),
            parts: decls.part_decls(n),
            data: Default::default(),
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
            let p = decls.syms.pools.get(n)?;
            Some(PoolDecl {
                name: (*n).to_owned(),
                origin: at(n),
                kind: ldh_ir::ast::KindId(decls.kinds.id(p.kind)?),
                capacity: p.capacity.and_then(|c| u16::try_from(c).ok()).unwrap_or(0),
                recycle: false,
            })
        })
        .collect();
    // A value whose written type is no type is a gap at its declaration, as
    // a record's field is (review rv80 F2); one naming nothing is also the
    // walk's D-UNKNOWN-NAME, and a gap shows only where no error does.
    let payload = |name: &str, d: &super::events::Declared| -> Vec<Type> {
        let values = decls.syms.events.get(name);
        let untyped = |i: usize| {
            let v = values.and_then(|v| v.get(i)).map_or("?", |f| f.name);
            gaps.borrow_mut().push(FieldGap {
                gap: (
                    d.origin,
                    format!("a value with no type: {v} of event {name}"),
                ),
                owner: format!("event {name}"),
                field: v.to_owned(),
            });
            Type::Unit
        };
        let typed = |(i, t): (usize, &Option<Type>)| t.clone().unwrap_or_else(|| untyped(i));
        d.payload.iter().enumerate().map(typed).collect()
    };
    let events = super::events::event_list(events, ids)
        .into_iter()
        .map(|(name, d)| EventDecl {
            origin: d.map_or_else(hidden, |d| d.origin),
            payload: d.map_or_else(Vec::new, |d| payload(&name, d)),
            name,
        })
        .collect();
    // In id order, so a `Builtin::Rand`'s stream indexes them.
    let rngs = decls.rngs.names();
    let prog = Program {
        enums,
        unions,
        records,
        protocols,
        kinds,
        scenes,
        globals,
        rngs: rngs
            .iter()
            .map(|&n| RngDecl {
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

/// Field `name` of `t`'s type (a root `Actor` field's as 03 types it,
/// fields.rs ▸ root_field), or `u8` for a spriteless kind's or a
/// protocol's `frame` and `anim`, which have none: reading them is refused
/// (rulings ▸ Sixty-first round 2), so it is a placeholder nothing reads.
fn root_type(decls: &Decls<'_, '_>, t: &Type, name: &str) -> Option<Type> {
    if let Some(ty) = decls.field(t, name).and_then(|f| f.ty) {
        return Some(ty);
    }
    matches!(name, "frame" | "anim").then_some(Type::U8)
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
                // Any name but those three is an event's, whatever its case
                // (02 ▸ Contextual keywords: `on boom` names the event
                // `boom`).
                if let ["on", e, ..] = words.as_slice()
                    && !matches!(*e, "press" | "release" | "hit")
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
