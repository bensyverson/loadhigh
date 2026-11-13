//! Typing expressions and resolving the names in them.

use ldh_syntax::ast::{Arg, Expr, LitKind, Literal, Name, NameRef, Node, Place, UnOp};

use crate::builtins;
use crate::check::{Checker, LocalKind, Owner};
use crate::program::Resolution;
use crate::symbols::Def;
use crate::ty::{AssetKind, IntTy, Ty};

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
            self.too_deep(e);
            return Ty::Unknown;
        }
        self.depth += 1;
        let ty = self.expr_inner(e);
        self.depth -= 1;
        if ty == Ty::Unit {
            crate::no_result::no_result(self, e);
        }
        let key = self.key(e.syntax());
        self.out.expr_types.insert(key, ty.clone());
        ty
    }

    /// Types `e` standing as a statement, a match arm's body: [`Self::expr`]
    /// without D-NO-RESULT, since nothing reads its value.
    pub fn statement_expr(&mut self, e: Expr<'a>) -> Ty {
        if self.depth >= MAX_EXPR_DEPTH {
            self.too_deep(e);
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
            Expr::Unary(u) => self.unary(u, e),
            Expr::Cast(c) => self.cast(c),
            Expr::Is(i) => self.is_test(i),
            Expr::Field(f) => self.field(f, f.0.text()),
            Expr::OptField(f) => self.opt_field(f),
            Expr::Coalesce(c) => self.coalesce(c),
            Expr::MapOf(m) => self.map_of(m),
            Expr::Index(i) => self.index_expr(i),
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
            Expr::List(l) => self.list_items(l, None),
            Expr::Rule(r) => self.array_rule(r, &Ty::Unknown),
            Expr::If(i) => self.if_value(i),
            Expr::Spawn(s) => self.spawn(s.0, s.kind_name(), s.args().collect()),
            Expr::Await(a) => self.await_form(a.0),
            Expr::SceneMap(_) => self.scene_map_here(),
            // Reached with no expected type in hand (the contexts that have
            // one type it in implicit.rs): D-ANNOTATION-NEEDED (03 ▸
            // Inference, rule 2).
            Expr::Member(m) => self.member_without_type(m),
        }
    }

    /// `if c { a } else { b }` as a value. `if K.alive { K.hp } else { 0
    /// }`: the condition guards the then value only. A branch that is a
    /// chain's optional value makes the whole optional, so where it goes
    /// D-OPTIONAL-RESULT follows it (review rv31 F3). Out of line, so the
    /// expression walk's frame stays small (tests/depth.rs).
    #[inline(never)]
    fn if_value(&mut self, i: ldh_syntax::ast::IfExpr<'a>) -> Ty {
        let guards = self.guarded.len();
        if let Some(c) = i.cond() {
            self.condition(c);
            self.collect_guards(c);
        }
        let a = i.then_value().map_or(Ty::Unknown, |v| self.expr(v));
        self.guarded.truncate(guards);
        let b = i.else_value().map_or(Ty::Unknown, |v| self.expr(v));
        let none = |v: Option<Expr<'a>>| {
            v.map(crate::operand_ifs::unparen)
                .is_some_and(crate::mismatch::is_none)
        };
        crate::chain_misuse::if_meet(a, b, (none(i.then_value()), none(i.else_value())))
    }

    /// `!e`, `-e` or `~e`, `e` (the whole expression). A chain's optional
    /// value is no operand of any (review rv31 F3). Out of line, so the
    /// expression walk's frame stays small (tests/depth.rs).
    #[inline(never)]
    fn unary(&mut self, u: ldh_syntax::ast::UnaryExpr<'a>, e: Expr<'a>) -> Ty {
        let t = u.operand().map_or(Ty::Unknown, |o| self.expr(o));
        if let Some(o) = u.operand() {
            if self.none_unary(u.op(), o) {
                return Ty::Unknown;
            }
            let op = match u.op() {
                Some(UnOp::Not) => "!",
                Some(UnOp::Neg) => "-",
                _ => "~",
            };
            if self.optional_result(&t, o, crate::chain_misuse::Misuse::Unary(op)) {
                return Ty::Unknown;
            }
        }
        match (u.op(), t) {
            (Some(UnOp::Not), _) => Ty::Bool,
            (Some(UnOp::Neg), Ty::IntLit(v)) => match v.checked_neg() {
                Some(n) => Ty::IntLit(n),
                None => {
                    self.literal_overflow(e);
                    Ty::Unknown
                }
            },
            (Some(UnOp::Neg), t @ Ty::Int(IntTy { signed: true, .. })) => t,
            // A typed index is its integer to every number rule.
            (Some(UnOp::Neg), t @ (Ty::Int(_) | Ty::Index(..) | Ty::Row(..))) => {
                if let (Some(o), Ty::Int(it)) = (u.operand(), t.numeric()) {
                    self.negate_unsigned(u.0, o.syntax(), *it);
                }
                Ty::Unknown
            }
            (Some(UnOp::Neg), t @ (Ty::Fx | Ty::Px | Ty::FixedLit | Ty::V2 | Ty::Vel2)) => t,
            // A `Dir` negates as its unit `v2` (04 §6; review rv58 F7), so
            // `d = -d` is a `v2` into a `Dir`.
            (Some(UnOp::Neg), Ty::Enum(d)) if d == "Dir" => Ty::V2,
            // On a literal, exact, as unary minus is (04 §6).
            (Some(UnOp::BitNot), Ty::IntLit(v)) => Ty::IntLit(!v),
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

    fn literal(&mut self, l: Literal<'a>) -> Ty {
        match l.kind() {
            // An integer literal no i64 holds is held by no type either, so
            // it stands as i64::MAX, which every type refuses wherever it
            // meets one (review rv40 P2: it was Unknown, and met any type
            // unchecked).
            LitKind::Int => Ty::IntLit(parse_int(l.text()).unwrap_or(i64::MAX)),
            LitKind::Fixed => Ty::FixedLit,
            LitKind::String => {
                self.template(l);
                Ty::Text
            }
            LitKind::True | LitKind::False => Ty::Bool,
            _ => Ty::Unknown,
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
            if l.literal.is_some() {
                self.literal_local_read(name.text);
            }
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
            if let Some(t) = self.own_actor_field(name.text) {
                self.out.resolutions.insert(key, Resolution::ActorField);
                return t;
            }
        }
        match self.def_name(n) {
            Some(def) => self.def_value(def, name, n.0),
            // A built-in value has its type where the design states one
            // (builtins.rs ▸ builtin_value); a frame or an animation of the
            // actor's sprite is typed by the sprite (looks.rs).
            None => self.builtin_value(name),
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
            Def::Var => self.syms.global(name.text).cloned().unwrap_or(Ty::Unknown),
            Def::Const => self.const_type(name.text),
            Def::Kind => {
                self.single_kind(name.text, at, &format!("{} used", name.text), None);
                Ty::Kind(text)
            }
            // How many of a pool's or a protocol's actors are live is known
            // only at run time.
            Def::Pool => match self.syms.pools.get(name.text) {
                Some(p) => Ty::Array(Box::new(Ty::Kind(p.kind.to_owned())), None),
                None => Ty::Unknown,
            },
            Def::Protocol => Ty::Array(Box::new(Ty::Protocol(text)), None),
            Def::Table => match self.syms.tables.get(name.text) {
                Some(t) if self.syms.records.contains_key(t.row) => {
                    Ty::Array(Box::new(Ty::Record(t.row.to_owned())), t.rows)
                }
                _ => Ty::Unknown,
            },
            Def::Asset(AssetKind::Map) => self.map_name_ty(name.text),
            Def::Asset(k) => Ty::Asset(k),
            Def::Enum | Def::Union => self.type_as_value(def, name),
            Def::Imported => self.imported_value(name),
            Def::Module => self.module_as_value(name),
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
            return self.wait_form(w);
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
            (None, Some(e)) => return self.method_call(e),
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

    /// `spawn K(…) in pool`: the kind must exist; the result may be none,
    /// except in a `recycle` pool, whose spawn cannot fail (04 §3 ▸
    /// Recycling pools). Its arguments set the kind's fields, typed
    /// against them. `spawn P(…) in into`, `into` a pool parameter of
    /// protocol `P`, sets `P`'s fields and the root `Actor`'s, and is a `P?`
    /// whatever pool is passed (03 ▸ Pool parameters).
    pub fn spawn(&mut self, node: Node<'a>, kind: Option<Name<'a>>, args: Vec<Arg<'a>>) -> Ty {
        let protocol = kind.filter(|k| self.spawns_protocol(node, k.text));
        let fields = match protocol {
            // The root protocol's fields are the actor fields alone.
            Some(p) => Some(self.syms.protocols.get(p.text).cloned().unwrap_or_default()),
            None => kind
                .and_then(|k| self.syms.kinds.get(k.text))
                .map(|s| s.fields.clone()),
        }
        .map(builtins::with_actor_fields);
        let kind_name = kind.map_or("", |k| k.text);
        self.typed_args(kind_name, fields.as_deref(), &args);
        let Some(kind) = kind else {
            return Ty::Unknown;
        };
        if protocol.is_some() {
            return Ty::Optional(Box::new(Ty::Protocol(kind.text.to_owned())));
        }
        if self.syms.def(kind.text) != Some(Def::Kind) {
            self.unknown(kind);
            return Ty::Unknown;
        }
        self.spawned.push(kind.text);
        let ty = Ty::Kind(kind.text.to_owned());
        if self.recycling_pool(node).is_some() {
            ty
        } else {
            Ty::Optional(Box::new(ty))
        }
    }

    /// Whether spawn `node` of `name` is `spawn P(…) in into` with `P` a
    /// protocol and `into` a pool parameter (or local) of that protocol:
    /// `Actor`, the root protocol, for `pool Actor`.
    fn spawns_protocol(&self, node: Node<'a>, name: &str) -> bool {
        let root = name == "Actor" && self.syms.def(name).is_none();
        if !root && self.syms.def(name) != Some(Def::Protocol) {
            return false;
        }
        let mut words = node.words().skip(2);
        let Some(pool) = words.next().filter(|w| w.text == "in").and(words.next()) else {
            return false;
        };
        matches!(
            self.local(pool.text).map(|l| &l.ty),
            Some(Ty::Array(e, None)) if matches!(&**e, Ty::Protocol(p) if p == name)
        )
    }

    /// The pool spawn `node` names, `spawn K in P`, where it is a declared
    /// `recycle` pool: the spawn cannot fail. None for a pool parameter,
    /// whose spawn may (04 §3: "a spawn through a pool parameter is still a
    /// `P?`").
    pub(crate) fn recycling_pool(&self, node: Node<'a>) -> Option<Name<'a>> {
        let mut words = node.words().skip(2);
        words.next().filter(|w| w.text == "in")?;
        let pool = words.next()?;
        let declared = self.syms.def(pool.text) == Some(Def::Pool);
        let recycles = self.syms.pools.get(pool.text).is_some_and(|p| p.recycle);
        (declared && recycles && self.local(pool.text).is_none()).then_some(pool)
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
