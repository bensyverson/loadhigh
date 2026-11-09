//! Typing expressions and resolving the names in them.

use ldh_diag::Code;
use ldh_syntax::ast::{
    Arg, BinExpr, BinOp, Expr, LitKind, Literal, Name, NameRef, Node, Place, UnOp,
};

use crate::builtins;
use crate::check::{Checker, LocalKind, Owner};
use crate::program::Resolution;
use crate::symbols::Def;
use crate::ty::{Arith, ArithError, IntTy, Ty, arith};

impl<'a> Checker<'a, '_> {
    /// Types `e`, recording its type.
    pub fn expr(&mut self, e: Expr<'a>) -> Ty {
        let ty = self.expr_inner(e);
        let key = self.key(e.syntax());
        self.out.expr_types.insert(key, ty.clone());
        ty
    }

    fn expr_inner(&mut self, e: Expr<'a>) -> Ty {
        match e {
            Expr::Literal(l) => self.literal(l),
            Expr::Name(n) => self.name_value(n),
            Expr::Binary(b) => self.binary(b),
            Expr::Unary(u) => {
                let t = u.operand().map_or(Ty::Unknown, |o| self.expr(o));
                match (u.op(), t) {
                    (Some(UnOp::Not), _) => Ty::Bool,
                    (Some(UnOp::Neg), Ty::IntLit(v)) => Ty::IntLit(-v),
                    (Some(UnOp::Neg), t @ Ty::Int(IntTy { signed: true, .. })) => t,
                    (Some(UnOp::Neg), t @ (Ty::Fx | Ty::Px | Ty::FixedLit)) => t,
                    (Some(UnOp::BitNot), t @ Ty::Int(_)) => t,
                    _ => Ty::Unknown,
                }
            }
            Expr::Cast(c) => {
                if let Some(o) = c.operand() {
                    self.expr(o);
                }
                c.ty().map_or(Ty::Unknown, |t| self.resolve_type(t))
            }
            Expr::Is(i) => {
                if let Some(o) = i.operand() {
                    self.expr(o);
                }
                Ty::Bool
            }
            Expr::Field(f) => self.field(f, f.0.text()),
            Expr::MapOf(m) => {
                if let Some(Expr::Name(n)) = m.base() {
                    self.def_name(n);
                }
                Ty::Asset(crate::ty::AssetKind::Map)
            }
            Expr::Index(i) => {
                let base = i.base().map_or(Ty::Unknown, |b| self.expr(b));
                if let Some(ix) = i.index() {
                    self.expr(ix);
                }
                match base {
                    Ty::Array(t, _) | Ty::Ring(t, _) => *t,
                    _ => Ty::Unknown,
                }
            }
            Expr::Call(c) => self.call(c.0, None, c.callee(), c.args().collect()),
            Expr::Paren(p) => p.inner().map_or(Ty::Unknown, |i| self.expr(i)),
            Expr::Tuple(t) => {
                for i in t.items() {
                    self.expr(i);
                }
                Ty::Unknown
            }
            Expr::List(l) => {
                for i in l.items() {
                    self.expr(i);
                }
                Ty::Unknown
            }
            Expr::If(i) => {
                if let Some(c) = i.cond() {
                    self.expr(c);
                }
                let a = i.then_value().map_or(Ty::Unknown, |v| self.expr(v));
                let b = i.else_value().map_or(Ty::Unknown, |v| self.expr(v));
                if a == b { a } else { Ty::Unknown }
            }
            Expr::Spawn(s) => self.spawn(s.0, s.kind_name(), s.args().collect()),
            Expr::Await(a) => a.awaited().map_or(Ty::Unknown, |w| self.expr(w)),
            Expr::SceneMap(_) => Ty::Asset(crate::ty::AssetKind::Map),
        }
    }

    fn literal(&mut self, l: Literal<'a>) -> Ty {
        match l.kind() {
            LitKind::Int => parse_int(l.text()).map_or(Ty::Unknown, Ty::IntLit),
            LitKind::Fixed => Ty::FixedLit,
            LitKind::String => {
                self.template(l);
                Ty::Text
            }
            LitKind::True | LitKind::False => Ty::Bool,
            _ => Ty::Unknown,
        }
    }

    /// Resolves the head of every simple hole of a template, `{name}` or
    /// `{a.b:3}`; other holes are not checked in this part.
    fn template(&mut self, l: Literal<'a>) {
        let text = l.text();
        let base = l.syntax().range().0;
        let bytes = text.as_bytes();
        let mut i = 0;
        while let Some(off) = text[i..].find('{') {
            let open = i + off;
            i = open + 1;
            if open > 0
                && matches!(bytes[open - 1], b'u' | b'g')
                && open > 1
                && bytes[open - 2] == b'\\'
            {
                continue;
            }
            let Some(close) = text[open..].find('}') else {
                break;
            };
            let inner = &text[open + 1..open + close];
            let path = inner.split(':').next().unwrap_or("");
            let simple = !path.is_empty()
                && path.split('.').all(|s| {
                    !s.is_empty() && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
                })
                && !path.as_bytes()[0].is_ascii_digit();
            let head = path.split('.').next().unwrap_or("");
            if simple && !self.name_exists(head) {
                let start = base + open + 1;
                let nearest = self.nearest(head);
                self.report(
                    Code::UnknownName,
                    start,
                    start + head.len(),
                    &[("name", head), ("nearest", &nearest)],
                );
            }
        }
    }

    pub fn name_exists(&self, name: &str) -> bool {
        self.local(name).is_some()
            || self.owner_field(name).is_some()
            || (matches!(self.owner, Owner::Actor(_)) && builtins::actor_field(name).is_some())
            || self.syms.def(name).is_some()
            || builtins::value(name).is_some()
            || builtins::CALLABLES.contains(&name)
    }

    /// Resolves a bare name used as a value.
    fn name_value(&mut self, n: NameRef<'a>) -> Ty {
        let Some(name) = n.name() else {
            return Ty::Unknown;
        };
        let key = self.key(n.0);
        if let Some(l) = self.local(name.text) {
            let (ty, res) = match l.kind {
                LocalKind::Param { .. } => (l.ty.clone(), Resolution::Param),
                _ => (l.ty.clone(), Resolution::Local),
            };
            self.out.resolutions.insert(key, res);
            return ty;
        }
        if let Some(t) = self.owner_field(name.text) {
            self.out.resolutions.insert(key, Resolution::OwnerField);
            return t;
        }
        if let Owner::Actor(k) = self.owner {
            if name.text == "self" {
                self.out.resolutions.insert(key, Resolution::Builtin);
                return Ty::Kind(k.to_owned());
            }
            if let Some(t) = builtins::actor_field(name.text) {
                self.out.resolutions.insert(key, Resolution::ActorField);
                return t;
            }
        }
        match self.def_name(n) {
            Some(def) => self.def_value(def, name, n.0),
            None => Ty::Unknown,
        }
    }

    /// Resolves a name that is not a local or a field: a declaration or a
    /// built-in; None (after D-UNKNOWN-NAME) or for a built-in.
    pub fn def_name(&mut self, n: NameRef<'a>) -> Option<Def> {
        let name = n.name()?;
        let key = self.key(n.0);
        if let Some(def) = self.syms.def(name.text) {
            self.out.resolutions.insert(key, Resolution::Item(def));
            return Some(def);
        }
        if builtins::value(name.text).is_some() || builtins::CALLABLES.contains(&name.text) {
            self.out.resolutions.insert(key, Resolution::Builtin);
            return None;
        }
        if !self.name_exists(name.text) {
            self.unknown(name);
        }
        None
    }

    pub fn unknown(&mut self, name: Name<'a>) {
        let nearest = self.nearest(name.text);
        self.report(
            Code::UnknownName,
            name.token.start,
            name.token.end(),
            &[("name", name.text), ("nearest", &nearest)],
        );
    }

    /// The value a declaration's name denotes.
    pub fn def_value(&mut self, def: Def, name: Name<'a>, at: Node<'a>) -> Ty {
        let text = name.text.to_owned();
        match def {
            Def::Var | Def::Const => self.syms.global(name.text).cloned().unwrap_or(Ty::Unknown),
            Def::Kind => {
                self.single_kind(name.text, at, &format!("{} used", name.text), None);
                Ty::Kind(text)
            }
            Def::Pool => match self.syms.pools.get(name.text) {
                Some(k) => Ty::Array(Box::new(Ty::Kind((*k).to_owned())), 0),
                None => Ty::Unknown,
            },
            Def::Protocol => Ty::Array(Box::new(Ty::Protocol(text)), 0),
            Def::Table => match self.syms.tables.get(name.text) {
                Some(r) if self.syms.records.contains_key(r) => {
                    Ty::Array(Box::new(Ty::Record((*r).to_owned())), 0)
                }
                _ => Ty::Unknown,
            },
            Def::Asset(k) => Ty::Asset(k),
            _ => Ty::Unknown,
        }
    }

    fn binary(&mut self, b: BinExpr<'a>) -> Ty {
        let l = b.lhs().map_or(Ty::Unknown, |e| self.expr(e));
        // `K.alive && …`: the right side runs only where the left holds.
        let guards = self.guarded.len();
        if let (Some(BinOp::And), Some(lhs)) = (b.op(), b.lhs()) {
            self.collect_guards(lhs);
        }
        let r = b.rhs().map_or(Ty::Unknown, |e| self.expr(e));
        self.guarded.truncate(guards);
        let Some(op) = b.op() else {
            return Ty::Unknown;
        };
        let arith_op = match op {
            BinOp::Add => Arith::Add,
            BinOp::Sub => Arith::Sub,
            BinOp::Mul => Arith::Mul,
            BinOp::Div => Arith::Div,
            BinOp::Rem => Arith::Rem,
            BinOp::BitAnd | BinOp::BitOr | BinOp::BitXor => Arith::Bit,
            BinOp::SatAdd | BinOp::SatSub => Arith::Saturating,
            BinOp::Shl | BinOp::Shr => return l,
            BinOp::Range | BinOp::RangeIncl => return Ty::Unknown,
            _ => {
                // Comparisons and logic; mixing widths is checked in the
                // common type all the same.
                if op.is_comparison() {
                    self.mixed(b, &l, &r, Arith::Add);
                }
                return Ty::Bool;
            }
        };
        self.mixed(b, &l, &r, arith_op)
    }

    /// The common type of `l op r`, reporting D-MIXED-WIDTH.
    fn mixed(&mut self, b: BinExpr<'a>, l: &Ty, r: &Ty, op: Arith) -> Ty {
        match arith(op, l, r) {
            Ok(t) => t,
            Err(ArithError::MixedWidth { int, fixed }) => {
                let (lhs, rhs) = (b.lhs(), b.rhs());
                let text = |e: Option<Expr<'a>>| e.map_or("", |e| e.syntax().text());
                let int_first = matches!(l, Ty::Int(_));
                let (a, bb) = if int_first {
                    (text(lhs), text(rhs))
                } else {
                    (text(rhs), text(lhs))
                };
                let fixed_name = fixed.to_string();
                let range = if fixed == Ty::Fx {
                    "±127.996"
                } else {
                    "±32,767.996"
                };
                let op_text = b.op_token().map_or("", |t| t.text(b.0.source));
                self.report_at(
                    Code::MixedWidth,
                    b.0,
                    &[
                        ("a_ty", &int.to_string()),
                        ("a", a),
                        ("b_ty", &fixed_name),
                        ("b", bb),
                        ("range", range),
                        ("op", op_text),
                    ],
                );
                Ty::Unknown
            }
        }
    }

    /// Types a call: a statement's callee is a place, an expression's an
    /// expression.
    pub fn call(
        &mut self,
        node: Node<'a>,
        place: Option<Place<'a>>,
        callee: Option<Expr<'a>>,
        args: Vec<Arg<'a>>,
    ) -> Ty {
        let arg_types: Vec<Ty> = args.iter().map(|a| self.arg(*a)).collect();
        // The callee's single name, when it is one.
        let name: Option<Name<'a>> = match (place, callee) {
            (Some(p), _) if p.segments().is_empty() => p.base(),
            (Some(p), _) => {
                if let Some(base) = p.base()
                    && !self.name_exists(base.text)
                {
                    self.unknown(base);
                }
                return Ty::Unknown;
            }
            (None, Some(Expr::Name(n))) => n.name(),
            (None, Some(e)) => {
                if let Expr::Field(f) = e
                    && let Some(Expr::Name(n)) = f.base()
                {
                    if self.local(n.name().map_or("", |w| w.text)).is_none() {
                        self.def_name(n);
                    }
                } else {
                    self.expr(e);
                }
                return Ty::Unknown;
            }
            _ => None,
        };
        let Some(name) = name else {
            return Ty::Unknown;
        };
        if self.local(name.text).is_some() || self.owner_field(name.text).is_some() {
            return Ty::Unknown;
        }
        match self.syms.def(name.text) {
            Some(def) if def.is_callable() => {
                self.exclusivity(node, name.text, &args);
                self.syms
                    .callable(name.text)
                    .map_or(Ty::Unknown, |c| c.ret.clone())
            }
            Some(Def::Record) => Ty::Record(name.text.to_owned()),
            Some(_) => Ty::Unknown,
            None if builtins::CALLABLES.contains(&name.text) => {
                builtins::call_type(name.text, &arg_types)
            }
            None if !self.syms.payload_variants(name.text).is_empty() => Ty::Unknown,
            None => {
                self.unknown(name);
                Ty::Unknown
            }
        }
    }

    fn arg(&mut self, a: Arg<'a>) -> Ty {
        if let Some(p) = a.place() {
            return self.place(p, false);
        }
        a.value().map_or(Ty::Unknown, |v| self.expr(v))
    }

    /// `spawn K(…) in pool`: the kind must exist; the result may be none.
    pub fn spawn(&mut self, _node: Node<'a>, kind: Option<Name<'a>>, args: Vec<Arg<'a>>) -> Ty {
        for a in &args {
            self.arg(*a);
        }
        let Some(kind) = kind else {
            return Ty::Unknown;
        };
        if self.syms.def(kind.text) != Some(Def::Kind) {
            self.unknown(kind);
            return Ty::Unknown;
        }
        self.spawned.push(kind.text);
        Ty::Optional(Box::new(Ty::Kind(kind.text.to_owned())))
    }
}

/// The value of an integer literal: decimal, `0x…` or `0b…`.
fn parse_int(text: &str) -> Option<i64> {
    let t = text.replace('_', "");
    if let Some(h) = t.strip_prefix("0x").or_else(|| t.strip_prefix("0X")) {
        i64::from_str_radix(h, 16).ok()
    } else if let Some(b) = t.strip_prefix("0b").or_else(|| t.strip_prefix("0B")) {
        i64::from_str_radix(b, 2).ok()
    } else {
        t.parse().ok()
    }
}
