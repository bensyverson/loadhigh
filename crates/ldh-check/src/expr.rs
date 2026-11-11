//! Typing expressions and resolving the names in them.

use ldh_syntax::ast::{Arg, Expr, LitKind, Literal, Name, NameRef, Node, Place, UnOp};

use crate::builtins;
use crate::check::{Checker, LocalKind, Owner};
use crate::program::Resolution;
use crate::symbols::Def;
use crate::ty::{IntTy, Ty};

/// How deep a recursion over expressions goes before giving up (Unknown):
/// half the parser's nesting limit of 512, which keeps a debug build's
/// frames within a 2 MiB thread stack.
pub(crate) const MAX_EXPR_DEPTH: usize = 256;

impl<'a> Checker<'a, '_> {
    /// Types `e`, recording its type. An expression nested deeper than
    /// [`MAX_EXPR_DEPTH`] is Unknown, unchecked, so typing stays within the
    /// stack at the parser's nesting limit; the left-nested binary chains
    /// and nested parens the parser accepts that deep are typed in loops
    /// and do not count.
    pub fn expr(&mut self, e: Expr<'a>) -> Ty {
        if self.depth >= MAX_EXPR_DEPTH {
            return Ty::Unknown;
        }
        self.depth += 1;
        let ty = self.expr_inner(e);
        self.depth -= 1;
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
                    (Some(UnOp::Neg), Ty::IntLit(v)) => {
                        v.checked_neg().map_or(Ty::Unknown, Ty::IntLit)
                    }
                    (Some(UnOp::Neg), t @ Ty::Int(IntTy { signed: true, .. })) => t,
                    (Some(UnOp::Neg), Ty::Int(it)) => {
                        if let Some(o) = u.operand() {
                            self.negate_unsigned(u.0, o.syntax(), it);
                        }
                        Ty::Unknown
                    }
                    (Some(UnOp::Neg), t @ (Ty::Fx | Ty::Px | Ty::FixedLit)) => t,
                    (Some(UnOp::BitNot), t @ Ty::Int(_)) => t,
                    (Some(UnOp::BitNot), t) if !crate::binary::takes_bits(&t) => {
                        if let Some(o) = u.operand() {
                            self.not_an_integer("~", o.syntax(), &t);
                        }
                        Ty::Unknown
                    }
                    _ => Ty::Unknown,
                }
            }
            Expr::Cast(c) => {
                if let Some(o) = c.operand() {
                    self.expr(o);
                }
                c.ty().map_or(Ty::Unknown, |t| self.resolve_type(t))
            }
            Expr::Is(i) => self.is_test(i),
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
            Expr::Call(c) => match self.qualified_variant_call(c) {
                Some(t) => t,
                None => self.call(c.0, None, c.callee(), c.args().collect()),
            },
            Expr::Paren(p) => {
                // Nested parens in a loop, not by recursion.
                let mut parens = vec![p];
                while let Some(Expr::Paren(inner)) = parens.last().and_then(|p| p.inner()) {
                    parens.push(inner);
                }
                let innermost = parens.last().and_then(|p| p.inner());
                let ty = innermost.map_or(Ty::Unknown, |i| self.expr(i));
                for p in &parens[1..] {
                    let key = self.key(p.0);
                    self.out.expr_types.insert(key, ty.clone());
                }
                ty
            }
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
            Expr::Rule(r) => self.array_rule(r, &Ty::Unknown),
            Expr::If(i) => {
                // `if K.alive { K.hp } else { 0 }`: the condition guards
                // the then value only.
                let guards = self.guarded.len();
                if let Some(c) = i.cond() {
                    self.expr(c);
                    self.collect_guards(c);
                }
                let a = i.then_value().map_or(Ty::Unknown, |v| self.expr(v));
                self.guarded.truncate(guards);
                let b = i.else_value().map_or(Ty::Unknown, |v| self.expr(v));
                if a == b { a } else { Ty::Unknown }
            }
            Expr::Spawn(s) => self.spawn(s.0, s.kind_name(), s.args().collect()),
            Expr::Await(a) => self.await_form(a.0),
            Expr::SceneMap(_) => Ty::Asset(crate::ty::AssetKind::Map),
            // Reached with no expected type in hand (the contexts that have
            // one type it in implicit.rs): D-ANNOTATION-NEEDED (03 ▸
            // Inference, rule 2).
            Expr::Member(m) => self.member_without_type(m),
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
        // Escapes are read before holes (02 ▸ Literals): `\\` and `\"` are
        // two bytes, and `\u{…}` and `\g{…}` run to their brace.
        while i < bytes.len() {
            match bytes[i] {
                b'\\' => {
                    let braced = matches!(bytes.get(i + 1), Some(b'u' | b'g'))
                        && bytes.get(i + 2) == Some(&b'{');
                    i = match (braced, text[i..].find('}')) {
                        (true, Some(close)) => i + close + 1,
                        _ => i + 2,
                    };
                    continue;
                }
                b'{' => {}
                _ => {
                    i += 1;
                    continue;
                }
            }
            let open = i;
            let Some(close) = text[open..].find('}') else {
                break;
            };
            i = open + close + 1;
            let inner = &text[open + 1..open + close];
            let path = inner.split(':').next().unwrap_or("");
            let simple = !path.is_empty()
                && path.split('.').all(|s| {
                    !s.is_empty() && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
                })
                && !path.as_bytes()[0].is_ascii_digit();
            let head = path.split('.').next().unwrap_or("");
            let start = base + open + 1;
            if simple && !self.name_exists(head) {
                self.report_undeclared(head, start, start + head.len());
            } else if simple && head == path {
                self.hole_type_as_value(head, start);
            } else if !simple {
                self.hole_proc_calls(inner, start);
            }
        }
    }

    pub fn name_exists(&self, name: &str) -> bool {
        self.name_declared(name) || self.own_sprite_look(name)
    }

    /// Whether `name` names something in scope other than a frame or an
    /// animation of the actor's sprite: a local, a field, a built-in or a
    /// declaration, each found before such a frame (rulings ▸ Forty-second
    /// round 4).
    pub fn name_declared(&self, name: &str) -> bool {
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
        self.shadows_frame(name);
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
            // Built-in values read as Unknown until leaf Y4AjbJ types them;
            // `loading` is typed already, as its rules need (03).
            None if name.text == "loading" => Ty::Bool,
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
        // A frame or animation of the actor's sprite, a constant of the
        // sprite as a built-in value is (03 ▸ Asset handles).
        if builtins::value(name.text).is_some()
            || builtins::CALLABLES.contains(&name.text)
            || self.own_sprite_look(name.text)
        {
            self.out.resolutions.insert(key, Resolution::Builtin);
            return None;
        }
        if !self.name_exists(name.text) {
            self.unknown(name);
        }
        None
    }

    pub fn unknown(&mut self, name: Name<'a>) {
        self.report_undeclared(name.text, name.token.start, name.token.end());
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
            // How many of a pool's or a protocol's actors are live is known
            // only at run time.
            Def::Pool => match self.syms.pools.get(name.text) {
                Some(k) => Ty::Array(Box::new(Ty::Kind((*k).to_owned())), None),
                None => Ty::Unknown,
            },
            Def::Protocol => Ty::Array(Box::new(Ty::Protocol(text)), None),
            Def::Table => match self.syms.tables.get(name.text) {
                Some(t) if self.syms.records.contains_key(t.row) => {
                    Ty::Array(Box::new(Ty::Record(t.row.to_owned())), t.rows)
                }
                _ => Ty::Unknown,
            },
            Def::Asset(k) => Ty::Asset(k),
            Def::Enum | Def::Union => self.type_as_value(def, name),
            _ => Ty::Unknown,
        }
    }

    /// Types an `await` (statement or value): an awaited call is typed as
    /// any call, its callee resolved and its arguments checked; a built-in
    /// wait form (`await say "…"`) through its parts.
    pub fn await_form(&mut self, n: Node<'a>) -> Ty {
        let Some(w) = n.child(ldh_syntax::NodeKind::WaitExpr) else {
            self.descend(n);
            return Ty::Unknown;
        };
        let Some(place) = w.child(ldh_syntax::NodeKind::Place) else {
            self.descend(w);
            return Ty::Unknown;
        };
        let args: Vec<Arg<'a>> = w
            .child(ldh_syntax::NodeKind::Args)
            .into_iter()
            .flat_map(|a| a.children().filter_map(Arg::cast))
            .collect();
        self.call(w, Some(Place(place)), None, args)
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
        let std = self.std_callee(place, callee);
        let single: Option<Name<'a>> = match (place, callee) {
            (Some(p), _) if p.segments().is_empty() => p.base(),
            (None, Some(Expr::Name(n))) => n.name(),
            _ => None,
        };
        let callee_name = match std {
            Some(member) => member.unwrap_or(""),
            None => single.map_or("", |n| n.text),
        };
        let params = Some(callee_name)
            .filter(|n| !n.is_empty())
            .and_then(|n| self.params_of(n));
        // Taken before the arguments are typed, so a `rand` among them
        // does not take this call's expected type.
        let rand_want = if callee_name == "rand" {
            self.rand_want.take()
        } else {
            None
        };
        let arg_types = self.typed_args(callee_name, params.as_deref(), &args);
        let at = place.map(|p| p.0).or(callee.map(|c| c.syntax()));
        if let Some(member) = std {
            return match member {
                Some(q) => self.declared_call(node, at, q, &args),
                None => Ty::Unknown,
            };
        }
        // The callee's single name, when it is one.
        let name: Option<Name<'a>> = match (place, callee) {
            (Some(p), _) if p.segments().is_empty() => p.base(),
            (Some(p), _) => {
                if let Some(base) = p.base()
                    && !self.name_exists(base.text)
                {
                    self.unknown(base);
                }
                self.ring_method_place(p);
                return Ty::Unknown;
            }
            (None, Some(Expr::Name(n))) => n.name(),
            (None, Some(e)) => {
                self.ring_method_expr(e);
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
            Some(def) if def.is_callable() || def == Def::Record => {
                self.declared_call(node, at, name.text, &args)
            }
            Some(_) => Ty::Unknown,
            // One call site for every built-in: each one more in this frame
            // costs the nested-call depth (tests/depth.rs).
            None if builtins::CALLABLES.contains(&name.text) => {
                self.builtin_call(node, name.text, &args, &arg_types, rand_want)
            }
            None => {
                self.unknown(name);
                Ty::Unknown
            }
        }
    }

    /// `spawn K(…) in pool`: the kind must exist; the result may be none.
    /// Its arguments set the kind's fields, typed against them.
    pub fn spawn(&mut self, _node: Node<'a>, kind: Option<Name<'a>>, args: Vec<Arg<'a>>) -> Ty {
        let fields = kind
            .and_then(|k| self.syms.kinds.get(k.text))
            .map(|s| builtins::with_actor_fields(s.fields.clone()));
        let kind_name = kind.map_or("", |k| k.text);
        self.typed_args(kind_name, fields.as_deref(), &args);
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
pub(crate) fn parse_int(text: &str) -> Option<i64> {
    let t = text.replace('_', "");
    if let Some(h) = t.strip_prefix("0x").or_else(|| t.strip_prefix("0X")) {
        i64::from_str_radix(h, 16).ok()
    } else if let Some(b) = t.strip_prefix("0b").or_else(|| t.strip_prefix("0B")) {
        i64::from_str_radix(b, 2).ok()
    } else {
        t.parse().ok()
    }
}
