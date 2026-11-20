//! The words a refusal names its construct with: an expression's kind, a
//! name's resolution, a callee, a type's shape. Each names the kind of
//! thing, never the author's identifier, so `scripts/build_survey.py`
//! groups one construct into one row.

use ldh_ir::ast::{self, Callee, ExprKind, Name};

use crate::composite::leaves;
use crate::refs::RefForm;

/// What an expression is, as a noun phrase: `a template string`, `a
/// `*``, `a call of `sin``.
pub(crate) fn expr_kind(e: &ExprKind) -> String {
    let s = match e {
        ExprKind::Error => "an expression whose typing failed",
        ExprKind::Const(_) => "a constant",
        ExprKind::Text(_) => "a text literal",
        ExprKind::Template(_) => "a template string",
        ExprKind::None => "`none`",
        ExprKind::Name(n) => return name_kind(n),
        ExprKind::Member(_) => "an enum member",
        ExprKind::Row(..) => "a table row by name",
        ExprKind::Frame { .. } => "a sprite frame",
        ExprKind::Frames(_) => "a sprite's `frames`",
        ExprKind::Anim { .. } => "a sprite animation",
        ExprKind::TileKind { .. } => "a tile kind",
        ExprKind::Field { .. } => "a field access",
        ExprKind::OptField { .. } => "an optional field access (`?.`)",
        ExprKind::Alive(_) => "`alive`",
        ExprKind::OptAlive(_) => "`?.alive`",
        ExprKind::Index { .. } => "an index",
        ExprKind::Coalesce { .. } => "a `??`",
        ExprKind::Button { .. } => "a button",
        ExprKind::SceneMap(_) => "a scene's `map`",
        ExprKind::Unary { op, .. } => match op {
            ast::UnaryOp::Neg => "a negation (`-`)",
            ast::UnaryOp::BitNot => "a `~`",
            ast::UnaryOp::Not => "a `!`",
        },
        ExprKind::Binary { op, .. } => return format!("a `{}`", op.symbol()),
        ExprKind::Convert { conversion, .. } => match conversion {
            ast::Conversion::Cast { .. } => "a cast",
            _ => "a conversion",
        },
        ExprKind::If { .. } => "an `if` expression",
        ExprKind::Call(c) => return format!("a call of {}", callee(&c.callee)),
        ExprKind::ChainCall(c) => return format!("a `?.` call of {}", callee(&c.callee)),
        ExprKind::Record { .. } => "a record construction",
        ExprKind::Variant { .. } => "a union variant",
        ExprKind::Vector { .. } => "a vector construction",
        ExprKind::Array(_) => "an array literal",
        ExprKind::ArrayRule { .. } => "an array rule (`[for …]`)",
        ExprKind::Is { .. } => "an `is` test",
        ExprKind::Spawn(_) => "a spawn",
        ExprKind::Await(_) => "an `await`",
        ExprKind::Default(_) => "a left-out argument's default",
    };
    s.to_owned()
}

/// What a name resolves to, as a noun phrase: `a pool's name`, `the
/// built-in name `ticks``.
pub(crate) fn name_kind(n: &Name) -> String {
    let s = match n {
        Name::Local(_) => "a local",
        Name::Param(_) => "a parameter",
        Name::OwnerField(_) => "an owner's field",
        Name::SelfActor => "`self`",
        Name::Single(_) => "a single kind's name",
        Name::SceneField(..) => "a named scene's field",
        Name::Global(_) => "a top-level name",
        Name::Register(_) => "an I/O register (`reg.…`)",
        Name::Table(_) => "a table's name",
        Name::Asset(_) => "an asset's name",
        Name::Part { .. } => "a sprite part",
        Name::Pending(_) => "a sprite's `pending`",
        Name::Pool(_) => "a pool's name",
        Name::Protocol(_) => "a protocol's name",
        Name::Builtin(b) => return format!("the built-in name `{}`", b.word()),
    };
    s.to_owned()
}

/// What a pattern is, as a noun phrase: `a tuple pattern`.
pub(crate) fn pattern_kind(p: &ast::PatternKind) -> &'static str {
    match p {
        ast::PatternKind::Wild => "a `_` pattern",
        ast::PatternKind::Bind(_) => "a binding pattern",
        ast::PatternKind::Const(_) => "a constant pattern",
        ast::PatternKind::Text(_) => "a text pattern",
        ast::PatternKind::Member(_) => "an enum member pattern",
        ast::PatternKind::Row(..) => "a table row pattern",
        ast::PatternKind::Variant { .. } => "a variant pattern",
        ast::PatternKind::None => "a `none` pattern",
        ast::PatternKind::Tuple(_) => "a tuple pattern",
    }
}

/// What a call calls: `a `proc``, `the built-in `sin``, `the ring method
/// `pop``.
pub(crate) fn callee(c: &Callee) -> String {
    match c {
        Callee::Fn(_) => "a `fn`".to_owned(),
        Callee::Proc(_) => "a `proc`".to_owned(),
        Callee::Task(_) => "a task".to_owned(),
        Callee::Builtin(b) => format!("the built-in `{}`", b.word()),
        Callee::Ring(r) => format!("the ring method `{}`", r.word()),
    }
}

/// A type's shape, as a noun phrase: `a record`, `an optional record`,
/// `a ring of texts`, `stored text`.
pub(crate) fn shape(t: &ast::Type) -> String {
    match t {
        ast::Type::Unit => "no value".to_owned(),
        ast::Type::Scalar(s) => format!("a `{}`", s.name()),
        ast::Type::V2 => "a `v2`".to_owned(),
        ast::Type::Vel2 => "a `vel2`".to_owned(),
        ast::Type::Text => "stored text (`text`)".to_owned(),
        ast::Type::Dir => "a `Dir`".to_owned(),
        ast::Type::Choice => "a `Choice`".to_owned(),
        ast::Type::TileProps => "a `TileProps`".to_owned(),
        ast::Type::Asset(k) => format!("a `{}` handle", k.word()),
        ast::Type::Enum(_) => "an enum".to_owned(),
        ast::Type::Union(_) => "a union".to_owned(),
        ast::Type::Record(_) => "a record".to_owned(),
        ast::Type::Kind(_) => "a reference to an actor kind".to_owned(),
        ast::Type::Protocol(_) => "a reference to a protocol".to_owned(),
        ast::Type::Optional(t) => match &**t {
            ast::Type::Text => "an optional text".to_owned(),
            t => format!("an optional {}", bare(t)),
        },
        ast::Type::Array(e, _) => format!("an array of {}", plural(e)),
        ast::Type::Ring(e, _) => format!("a ring of {}", plural(e)),
        ast::Type::Pool(_) => "a pool".to_owned(),
        ast::Type::ProtocolPool(_) => "a pool of a protocol".to_owned(),
        ast::Type::Tile(_) => "a tile kind".to_owned(),
        ast::Type::Map(_) => "a map handle".to_owned(),
        ast::Type::Index(..) => "a typed index".to_owned(),
        ast::Type::Row(..) => "a table row".to_owned(),
        ast::Type::Frame(_) => "a sprite frame".to_owned(),
        ast::Type::Anim(_) => "a sprite animation".to_owned(),
        ast::Type::Error => "an erroneous type".to_owned(),
    }
}

/// The shape without its article: `record` from `a record`.
fn bare(t: &ast::Type) -> String {
    let s = shape(t);
    for article in ["a ", "an "] {
        if let Some(rest) = s.strip_prefix(article) {
            return rest.to_owned();
        }
    }
    s
}

/// The shape of several: `records` from `a record`, `texts` from text.
fn plural(t: &ast::Type) -> String {
    match t {
        ast::Type::Text => "texts".to_owned(),
        ast::Type::Kind(_) => "references to an actor kind".to_owned(),
        ast::Type::Protocol(_) => "references to a protocol".to_owned(),
        ast::Type::Optional(t) => format!("optional {}", plural(t)),
        ast::Type::Array(e, _) => format!("arrays of {}", plural(e)),
        ast::Type::Ring(e, _) => format!("rings of {}", plural(e)),
        t => format!("{}s", bare(t)),
    }
}

/// What makes a type have no static layout (composite.rs ▸ leaves), as a
/// noun phrase: the type's shape, then the part inside it that has none,
/// `a record holding stored text (`text`)`, `an array whose element is a
/// record holding a ring of `u8`s`.
pub(crate) fn unlaid(p: &ast::Program, t: &ast::Type, refs: RefForm) -> String {
    let inner = |t: &ast::Type| leaves(p, t, refs).is_none().then(|| unlaid(p, t, refs));
    match t {
        ast::Type::Record(r) => {
            match p.records[r.index()]
                .fields
                .iter()
                .find_map(|f| inner(&f.ty))
            {
                Some(why) => format!("a record holding {why}"),
                None => shape(t),
            }
        }
        ast::Type::Union(u) => {
            let why = p.unions[u.index()]
                .variants
                .iter()
                .flat_map(|v| &v.fields)
                .find_map(|f| inner(&f.ty));
            match why {
                Some(why) => format!("a union whose payload holds {why}"),
                None => shape(t),
            }
        }
        ast::Type::Array(e, _) if leaves(p, e, refs).is_none() => match unlaid(p, e, refs) {
            why if why == shape(e) => shape(t),
            why => format!("an array whose element is {why}"),
        },
        ast::Type::Optional(e) if leaves(p, e, refs).is_none() => match unlaid(p, e, refs) {
            why if why == shape(e) => shape(t),
            why => format!("an optional whose value is {why}"),
        },
        t => shape(t),
    }
}
