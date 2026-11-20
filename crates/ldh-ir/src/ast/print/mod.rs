//! A readable printer for golden tests: source-like, with every resolution
//! and every type decision the tree holds made visible (a binary node's
//! row, a conversion's target, `%n` for a hidden local, `@f` for an owner's
//! field, `default(f.p)` for a default's reference). An id with no
//! declaration behind it prints as `?n` rather than panicking, so a golden
//! diff shows a bad tree instead of aborting.

mod asset;
mod decl;
mod expr;
mod stmt;
mod words;

use super::decl::{Owner, Program};
use super::expr::{Expr, Name};
use super::place::Place;
use super::stmt::{Block, Local, Pattern};
use super::ty::{
    AnimIx, CallableId, FieldIx, IndexOf, LocalSlot, MemberIx, PoolId, Type, VariantIx,
};

/// What names resolve against while printing a body.
#[derive(Clone, Copy, Debug, Default)]
pub struct Scope<'a> {
    pub owner: Option<Owner>,
    pub callable: Option<CallableId>,
    pub locals: &'a [Local],
}

/// Prints a program, or a part of one in a scope.
#[derive(Clone, Copy)]
pub struct Printer<'a> {
    program: &'a Program,
    scope: Scope<'a>,
    origins: bool,
}

const DIR_MEMBERS: [&str; 4] = ["up", "down", "left", "right"];

/// The name at `i` of `list`, or `?i` when there is none.
fn nth<T>(list: &[T], i: usize, name: impl Fn(&T) -> &str) -> String {
    list.get(i)
        .map_or_else(|| format!("?{i}"), |t| name(t).to_owned())
}

impl<'a> Printer<'a> {
    pub fn new(program: &'a Program) -> Self {
        Printer {
            program,
            scope: Scope::default(),
            origins: false,
        }
    }

    /// Ends each statement's and declaration's first line with its origin.
    pub fn with_origins(self) -> Self {
        Printer {
            origins: true,
            ..self
        }
    }

    pub fn in_scope(self, scope: Scope<'a>) -> Self {
        Printer { scope, ..self }
    }

    pub fn program(&self) -> String {
        let mut out = String::new();
        self.write_program(&mut out);
        out
    }

    pub fn ty(&self, ty: &Type) -> String {
        let p = self.program;
        match ty {
            Type::Error => "<error>".into(),
            Type::Unit => "()".into(),
            Type::Scalar(s) => s.name().into(),
            Type::V2 => "v2".into(),
            Type::Vel2 => "vel2".into(),
            Type::Text => "text".into(),
            Type::Dir => "Dir".into(),
            Type::Choice => "Choice".into(),
            Type::TileProps => "TileProps".into(),
            Type::Asset(k) => k.word().into(),
            Type::Enum(id) => nth(&p.enums, id.index(), |d| &d.name),
            Type::Union(id) => nth(&p.unions, id.index(), |d| &d.name),
            Type::Record(id) => nth(&p.records, id.index(), |d| &d.name),
            Type::Kind(id) => nth(&p.kinds, id.index(), |d| &d.name),
            Type::Protocol(id) => nth(&p.protocols, id.index(), |d| &d.name),
            Type::Optional(t) => format!("{}?", self.ty(t)),
            Type::Array(..) => {
                // The element, then each length outermost first, as an
                // annotation writes it (`u8[2][90]`).
                let mut lengths = String::new();
                let mut element = ty;
                while let Type::Array(t, n) = element {
                    lengths.push_str(&format!("[{n}]"));
                    element = t;
                }
                format!("{}{lengths}", self.ty(element))
            }
            Type::Ring(t, n) => format!("ring<{}, {n}>", self.ty(t)),
            Type::Pool(k) => format!("pool {}", self.ty(&Type::Kind(*k))),
            Type::ProtocolPool(p) => format!("pool {}", self.ty(&Type::Protocol(*p))),
            Type::Tile(a) => format!("{}.Tile", self.asset(a.index())),
            Type::Map(a) => format!("{}.Map", self.asset(a.index())),
            Type::Index(of, _) => {
                let owner = match of {
                    IndexOf::Global(g) => nth(&p.globals, g.index(), |d| &d.name),
                    IndexOf::Table(t) => nth(&p.tables, t.index(), |d| &d.name),
                    IndexOf::Pool(q) => nth(&p.pools, q.index(), |d| &d.name),
                };
                format!("{owner}.Index")
            }
            Type::Row(t, _) => format!("{}.Row", nth(&p.tables, t.index(), |d| &d.name)),
            Type::Frame(a) => format!("frame of {}", self.asset(a.index())),
            Type::Anim(a) => format!("animation of {}", self.asset(a.index())),
        }
    }

    pub fn expr(&self, e: &Expr) -> String {
        self.write_expr(e)
    }

    pub fn place(&self, p: &Place) -> String {
        self.write_place(p)
    }

    pub fn pattern(&self, p: &Pattern) -> String {
        self.write_pattern(p)
    }

    pub fn block(&self, b: &Block) -> String {
        let mut out = String::new();
        self.write_block(&mut out, b, 0);
        out
    }

    fn scoped(&self, scope: Scope<'a>) -> Printer<'a> {
        Printer { scope, ..*self }
    }

    fn asset(&self, i: usize) -> String {
        nth(&self.program.assets, i, |d| &d.name)
    }

    fn pool(&self, q: PoolId) -> String {
        nth(&self.program.pools, q.index(), |d| &d.name)
    }

    fn local(&self, slot: LocalSlot) -> String {
        match self.scope.locals.get(slot.index()) {
            Some(Local {
                name: Some(name), ..
            }) => name.clone(),
            _ => format!("%{}", slot.0),
        }
    }

    fn name(&self, n: &Name) -> String {
        let p = self.program;
        match n {
            Name::Local(slot) => self.local(*slot),
            Name::Param(ix) => match self.scope.callable {
                Some(c) => p.callables.get(c.index()).map_or_else(
                    || format!("?{}", ix.0),
                    |d| nth(&d.params, ix.index(), |q| &q.name),
                ),
                None => format!("?{}", ix.0),
            },
            Name::OwnerField(ix) => format!("@{}", self.owner_field(*ix)),
            Name::SelfActor => "self".into(),
            Name::Single(k) => self.ty(&Type::Kind(*k)),
            Name::SceneField(s, ix) => match p.scenes.get(s.index()) {
                Some(d) => format!("{}.{}", d.name, nth(&d.fields, ix.index(), |f| &f.name)),
                None => format!("?{}.?{}", s.0, ix.0),
            },
            Name::Global(g) => nth(&p.globals, g.index(), |d| &d.name),
            Name::Register(r) => format!(
                "{}.{}",
                ldh_std::Module::Reg.name(),
                nth(&ldh_std::reg::REGISTERS, r.index(), |d| d.name)
            ),
            Name::Table(t) => nth(&p.tables, t.index(), |d| &d.name),
            Name::Asset(a) => self.asset(a.index()),
            Name::Part { sprite, part } => {
                let parts = p.assets.get(sprite.index()).map(|d| &d.parts);
                let part = parts.map_or_else(
                    || format!("?{part}"),
                    |ps| nth(ps, usize::from(*part), |q| &q.name),
                );
                format!("{}.{part}", self.asset(sprite.index()))
            }
            Name::Pending(a) => format!("{}.pending", self.asset(a.index())),
            Name::Pool(q) => self.pool(*q),
            Name::Protocol(q) => self.ty(&Type::Protocol(*q)),
            Name::Builtin(b) => b.word().into(),
        }
    }

    fn owner_field(&self, ix: FieldIx) -> String {
        let p = self.program;
        match self.scope.owner {
            Some(Owner::Kind(k)) => self.field(&Type::Kind(k), ix),
            Some(Owner::Scene(s)) => p.scenes.get(s.index()).map_or_else(
                || format!("?{}", ix.0),
                |d| nth(&d.fields, ix.index(), |f| &f.name),
            ),
            None => format!("?{}", ix.0),
        }
    }

    /// The name of field `ix` of a value of type `receiver`.
    fn field(&self, receiver: &Type, ix: FieldIx) -> String {
        let p = self.program;
        let i = ix.index();
        let missing = || format!("?{i}");
        match receiver {
            Type::Record(r) => p
                .records
                .get(r.index())
                .map_or_else(missing, |d| nth(&d.fields, i, |f| &f.name)),
            Type::Kind(k) => p
                .kinds
                .get(k.index())
                .map_or_else(missing, |d| nth(&d.fields, i, |f| &f.decl.name)),
            Type::Protocol(q) => p
                .protocols
                .get(q.index())
                .map_or_else(missing, |d| nth(&d.fields, i, |f| &f.name)),
            Type::V2 | Type::Vel2 => nth(&["x", "y"], i, |s| s),
            Type::TileProps => nth(&p.tile_props, i, |s| s),
            Type::Row(t, _) => p
                .tables
                .get(t.index())
                .map_or_else(missing, |d| self.field(&Type::Record(d.record), ix)),
            Type::Optional(t) => self.field(t, ix),
            _ => missing(),
        }
    }

    fn member(&self, of: &Type, ix: MemberIx) -> String {
        let i = ix.index();
        match of {
            Type::Dir => nth(&DIR_MEMBERS, i, |s| s),
            Type::Enum(e) => self
                .program
                .enums
                .get(e.index())
                .map_or_else(|| format!("?{i}"), |d| nth(&d.members, i, |m| m)),
            _ => format!("?{i}"),
        }
    }

    /// A variant's name and its payload's field names.
    fn variant(&self, of: &Type, ix: VariantIx) -> (String, Vec<String>) {
        let i = ix.index();
        match of {
            Type::Choice => match i {
                0 => ("Pick".into(), vec!["index".into()]),
                1 => ("Back".into(), Vec::new()),
                _ => (format!("?{i}"), Vec::new()),
            },
            Type::Union(u) => match self
                .program
                .unions
                .get(u.index())
                .and_then(|d| d.variants.get(i))
            {
                Some(v) => (
                    v.name.clone(),
                    v.fields.iter().map(|f| f.name.clone()).collect(),
                ),
                None => (format!("?{i}"), Vec::new()),
            },
            _ => (format!("?{i}"), Vec::new()),
        }
    }

    /// An animation of the enclosing actor's sprite.
    fn anim(&self, ix: AnimIx) -> String {
        let p = self.program;
        let sprite = match self.scope.owner {
            Some(Owner::Kind(k)) => p.kinds.get(k.index()).and_then(|d| d.sprite),
            _ => None,
        };
        sprite
            .and_then(|a| p.assets.get(a.index()))
            .and_then(|a| a.anims.get(ix.index()))
            .map_or_else(|| format!("?{}", ix.0), Clone::clone)
    }
}
