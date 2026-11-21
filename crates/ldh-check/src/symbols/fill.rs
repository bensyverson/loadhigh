//! Filling in each declared item's facts (fields, signatures, pools, tables)
//! once every name is declared.

use ldh_syntax::ast::{Item, ItemKind};

use super::{CallableSig, Def, FieldSig, PoolSig, Symbols, TableSig, VariantSig};
use crate::ty::Ty;

impl<'a> Symbols<'a> {
    pub(super) fn fill(&mut self, item: &Item<'a>) {
        let Some(name) = item.name().map(|n| n.text) else {
            return;
        };
        match item.kind {
            ItemKind::Var | ItemKind::Const => {
                let b = item.binding().expect("a binding");
                let ty = self.ty_or_unknown(b.ty());
                self.globals.insert(name, ty);
            }
            ItemKind::Fn | ItemKind::Proc | ItemKind::Task => {
                let c = item.callable().expect("a callable");
                let params = c
                    .params()
                    .filter_map(|p| {
                        Some(FieldSig {
                            name: p.name()?.text,
                            ty: self.ty_or_unknown(p.ty()),
                            marked: p.is_inout(),
                            defaulted: p.default().is_some(),
                        })
                    })
                    .collect();
                let ret = c.ret().map_or(Ty::Unit, |t| self.ty_or_unknown(Some(t)));
                let def = self.def(name).unwrap_or(Def::Proc);
                self.callables
                    .insert(name, CallableSig { def, params, ret });
            }
            ItemKind::Record => {
                let fields = item
                    .record_fields()
                    .filter_map(|p| {
                        Some(FieldSig {
                            name: p.name()?.text,
                            ty: self.ty_or_unknown(p.ty()),
                            marked: false,
                            defaulted: p.default().is_some(),
                        })
                    })
                    .collect();
                self.records.insert(name, fields);
            }
            ItemKind::Event => {
                let payload = item
                    .event_payload()
                    .filter_map(|p| {
                        Some(FieldSig {
                            name: p.name()?.text,
                            ty: self.ty_or_unknown(p.ty()),
                            marked: false,
                            defaulted: false,
                        })
                    })
                    .collect();
                self.events.insert(name, payload);
            }
            ItemKind::Union => {
                let variants = item
                    .variants()
                    .iter()
                    .filter_map(|v| {
                        Some(VariantSig {
                            name: v.name()?.text,
                            fields: v
                                .fields()
                                .filter_map(|p| {
                                    Some(FieldSig {
                                        name: p.name()?.text,
                                        ty: self.ty_or_unknown(p.ty()),
                                        marked: false,
                                        defaulted: p.default().is_some(),
                                    })
                                })
                                .collect(),
                        })
                    })
                    .collect();
                self.unions.insert(name, variants);
            }
            ItemKind::Enum => {
                let members = item.enum_members().iter().map(|n| n.text).collect();
                self.enums.insert(name, members);
            }
            ItemKind::Protocol => {
                let fields = item
                    .proto_fields()
                    .iter()
                    .filter_map(|f| {
                        Some(FieldSig {
                            name: f.name()?.text,
                            ty: self.ty_or_unknown(f.ty()),
                            marked: f.is_let(),
                            defaulted: false,
                        })
                    })
                    .collect();
                self.protocols.insert(name, fields);
            }
            ItemKind::Actor | ItemKind::Scene => {
                let fields: Vec<FieldSig<'a>> = item
                    .fields()
                    .iter()
                    .filter_map(|f| {
                        Some(FieldSig {
                            name: f.name()?.text,
                            ty: self.ty_or_unknown(f.ty()),
                            marked: false,
                            defaulted: f.default().is_some(),
                        })
                    })
                    .collect();
                if item.kind == ItemKind::Scene {
                    self.scenes.insert(name, fields);
                } else {
                    let conforms = item
                        .conforms()
                        .iter()
                        .map(|n| self.imported_type(n.text).unwrap_or(n.text))
                        .collect();
                    let kind = self.kinds.entry(name).or_default();
                    kind.fields = fields;
                    kind.conforms = conforms;
                    kind.sprite = item.actor_sprite().map(|n| n.text);
                }
            }
            ItemKind::Pool => {
                if let Some(kind) = item.item_words().get(2) {
                    let sig = PoolSig {
                        kind: kind.text,
                        capacity: pool_capacity(item),
                        recycle: item.pool_recycles(),
                    };
                    self.pools.insert(name, sig);
                    // A word that is no actor kind makes none: the pool is
                    // refused (elab/pool_kind.rs) and its uses are poison,
                    // never judged against a kind made up of a record or
                    // `u8` (review rv77b F1). An imported name is a kind
                    // only where its module declares an actor of it, not
                    // a std record or protocol, nor a member of a module
                    // ldh-std does not embed (review rv78 F1).
                    let is_kind = match self.defs.get(kind.text) {
                        Some(Def::Kind) => true,
                        Some(Def::Imported) => self
                            .imported_type(kind.text)
                            .is_some_and(|q| self.defs.get(q) == Some(&Def::Kind)),
                        _ => false,
                    };
                    if is_kind {
                        self.kinds.entry(kind.text).or_default().pools.push(name);
                    }
                }
            }
            ItemKind::Sprite => self.fill_sprite(name, item),
            ItemKind::Map => {
                let node = ldh_syntax::ast::Node::new(item.syntax(), item.source_text());
                let double = node
                    .children()
                    .filter(|c| c.kind() == ldh_syntax::NodeKind::MapOpt)
                    .any(|c| c.words().next().is_some_and(|w| w.text == "double"));
                if double {
                    self.double_maps.insert(name);
                }
            }
            // The width word, never the name (review rv107 F2).
            ItemKind::Font => match item.font_width().map(|w| w.text) {
                Some("variable") => {
                    self.variable_fonts.insert(name);
                }
                Some("fixed") => self.fixed_fonts.push(name),
                _ => {}
            },
            ItemKind::Table => {
                if let Some(row) = item.table_type() {
                    let rows = item.table_rows();
                    let names = rows.iter().filter_map(|r| r.0.words().next());
                    let first_unnamed = rows
                        .iter()
                        .position(|r| r.0.words().next().is_none())
                        .and_then(|i| u32::try_from(i).ok());
                    let sig = TableSig {
                        row: row.syntax().text(),
                        rows: u32::try_from(rows.len()).ok(),
                        names: names.map(|w| w.text).collect(),
                        first_unnamed,
                    };
                    self.tables.insert(name, sig);
                }
            }
            _ => {}
        }
    }
}

/// `pool bs: Ball[4]`'s capacity, when written as an integer literal; a
/// named size is [`Symbols::constant_capacity`]'s.
fn pool_capacity(item: &Item<'_>) -> Option<u32> {
    crate::expr::parse_int(pool_size(item)?).and_then(|n| u32::try_from(n).ok())
}

/// The text of `pool bs: Ball[N]`'s size, `N`.
fn pool_size<'s>(item: &Item<'s>) -> Option<&'s str> {
    let size = item
        .syntax()
        .significant_tokens()
        .skip_while(|t| t.kind != ldh_syntax::TokenKind::LBrack)
        .nth(1)?;
    Some(size.text(item.source_text()))
}

impl<'a> Symbols<'a> {
    /// Gives pool `item`, if its capacity is named by a top-level `let`
    /// (`pool ks: K[N]`), that constant's value, as `value` folds it (03 ▸
    /// Pools: "a constant already followed"), so its `ks.Index` types as
    /// one of a pool written with a number does (review rv161).
    pub(super) fn constant_capacity(
        &mut self,
        item: &Item<'a>,
        value: impl Fn(&str) -> Option<i64>,
    ) {
        let Some(sig) = item.name().and_then(|n| self.pools.get_mut(n.text)) else {
            return;
        };
        if sig.capacity.is_none() {
            sig.capacity = pool_size(item)
                .and_then(value)
                .and_then(|n| u32::try_from(n).ok());
        }
    }
}
