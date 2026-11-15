//! Runtime values and the storage types places hold (04 ▸ 6 for the
//! numbers, which ldh-tables computes; 03 for the composite types).
//!
//! Every value has its type: the typed AST gives every expression a
//! concrete type and every conversion a node (design part 12 ▸ The typed
//! AST 1 and 2), so a store never converts, and a value of another type
//! than its place stops the run as a checker defect rather than wrap.

use ldh_tables::{Scalar, Value};

use crate::error::{Fault, R, Unsupported};

/// A live actor's identity: its walk group, its slot there and the slot's
/// generation when the reference was made (04 ▸ 3; 06 ▸ Trace).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ActorRef {
    pub group: usize,
    pub slot: usize,
    /// Every reuse counted, unwrapped (memory.rs ▸ Group).
    pub generation: u32,
}

/// A value as evaluation produces it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Val {
    /// A number, `bool`, enum member (its index, a `u8`), `Dir` (its tag)
    /// or typed index (its integer).
    Num(Value),
    /// A `v2` (components `px`) or `vel2` (components `fx`).
    Vec2(Value, Value),
    /// An actor reference; None is `none`.
    Actor(Option<ActorRef>),
    Array(Vec<Val>),
    /// A record, its fields in declaration order (03 ▸ Records).
    Record(Vec<Val>),
    /// An `inout` parameter: the caller's place it aliases.
    Ref(Box<crate::place::PlaceRef>),
    /// A pool passed to a pool parameter (03 ▸ Pool parameters), by its
    /// walk group: never stored, since a pool is a parameter's type only.
    Pool(usize),
    /// An asset handle (03 ▸ Asset handles): a map passed to `props_at`, a
    /// scene's map.
    Asset(ldh_ir::ast::AssetId),
    /// What a proc without a result gives.
    Unit,
    /// A union's value, its variant's index and its payload in field
    /// order: a declared union's (03 ▸ Unions), or the built-in `Choice`'s,
    /// the result of a `menu` or `dialog` (04 §9).
    Variant(u32, Vec<Val>),
}

/// The type a place stores, from the typed AST's type of its declaration.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Storage {
    Scalar(Scalar),
    /// `v2` (`px` components) or `vel2` (`fx` components).
    Vec2(Scalar),
    Actor,
    Array(Box<Storage>, usize),
    /// A record, each field's storage in declaration order.
    Record(ldh_ir::ast::RecordId, Vec<Storage>),
    /// An asset handle; its zero is the first asset, which no program reads
    /// before writing (a handle place always has an initializer).
    Asset,
    /// A declared union, each variant's payload storages in field order.
    Union(ldh_ir::ast::UnionId, Vec<Vec<Storage>>),
}

/// A record or union whose storage is being built, so one that holds
/// itself is found rather than built without end.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Nominal {
    Record(ldh_ir::ast::RecordId),
    Union(ldh_ir::ast::UnionId),
}

/// What a place of a type that holds itself stops with: it has no size,
/// which the checker refuses (D-TYPE-HOLDS-ITSELF); this stop guards a
/// hand-edited tree.
pub const HOLDS_ITSELF: &str =
    "a record or union that holds itself, which has no size (a checker defect)";

impl Storage {
    /// The storage of a declaration of typed AST type `ty` (part 12 ▸ The
    /// typed AST 7); `at` names it for the error when the type is one this
    /// interpreter cannot store yet.
    pub fn of_type(
        ty: &ldh_ir::ast::Type,
        program: &ldh_ir::ast::Program,
        at: &str,
    ) -> Result<Storage, Unsupported> {
        Storage::within(ty, program, at, &mut Vec::new())
    }

    /// [`Storage::of_type`] inside the records and unions `open` names,
    /// whose storages are being built.
    fn within(
        ty: &ldh_ir::ast::Type,
        program: &ldh_ir::ast::Program,
        at: &str,
        open: &mut Vec<Nominal>,
    ) -> Result<Storage, Unsupported> {
        use ldh_ir::ast::Type as T;
        if let Some(s) = crate::forms::scalar(ty) {
            return Ok(Storage::Scalar(s));
        }
        Ok(match ty {
            T::V2 => Storage::Vec2(Scalar::Px),
            T::Vel2 => Storage::Vec2(Scalar::Fx),
            T::Kind(_) | T::Protocol(_) => Storage::Actor,
            T::Optional(inner) if matches!(**inner, T::Kind(_) | T::Protocol(_)) => Storage::Actor,
            // An actor's `anim`: 0 for none, else its animation's index + 1
            // (forms.rs ▸ anim_value).
            T::Optional(inner) if matches!(**inner, T::Anim(_)) => Storage::Scalar(Scalar::U8),
            T::Asset(_) | T::Map(_) => Storage::Asset,
            T::Array(elem, n) => Storage::Array(
                Box::new(Storage::within(elem, program, at, open)?),
                *n as usize,
            ),
            T::Record(id) => {
                let decl = &program.records[id.index()];
                let fields = Storage::nominal(Nominal::Record(*id), open, at, |open| {
                    decl.fields
                        .iter()
                        .map(|f| Storage::within(&f.ty, program, at, open))
                        .collect()
                })?;
                Storage::Record(*id, fields)
            }
            T::Union(id) => {
                let decl = &program.unions[id.index()];
                if decl.variants.is_empty() {
                    return Err(Unsupported::new(MISTYPED, at));
                }
                let variants = Storage::nominal(Nominal::Union(*id), open, at, |open| {
                    decl.variants
                        .iter()
                        .map(|v| {
                            v.fields
                                .iter()
                                .map(|f| Storage::within(&f.ty, program, at, open))
                                .collect()
                        })
                        .collect()
                })?;
                Storage::Union(*id, variants)
            }
            // forms::scalar answers these first.
            T::Scalar(_) | T::Enum(_) | T::Dir | T::Index(..) | T::Row(..) => {
                return Err(Unsupported::new(MISTYPED, at));
            }
            T::Error
            | T::Unit
            | T::Text
            | T::Choice
            | T::TileProps
            | T::Optional(_)
            | T::Ring(..)
            | T::Pool(_)
            | T::ProtocolPool(_)
            | T::Tile(_)
            | T::Frame(_)
            | T::Anim(_) => {
                return Err(Unsupported::new("a store of this type", at));
            }
        })
    }

    /// `build` run with `n` open, or the [`HOLDS_ITSELF`] stop when `n` is
    /// open already.
    fn nominal<T>(
        n: Nominal,
        open: &mut Vec<Nominal>,
        at: &str,
        build: impl FnOnce(&mut Vec<Nominal>) -> Result<T, Unsupported>,
    ) -> Result<T, Unsupported> {
        if open.contains(&n) {
            return Err(Unsupported::new(HOLDS_ITSELF, at));
        }
        open.push(n);
        let out = build(open);
        open.pop();
        out
    }

    /// Every leaf zero, a union at its first variant: a place's start when
    /// no default reaches it (a place with no initializer starts at its
    /// type's defaults, start.rs), and what a field below a default that
    /// killed its new owner keeps (lifecycle.rs ▸ start_fields).
    pub fn zero(&self) -> Val {
        match self {
            Storage::Scalar(s) => Val::Num(Value::new(0, *s)),
            Storage::Vec2(s) => Val::Vec2(Value::new(0, *s), Value::new(0, *s)),
            Storage::Actor => Val::Actor(None),
            Storage::Array(elem, n) => Val::Array(vec![elem.zero(); *n]),
            Storage::Record(_, fields) => Val::Record(fields.iter().map(Storage::zero).collect()),
            Storage::Asset => Val::Asset(ldh_ir::ast::AssetId(0)),
            Storage::Union(_, variants) => {
                Val::Variant(0, variants[0].iter().map(Storage::zero).collect())
            }
        }
    }

    /// Whether `v` is a value of this storage's type.
    fn holds(&self, v: &Val) -> bool {
        match (self, v) {
            (Storage::Scalar(s), Val::Num(n)) => n.ty() == *s,
            (Storage::Vec2(s), Val::Vec2(x, y)) => x.ty() == *s && y.ty() == *s,
            (Storage::Actor, Val::Actor(_)) | (Storage::Asset, Val::Asset(_)) => true,
            (Storage::Array(elem, n), Val::Array(items)) => {
                items.len() == *n && items.iter().all(|i| elem.holds(i))
            }
            (Storage::Record(_, fields), Val::Record(vals)) => {
                fields.len() == vals.len() && fields.iter().zip(vals).all(|(f, v)| f.holds(v))
            }
            (Storage::Union(_, variants), Val::Variant(v, payload)) => {
                variants.get(*v as usize).is_some_and(|fields| {
                    fields.len() == payload.len()
                        && fields.iter().zip(payload).all(|(f, x)| f.holds(x))
                })
            }
            _ => false,
        }
    }
}

/// What a store of a value of another type than its place stops with: the
/// typed AST converts every value before it meets its place, so only a
/// checker defect gets here, and converting would run a value no source
/// wrote (project/gotchas.md: stores once relied on a silent wrap).
pub const MISTYPED: &str =
    "a value of another type than its place, which the typed AST never holds (a checker defect)";

/// `v` stored in a place of storage `s`: unchanged, since it is already of
/// the place's type, or the [`MISTYPED`] stop.
pub fn store_as(v: Val, s: &Storage, at: &str) -> R<Val> {
    if s.holds(&v) {
        Ok(v)
    } else {
        Err(Unsupported::new(MISTYPED, at).into())
    }
}

/// `v` stored where `old` is: unchanged when both are of one type, or the
/// [`MISTYPED`] stop. The place's value is read only to check, never to
/// choose a conversion.
pub fn store_like(v: Val, old: &Val, at: &str) -> R<Val> {
    if same_type(&v, old) {
        Ok(v)
    } else {
        Err(Unsupported::new(MISTYPED, at).into())
    }
}

/// Whether `a` and `b` are values of one type.
fn same_type(a: &Val, b: &Val) -> bool {
    match (a, b) {
        (Val::Num(x), Val::Num(y)) => x.ty() == y.ty(),
        (Val::Vec2(x, _), Val::Vec2(y, _)) => x.ty() == y.ty(),
        (Val::Actor(_), Val::Actor(_)) | (Val::Asset(_), Val::Asset(_)) => true,
        (Val::Array(xs), Val::Array(ys)) | (Val::Record(xs), Val::Record(ys)) => {
            xs.len() == ys.len() && xs.iter().zip(ys).all(|(x, y)| same_type(x, y))
        }
        (Val::Variant(a, xs), Val::Variant(b, ys)) if a == b => {
            xs.len() == ys.len() && xs.iter().zip(ys).all(|(x, y)| same_type(x, y))
        }
        // Two variants of one union hold payloads of different shapes, and
        // a value does not name its union: only that both are variants is
        // checked.
        (Val::Variant(..), Val::Variant(..)) => true,
        _ => false,
    }
}

impl Val {
    /// The truth of a `bool` value.
    pub fn truth(&self, at: &str) -> R<bool> {
        match self {
            Val::Num(n) if n.ty() == Scalar::Bool => Ok(n.raw() != 0),
            _ => Err(Fault::from(Unsupported::new(
                "a value where a bool is needed",
                at,
            ))),
        }
    }

    /// The value as an integer: a typed integer's raw value.
    pub fn int(&self, at: &str) -> R<i64> {
        match self {
            Val::Num(n) if n.ty().integer() => Ok(n.raw()),
            _ => Err(Unsupported::new("a value where an integer is needed", at).into()),
        }
    }

    /// The value as a number of scalar `ty`, which the typed AST says it
    /// is; another type is the [`MISTYPED`] stop, never a conversion.
    pub fn num(&self, ty: Scalar, at: &str) -> R<Value> {
        match self {
            Val::Num(n) if n.ty() == ty => Ok(*n),
            _ => Err(Unsupported::new(MISTYPED, at).into()),
        }
    }
}
