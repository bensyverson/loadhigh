//! Runtime values and the storage types places hold (04 ▸ 6 for the
//! numbers, which ldh-tables computes; 03 for the composite types).
//!
//! Every value has its type: the typed AST gives every expression a
//! concrete type and every conversion a node (design part 12 ▸ The typed
//! AST 1 and 2), so a store never converts, and a value of another type
//! than its place stops the run as a checker defect rather than wrap.

use ldh_ir::ast::AssetKind;
use ldh_tables::{Scalar, Value};

use crate::error::{Fault, R, Unsupported};

/// A live actor's identity: its walk group, its slot there, the slot's
/// generation when the reference was made (04 ▸ 3; 06 ▸ Trace), and the
/// scene start it was made in.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ActorRef {
    pub group: usize,
    pub slot: usize,
    /// Every reuse counted, unwrapped (memory.rs ▸ Group).
    pub generation: u32,
    /// The scene start the actor lived in (memory.rs ▸ World::epoch): every
    /// actor ends with its scene (04 §3 ▸ Lifecycle), and a scene's start
    /// counts generations from 0 again, so the generation alone would
    /// read the next scene's actor in that slot as this one.
    pub epoch: u32,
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
    /// A `ring<T, N>`'s items, oldest first, at most its capacity (03 ▸
    /// Types): the capacity is its storage's, never the value's.
    Ring(Vec<Val>),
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
    /// A `text`: a literal, or a stored template whose holes are read
    /// where it is shown (text.rs).
    Text(crate::text::Text),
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
    /// A `ring<T, N>`: its items' storage and its capacity.
    Ring(Box<Storage>, usize),
    /// A record, each field's storage in declaration order.
    Record(ldh_ir::ast::RecordId, Vec<Storage>),
    /// An asset handle, holding its zero: what the ROM's zero byte names
    /// (04 Revision 1370, corrected; [`zero_of`]).
    Asset(ldh_ir::ast::AssetId),
    /// A declared union, each variant's payload storages in field order.
    Union(ldh_ir::ast::UnionId, Vec<Vec<Storage>>),
    /// A `text`; its zero is the empty text.
    Text,
}

/// The zero of a handle the ROM numbers from 1, an `sfx` or a `song`
/// (ldh-lower sfx_handles.rs and songs.rs ▸ number): no asset, as the
/// ROM's zero byte names none. It equals no asset, a `play` of it plays
/// nothing and a `music` of it does nothing (review rv245 F4).
pub(crate) const NO_ASSET: ldh_ir::ast::AssetId = ldh_ir::ast::AssetId(u32::MAX);

/// What a `kind` handle's zero names, as the ROM's zero byte does (04
/// Revision 1370, corrected): no asset for a kind numbered from 1, else
/// the first asset of `kind` in the typed AST's order (by name), which
/// the ROM numbers from 0; `AssetId(0)` when the program declares none.
fn zero_of(program: &ldh_ir::ast::Program, kind: AssetKind) -> ldh_ir::ast::AssetId {
    if matches!(kind, AssetKind::Sfx | AssetKind::Song) {
        return NO_ASSET;
    }
    let first = program.assets.iter().position(|a| a.kind == kind);
    ldh_ir::ast::AssetId(first.unwrap_or(0) as u32)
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
        Storage::within(ty, program, at)
    }

    /// [`Storage::of_type`] as a worklist, so a type nested deep costs heap,
    /// not stack (call.rs builds a result's storage at any call depth): a
    /// record or union found inside itself is the [`HOLDS_ITSELF`] stop.
    fn within(
        ty: &ldh_ir::ast::Type,
        program: &ldh_ir::ast::Program,
        at: &str,
    ) -> Result<Storage, Unsupported> {
        use ldh_ir::ast::Type as T;
        /// What is left to do: visit a type, or build a composite from the
        /// storages its parts left on `out`.
        enum Task<'t> {
            Visit(&'t T),
            Array(usize),
            Ring(usize),
            Record(ldh_ir::ast::RecordId, usize),
            Union(ldh_ir::ast::UnionId, Vec<usize>),
        }
        let mut tasks = vec![Task::Visit(ty)];
        let mut out: Vec<Storage> = Vec::new();
        let mut open: Vec<Nominal> = Vec::new();
        let enter = |open: &mut Vec<Nominal>, n: Nominal| {
            if open.contains(&n) {
                return Err(Unsupported::new(HOLDS_ITSELF, at));
            }
            open.push(n);
            Ok(())
        };
        while let Some(task) = tasks.pop() {
            let ty = match task {
                Task::Visit(ty) => ty,
                Task::Array(n) => {
                    let elem = out.pop().expect("an element's storage");
                    out.push(Storage::Array(Box::new(elem), n));
                    continue;
                }
                Task::Ring(n) => {
                    let elem = out.pop().expect("an item's storage");
                    out.push(Storage::Ring(Box::new(elem), n));
                    continue;
                }
                Task::Record(id, n) => {
                    let fields = out.split_off(out.len() - n);
                    open.pop();
                    out.push(Storage::Record(id, fields));
                    continue;
                }
                Task::Union(id, counts) => {
                    let total: usize = counts.iter().sum();
                    let mut all = out.split_off(out.len() - total).into_iter();
                    let variants = counts
                        .iter()
                        .map(|&n| all.by_ref().take(n).collect())
                        .collect();
                    open.pop();
                    out.push(Storage::Union(id, variants));
                    continue;
                }
            };
            if let Some(s) = crate::forms::scalar(ty) {
                out.push(Storage::Scalar(s));
                continue;
            }
            match ty {
                T::V2 => out.push(Storage::Vec2(Scalar::Px)),
                T::Vel2 => out.push(Storage::Vec2(Scalar::Fx)),
                T::Kind(_) | T::Protocol(_) => out.push(Storage::Actor),
                T::Optional(inner) if matches!(**inner, T::Kind(_) | T::Protocol(_)) => {
                    out.push(Storage::Actor);
                }
                // An actor's `anim`: 0 for none, else its animation's index
                // + 1 (forms.rs ▸ anim_value).
                T::Optional(inner) if matches!(**inner, T::Anim(_)) => {
                    out.push(Storage::Scalar(Scalar::U8));
                }
                T::Asset(kind) => out.push(Storage::Asset(zero_of(program, *kind))),
                T::Map(_) => out.push(Storage::Asset(zero_of(program, AssetKind::Map))),
                T::Text => out.push(Storage::Text),
                T::Array(elem, n) => {
                    tasks.push(Task::Array(*n as usize));
                    tasks.push(Task::Visit(elem));
                }
                T::Ring(elem, n) => {
                    tasks.push(Task::Ring(*n as usize));
                    tasks.push(Task::Visit(elem));
                }
                T::Record(id) => {
                    enter(&mut open, Nominal::Record(*id))?;
                    let decl = &program.records[id.index()];
                    tasks.push(Task::Record(*id, decl.fields.len()));
                    tasks.extend(decl.fields.iter().rev().map(|f| Task::Visit(&f.ty)));
                }
                T::Union(id) => {
                    let decl = &program.unions[id.index()];
                    if decl.variants.is_empty() {
                        return Err(Unsupported::new(MISTYPED, at));
                    }
                    enter(&mut open, Nominal::Union(*id))?;
                    let counts = decl.variants.iter().map(|v| v.fields.len()).collect();
                    tasks.push(Task::Union(*id, counts));
                    tasks.extend(
                        decl.variants
                            .iter()
                            .rev()
                            .flat_map(|v| v.fields.iter().rev())
                            .map(|f| Task::Visit(&f.ty)),
                    );
                }
                // forms::scalar answers these first.
                T::Scalar(_) | T::Enum(_) | T::Dir | T::Index(..) | T::Row(..) => {
                    return Err(Unsupported::new(MISTYPED, at));
                }
                T::Error
                | T::Unit
                | T::Choice
                | T::TileProps
                | T::Optional(_)
                | T::Pool(_)
                | T::ProtocolPool(_)
                | T::Tile(_)
                | T::Frame(_)
                | T::Anim(_) => {
                    return Err(Unsupported::new("a store of this type", at));
                }
            }
        }
        Ok(out.pop().expect("the type's storage"))
    }

    /// Every leaf zero, a union at its first variant: a place's start when
    /// no default reaches it (a place with no initializer starts at its
    /// type's defaults, start.rs), and what a field below a default that
    /// killed its new owner keeps (lifecycle.rs ▸ start_fields). A
    /// worklist, so a type nested deep costs heap, not stack.
    pub fn zero(&self) -> Val {
        /// A storage to zero, or a composite to build from the values its
        /// parts left on `out`.
        enum Task<'s> {
            Zero(&'s Storage),
            Array(usize),
            Record(usize),
            Variant(usize),
        }
        let mut tasks = vec![Task::Zero(self)];
        let mut out: Vec<Val> = Vec::new();
        while let Some(task) = tasks.pop() {
            match task {
                Task::Zero(s) => match s {
                    Storage::Scalar(s) => out.push(Val::Num(Value::new(0, *s))),
                    Storage::Vec2(s) => out.push(Val::Vec2(Value::new(0, *s), Value::new(0, *s))),
                    Storage::Actor => out.push(Val::Actor(None)),
                    Storage::Asset(zero) => out.push(Val::Asset(*zero)),
                    Storage::Text => out.push(Val::Text(crate::text::Text::default())),
                    Storage::Array(elem, n) => {
                        tasks.push(Task::Array(*n));
                        tasks.push(Task::Zero(elem));
                    }
                    // A ring starts empty, the start of its type.
                    Storage::Ring(..) => out.push(Val::Ring(Vec::new())),
                    Storage::Record(_, fields) => {
                        tasks.push(Task::Record(fields.len()));
                        tasks.extend(fields.iter().rev().map(Task::Zero));
                    }
                    Storage::Union(_, variants) => {
                        tasks.push(Task::Variant(variants[0].len()));
                        tasks.extend(variants[0].iter().rev().map(Task::Zero));
                    }
                },
                Task::Array(n) => {
                    let elem = out.pop().expect("an element's zero");
                    out.push(Val::Array(vec![elem; n]));
                }
                Task::Record(n) => {
                    let fields = out.split_off(out.len() - n);
                    out.push(Val::Record(fields));
                }
                Task::Variant(n) => {
                    let payload = out.split_off(out.len() - n);
                    out.push(Val::Variant(0, payload));
                }
            }
        }
        out.pop().expect("the storage's zero")
    }

    /// Whether `v` is a value of this storage's type: a worklist of the
    /// pairs left to compare, as deep as the type.
    fn holds(&self, v: &Val) -> bool {
        let mut pairs = vec![(self, v)];
        while let Some(pair) = pairs.pop() {
            let fits = match pair {
                (Storage::Scalar(s), Val::Num(n)) => n.ty() == *s,
                (Storage::Vec2(s), Val::Vec2(x, y)) => x.ty() == *s && y.ty() == *s,
                (Storage::Actor, Val::Actor(_))
                | (Storage::Asset(_), Val::Asset(_))
                | (Storage::Text, Val::Text(_)) => true,
                (Storage::Array(elem, n), Val::Array(items)) => {
                    pairs.extend(items.iter().map(|i| (&**elem, i)));
                    items.len() == *n
                }
                (Storage::Ring(elem, n), Val::Ring(items)) => {
                    pairs.extend(items.iter().map(|i| (&**elem, i)));
                    items.len() <= *n
                }
                (Storage::Record(_, fields), Val::Record(vals)) => {
                    pairs.extend(fields.iter().zip(vals));
                    fields.len() == vals.len()
                }
                (Storage::Union(_, variants), Val::Variant(v, payload)) => {
                    variants.get(*v as usize).is_some_and(|fields| {
                        pairs.extend(fields.iter().zip(payload));
                        fields.len() == payload.len()
                    })
                }
                _ => false,
            };
            if !fits {
                return false;
            }
        }
        true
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

/// Whether `a` and `b` are values of one type: a worklist of the pairs
/// left to compare, as deep as the type.
fn same_type(a: &Val, b: &Val) -> bool {
    let mut pairs = vec![(a, b)];
    while let Some(pair) = pairs.pop() {
        let same = match pair {
            (Val::Num(x), Val::Num(y)) => x.ty() == y.ty(),
            (Val::Vec2(x, _), Val::Vec2(y, _)) => x.ty() == y.ty(),
            (Val::Actor(_), Val::Actor(_))
            | (Val::Asset(_), Val::Asset(_))
            | (Val::Text(_), Val::Text(_)) => true,
            (Val::Array(xs), Val::Array(ys)) | (Val::Record(xs), Val::Record(ys)) => {
                pairs.extend(xs.iter().zip(ys));
                xs.len() == ys.len()
            }
            // Two rings of one type may hold different counts.
            (Val::Ring(xs), Val::Ring(ys)) => {
                pairs.extend(xs.iter().zip(ys));
                true
            }
            (Val::Variant(a, xs), Val::Variant(b, ys)) if a == b => {
                pairs.extend(xs.iter().zip(ys));
                xs.len() == ys.len()
            }
            // Two variants of one union hold payloads of different shapes,
            // and a value does not name its union: only that both are
            // variants is checked.
            (Val::Variant(..), Val::Variant(..)) => true,
            _ => false,
        };
        if !same {
            return false;
        }
    }
    true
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
