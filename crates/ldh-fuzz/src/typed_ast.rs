//! Property (2): design part 12 ▸ The typed AST's guarantees, as far as a
//! walk of the tree can check them. Guarantee 1 (no Unknown, no literal
//! type) holds by construction, since ldh-ir's `Type` cannot say either;
//! what the walk checks is that every type names a declaration that
//! exists, and guarantee 2: every conversion is a node, so wherever a value
//! meets a place, an operator's row, a parameter or a declared type, its
//! type is that one exactly, and each conversion node converts between the
//! types it says it does. A literal must hold the value its text says (a
//! constant stored wrapped is an implicit conversion too). Every program's
//! tree is walked (part 12 Revision 65): a refused one's Error nodes and
//! types are poison, judged against nothing, and an accepted one holds
//! none.

use ldh_ir::ast::Local;
use ldh_ir::ast::{
    BinaryOp, Call, Callee, Conversion, Expr, ExprKind, IndexOf, Link, Name, Operands, Origin,
    Owner, Param, Program, TemplatePart, Type, UnaryOp, Vector,
};

use crate::typed_fit::{casts, fits, poisoned, widens};

/// One guarantee broken at one node.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Violation {
    /// Which rule, in a few fixed words (the failure's key).
    pub rule: &'static str,
    /// The node's source text and types.
    pub at: String,
    /// The types (or values) the rule names, without the source text.
    pub what: String,
}

pub(crate) const PLACE: &str = "a value of another type than its place";
const ROW: &str = "an operand of another type than its row";
const RESULT: &str = "an operator node of another type than its row gives";
const CONST: &str = "a constant of another type than its node";
const LITERAL: &str = "a literal whose value is not its text";
const WIDEN: &str = "a widening into a type that does not hold the value";
const CONVERT: &str = "a conversion between types it does not convert";
const DANGLING: &str = "a type naming no declaration";
pub(crate) const COND: &str = "a condition that is no bool";
pub(crate) const COUNT: &str = "a count or index that is no integer";
const ARG: &str = "an argument of another type than its parameter";
const NAME: &str = "a name of another type than its declaration";
const FIELD: &str = "a field read of another type than declared";
const BRANCHES: &str = "an if or ?? of another type than its sides";
const ELEMENTS: &str = "an array or vector built of another type than its node";
const ERROR: &str = "an Error node in an accepted tree";

/// Every violation in `program`, whose files' sources are `sources` (a
/// std module's file, past them, reads as "").
pub fn violations(program: &Program, sources: &[&str]) -> Vec<Violation> {
    let mut w = Walk {
        program,
        sources,
        out: Vec::new(),
        locals: &[],
        params: &[],
        returns: None,
        owner: None,
    };
    w.program();
    w.out
}

/// The walk, and the body it is in.
pub(crate) struct Walk<'p> {
    pub program: &'p Program,
    sources: &'p [&'p str],
    out: Vec<Violation>,
    pub locals: &'p [Local],
    pub params: &'p [Param],
    pub returns: Option<&'p Type>,
    pub owner: Option<Owner>,
}

impl<'p> Walk<'p> {
    fn text(&self, o: &Origin) -> &'p str {
        let src = self.sources.get(o.file.0 as usize).copied().unwrap_or("");
        src.get(o.span.start as usize..o.span.end as usize)
            .unwrap_or("")
            .trim()
    }

    pub fn report(&mut self, rule: &'static str, o: &Origin, what: String) {
        let at = format!("[{}] {what}", self.text(o));
        self.out.push(Violation { rule, at, what });
    }

    /// Reports `rule` unless `got` is `want`, or either is poison.
    pub fn same(&mut self, rule: &'static str, o: &Origin, got: &Type, want: &Type) {
        if poisoned(got) || poisoned(want) {
            return;
        }
        let ok = if rule == PLACE || rule == ARG {
            fits(self.program, got, want)
        } else {
            got == want
        };
        if !ok {
            self.report(rule, o, format!("{got:?}, not {want:?}"));
        }
    }

    pub fn is(&mut self, rule: &'static str, o: &Origin, ok: bool, got: &Type) {
        if !ok && !poisoned(got) {
            self.report(rule, o, format!("{got:?}"));
        }
    }

    /// Whether every declaration `t` names exists.
    pub fn exists(&self, t: &Type) -> bool {
        let p = self.program;
        match t {
            Type::Enum(i) => i.index() < p.enums.len(),
            Type::Union(i) => i.index() < p.unions.len(),
            Type::Record(i) => i.index() < p.records.len(),
            Type::Kind(i) | Type::Pool(i) => i.index() < p.kinds.len(),
            Type::Protocol(i) | Type::ProtocolPool(i) => i.index() < p.protocols.len(),
            Type::Optional(t) | Type::Array(t, _) | Type::Ring(t, _) => self.exists(t),
            Type::Tile(a) | Type::Map(a) | Type::Frame(a) | Type::Anim(a) => {
                a.index() < p.assets.len()
            }
            Type::Index(IndexOf::Global(g), _) => g.index() < p.globals.len(),
            Type::Index(IndexOf::Table(t), _) => t.index() < p.tables.len(),
            Type::Index(IndexOf::Pool(q), _) => q.index() < p.pools.len(),
            Type::Row(t, _) => t.index() < p.tables.len(),
            _ => true,
        }
    }

    /// An Error node or type at `o`: only a refused tree may hold one.
    pub fn error_node(&mut self, o: &Origin) {
        if self.program.runnable() {
            self.report(ERROR, o, "Error".to_owned());
        }
    }

    pub fn declared(&mut self, o: &Origin, t: &Type) {
        if poisoned(t) {
            self.error_node(o);
        }
        if !self.exists(t) {
            self.report(DANGLING, o, format!("{t:?}"));
        }
    }

    /// Walks `e` and its children.
    pub fn expr(&mut self, e: &Expr) {
        self.declared(&e.origin, &e.ty);
        match &e.kind {
            // An Error type is reported by `declared` above.
            ExprKind::Error if poisoned(&e.ty) => {}
            ExprKind::Error => self.error_node(&e.origin),
            ExprKind::Const(v) => self.constant(e, *v),
            ExprKind::Name(n) => self.name(e, *n),
            ExprKind::Field { base, field } => {
                self.expr(base);
                if let Some(want) = self.field_type(&base.ty, field.index()) {
                    self.same(FIELD, &e.origin, &e.ty, &want);
                }
            }
            ExprKind::OptField { base, .. } | ExprKind::Alive(base) | ExprKind::OptAlive(base) => {
                self.expr(base)
            }
            ExprKind::Index { base, index } => {
                self.expr(base);
                self.expr(index);
                let ok = matches!(&index.ty, Type::Scalar(s) if s.integer())
                    || matches!(index.ty, Type::Index(..) | Type::Row(..));
                self.is(COUNT, &index.origin, ok, &index.ty);
            }
            ExprKind::Coalesce { value, default } => {
                self.expr(value);
                self.expr(default);
                let want = Type::Optional(Box::new(e.ty.clone()));
                self.same(BRANCHES, &e.origin, &value.ty, &want);
                self.same(BRANCHES, &e.origin, &default.ty, &e.ty);
            }
            ExprKind::Unary { op, operand } => {
                self.expr(operand);
                if *op == UnaryOp::Not {
                    self.same(ROW, &e.origin, &operand.ty, &Type::BOOL);
                }
                self.same(RESULT, &e.origin, &e.ty, &operand.ty);
            }
            ExprKind::Binary {
                op,
                operands,
                lhs,
                rhs,
            } => {
                self.expr(lhs);
                self.expr(rhs);
                self.binary(e, *op, operands, lhs, rhs);
            }
            ExprKind::Convert { conversion, value } => {
                self.expr(value);
                self.conversion(e, *conversion, &value.ty);
            }
            ExprKind::If {
                cond,
                then,
                otherwise,
            } => {
                self.expr(cond);
                self.expr(then);
                self.expr(otherwise);
                self.same(COND, &cond.origin, &cond.ty, &Type::BOOL);
                self.same(BRANCHES, &e.origin, &then.ty, &e.ty);
                self.same(BRANCHES, &e.origin, &otherwise.ty, &e.ty);
            }
            ExprKind::Call(c) | ExprKind::ChainCall(c) => self.call(e, c),
            ExprKind::Record { record, fields } => {
                for f in fields {
                    self.expr(f);
                }
                let decl = self.program.records.get(record.index());
                for (f, d) in fields.iter().zip(decl.map_or(&[][..], |d| &d.fields)) {
                    self.same(PLACE, &f.origin, &f.ty, &d.ty);
                }
            }
            ExprKind::Variant { payload, .. } => payload.iter().for_each(|x| self.expr(x)),
            ExprKind::Vector { x, y } => {
                self.expr(x);
                self.expr(y);
                let part = match e.ty {
                    Type::V2 => Some(Type::PX),
                    Type::Vel2 => Some(Type::FX),
                    _ => None,
                };
                if let Some(part) = part {
                    self.same(ELEMENTS, &x.origin, &x.ty, &part);
                    self.same(ELEMENTS, &y.origin, &y.ty, &part);
                }
            }
            ExprKind::Array(items) => {
                for x in items {
                    self.expr(x);
                }
                if let Type::Array(el, _) | Type::Ring(el, _) = &e.ty {
                    for x in items {
                        self.same(ELEMENTS, &x.origin, &x.ty, el);
                    }
                }
            }
            ExprKind::ArrayRule {
                from, to, element, ..
            } => {
                self.expr(from);
                self.expr(to);
                self.expr(element);
            }
            ExprKind::Is { value, .. } => self.expr(value),
            ExprKind::Template(parts) => {
                for p in parts {
                    if let TemplatePart::Hole { value, .. } = p {
                        self.expr(value);
                    }
                }
            }
            ExprKind::Spawn(s) => self.spawn(s),
            ExprKind::Await(w) => self.wait(w),
            _ => {}
        }
    }

    fn constant(&mut self, e: &Expr, v: ldh_tables::Value) {
        let ok = match &e.ty {
            Type::Scalar(s) => *s == v.ty(),
            Type::Index(_, w) | Type::Row(_, w) => w.scalar() == v.ty(),
            _ => false,
        };
        if !ok {
            self.report(CONST, &e.origin, format!("{:?} in {:?}", v.ty(), e.ty));
            return;
        }
        if !matches!(e.origin.link, Link::Cst(_)) {
            return;
        }
        let Some(n) = integer_text(self.text(&e.origin)) else {
            return;
        };
        let want = if v.ty().fixed() {
            n.checked_mul(1 << v.ty().frac())
        } else {
            Some(n)
        };
        if want != Some(i128::from(v.raw())) {
            self.report(LITERAL, &e.origin, format!("{} in {:?}", v.raw(), v.ty()));
        }
    }

    fn name(&mut self, e: &Expr, n: Name) {
        let want = match n {
            Name::Local(s) => self.locals.get(s.index()).map(|l| l.ty.clone()),
            Name::Param(i) => self.params.get(i.index()).map(|p| p.ty.clone()),
            Name::Global(g) => self.program.globals.get(g.index()).map(|d| d.ty.clone()),
            Name::OwnerField(f) => self.owner_field(f.index()),
            _ => None,
        };
        if let Some(want) = want {
            self.same(NAME, &e.origin, &e.ty, &want);
        }
    }

    /// The type of field `ix` of the enclosing actor or scene.
    pub fn owner_field(&self, ix: usize) -> Option<Type> {
        let p = self.program;
        match self.owner? {
            Owner::Kind(k) => p
                .kinds
                .get(k.index())?
                .fields
                .get(ix)
                .map(|f| f.decl.ty.clone()),
            Owner::Scene(s) => p
                .scenes
                .get(s.index())?
                .fields
                .get(ix)
                .map(|f| f.ty.clone()),
        }
    }

    /// The declared type of field `ix` of a value of type `base`.
    pub fn field_type(&self, base: &Type, ix: usize) -> Option<Type> {
        let p = self.program;
        match base {
            Type::Record(r) => p
                .records
                .get(r.index())?
                .fields
                .get(ix)
                .map(|f| f.ty.clone()),
            Type::Kind(k) => p
                .kinds
                .get(k.index())?
                .fields
                .get(ix)
                .map(|f| f.decl.ty.clone()),
            Type::V2 => Some(Type::PX),
            Type::Vel2 => Some(Type::FX),
            _ => None,
        }
    }

    fn binary(&mut self, e: &Expr, op: BinaryOp, operands: &Operands, lhs: &Expr, rhs: &Expr) {
        let o = &e.origin;
        let compares = match op {
            BinaryOp::Arith(b) => b.compares(),
            _ => false,
        };
        let logic = matches!(op, BinaryOp::And | BinaryOp::Or);
        let gives = |t: Type| if compares || logic { Type::BOOL } else { t };
        match operands {
            Operands::Scalar(s) => {
                let t = Type::Scalar(*s);
                self.same(ROW, o, &lhs.ty, &t);
                self.same(ROW, o, &rhs.ty, &t);
                self.same(RESULT, o, &e.ty, &gives(t));
            }
            Operands::Shift { value, count } => {
                self.same(ROW, o, &lhs.ty, &Type::Scalar(*value));
                self.same(ROW, o, &rhs.ty, &Type::Scalar(*count));
                self.same(RESULT, o, &e.ty, &Type::Scalar(*value));
            }
            Operands::Compare { lhs: l, rhs: r } => {
                self.same(ROW, o, &lhs.ty, &Type::Scalar(*l));
                self.same(ROW, o, &rhs.ty, &Type::Scalar(*r));
                self.same(RESULT, o, &e.ty, &Type::BOOL);
            }
            Operands::Vector(v) => {
                let t = vector(*v);
                self.same(ROW, o, &lhs.ty, &t);
                self.same(ROW, o, &rhs.ty, &t);
                self.same(RESULT, o, &e.ty, &gives(t));
            }
            Operands::VectorScalar(v, s) => {
                let (vt, st) = (vector(*v), Type::Scalar(*s));
                let ok = (lhs.ty == vt && rhs.ty == st) || (lhs.ty == st && rhs.ty == vt);
                self.is(ROW, o, ok, &e.ty);
                self.same(RESULT, o, &e.ty, &vt);
            }
            Operands::Equality(t) => {
                self.same(ROW, o, &lhs.ty, t);
                self.same(ROW, o, &rhs.ty, t);
                self.same(RESULT, o, &e.ty, &Type::BOOL);
            }
        }
    }

    fn conversion(&mut self, e: &Expr, c: Conversion, from: &Type) {
        let o = &e.origin;
        let to = &e.ty;
        let ok = match c {
            Conversion::Widen => match (from, to) {
                (Type::Scalar(a), Type::Scalar(b)) => widens(*a, *b),
                _ => false,
            },
            // A reference made optional may be seen as a wider reference
            // at once (a Projectile stored in an `Actor?`), as it fits a
            // plain place with no node.
            Conversion::Some => matches!(to, Type::Optional(w) if fits(self.program, from, w)),
            Conversion::Vel2ToV2 => *from == Type::Vel2 && *to == Type::V2,
            Conversion::DirUnit => *from == Type::Dir && *to == Type::V2,
            Conversion::IndexInt => {
                matches!(from, Type::Index(..) | Type::Row(..))
                    && matches!(to, Type::Scalar(s) if s.integer())
            }
            Conversion::RowRecord => match (from, to) {
                (Type::Row(t, _), Type::Record(r)) => self
                    .program
                    .tables
                    .get(t.index())
                    .is_some_and(|d| d.record == *r),
                _ => false,
            },
            Conversion::Cast { cast, .. } => casts(cast, from, to),
        };
        if !ok && !poisoned(from) && !poisoned(to) {
            let rule = if c == Conversion::Widen {
                WIDEN
            } else {
                CONVERT
            };
            self.report(rule, o, format!("{c:?} from {from:?} to {to:?}"));
        }
    }

    pub fn call(&mut self, e: &Expr, c: &Call) {
        self.args(&e.origin, c);
        if let Callee::Fn(id) | Callee::Proc(id) | Callee::Task(id) = c.callee
            && let Some(d) = self.program.callables.get(id.index())
            && d.returns != Type::Unit
        {
            self.same(RESULT, &e.origin, &e.ty, &d.returns);
        }
    }

    /// Walks a call's arguments, each against its parameter's type.
    pub fn args(&mut self, o: &Origin, c: &Call) {
        let params = match c.callee {
            Callee::Fn(id) | Callee::Proc(id) | Callee::Task(id) => {
                self.program.callables.get(id.index()).map(|d| &d.params)
            }
            _ => None,
        };
        for (i, a) in c.args.iter().enumerate() {
            let got = match a {
                ldh_ir::ast::Arg::Value(x) => {
                    self.expr(x);
                    x.ty.clone()
                }
                ldh_ir::ast::Arg::Inout(p) => {
                    self.place(p);
                    p.ty.clone()
                }
            };
            if let Some(p) = params.and_then(|ps| ps.get(i)) {
                self.same(ARG, o, &got, &p.ty);
            }
        }
        if let Some(ps) = params
            && ps.len() != c.args.len()
        {
            let what = format!("{} arguments for {}", c.args.len(), ps.len());
            self.report(ARG, o, what);
        }
    }
}

fn vector(v: Vector) -> Type {
    match v {
        Vector::V2 => Type::V2,
        Vector::Vel2 => Type::Vel2,
    }
}

/// The value of an integer literal's text (`200`, `-1`, `0xff`, `0b1`,
/// `1_000`), or None for any other text.
fn integer_text(text: &str) -> Option<i128> {
    let (neg, t) = match text.strip_prefix('-') {
        Some(rest) => (true, rest.trim_start()),
        None => (false, text),
    };
    let t = t.replace('_', "");
    let n = if let Some(h) = t.strip_prefix("0x") {
        i128::from_str_radix(h, 16).ok()?
    } else if let Some(b) = t.strip_prefix("0b") {
        i128::from_str_radix(b, 2).ok()?
    } else if !t.is_empty() && t.bytes().all(|b| b.is_ascii_digit()) {
        t.parse().ok()?
    } else {
        return None;
    };
    Some(if neg { -n } else { n })
}
