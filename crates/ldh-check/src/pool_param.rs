//! A pool parameter's type, `into: pool G` (03 ▸ Pool parameters; rulings
//! ▸ Twenty-eighth round 6): the live actors of its kind or protocol, typed
//! as a declared pool is (expr.rs ▸ def_value), so `any(into, it.hp == 1)`
//! types `it` as the element (review rv56 F5). Only a pool stands there:
//! an actor reference or an array of them is D-TYPE-MISMATCH, as the
//! elaborator judges it (review rv59 S1).

use ldh_diag::Code;
use ldh_syntax::ast::{Expr, Name, Node, TypeRef, TypeShape};

use crate::check::Checker;
use crate::symbols::Symbols;
use crate::ty::Ty;

impl Symbols<'_> {
    /// `pool PATH`'s type: an array of unknown length of the kind or
    /// protocol it names; Unknown for a path naming neither, which the
    /// elaborator reports (elab/pool_params.rs).
    pub(crate) fn pool_param_type(&self, path: &[Name<'_>]) -> Ty {
        let [one] = path else {
            return Ty::Unknown;
        };
        match self.named_type(one.text) {
            Some(t @ (Ty::Kind(_) | Ty::Protocol(_))) => Ty::Array(Box::new(t), None),
            _ => Ty::Unknown,
        }
    }
}

/// D-POOL-TYPE-PLACE's remedy for local `name`, which both checkers give:
/// the body already reaches the pool, by its name or its parameter.
pub(crate) fn local_pool_remedy(name: &str) -> String {
    format!("name the pool itself where {name} is used: a pool is passed, never kept")
}

/// D-POOL-TYPE-PLACE's place word for an actor's, a scene's, a record's or
/// a protocol's field and a union variant's payload field, which both
/// checkers give.
pub(crate) const FIELD_PLACE: &str = "field";
/// D-POOL-TYPE-PLACE's place word for a callable's result, named as a
/// returned value's place is (`return of f`).
pub(crate) const RESULT_PLACE: &str = "return of";
/// D-POOL-TYPE-PLACE's place word for a parameter whose type holds pools
/// (`xs: pool Rock[2]`): the pool is its element, not the parameter, which
/// may be `pool P` only (review rv63 S1).
pub(crate) const PARAM_PLACE: &str = "element of parameter";

/// D-POOL-TYPE-PLACE's place for value `n` (from 1) of an `emit` of
/// `event`, as `{place} {name}`: `value 1 of` and `emit E`, as an `emit`'s
/// value is named elsewhere (elab/want.rs ▸ Site::emit), which both
/// checkers give (rulings ▸ Seventy-fifth round 1).
pub(crate) fn emit_place(event: &str, n: usize) -> (String, String) {
    (format!("value {n} of"), format!("emit {event}"))
}

/// D-POOL-TYPE-PLACE's remedy for a pool passed as a value of an `emit`
/// of `event`: its handler reaches the pool by name, as any body does.
pub(crate) fn emit_pool_remedy(event: &str) -> String {
    format!("name the pool itself where {event}'s handler uses it: a pool is passed, never kept")
}

/// The kind or protocol of the pool written type `t` is or holds, as
/// written (`Rock`, `foes.Foe`): `pool PATH` itself, or an array's or a
/// ring's element at any depth (`pool Rock[2]`, `ring<pool Rock, 2>`;
/// review rv63 F1), since where a pool can live is the rule, not how its
/// type was spelled (rulings ▸ Seventieth round 2). None for any other
/// written type. Written as a field, a record member or a result, such a
/// type is D-POOL-TYPE-PLACE whatever its path names, so both checkers
/// judge the shape, not the resolved type.
pub(crate) fn written_pool(t: TypeRef<'_>) -> Option<String> {
    match t.shape() {
        TypeShape::Pool { path } => {
            let words: Vec<&str> = path.iter().map(|w| w.text).collect();
            Some(words.join("."))
        }
        TypeShape::Array { elem, .. } | TypeShape::Ring { elem, .. } => written_pool(elem),
        _ => None,
    }
}

/// The kind or protocol of the pools a parameter's written type `t` holds
/// without being one (`xs: pool Rock[2]`); None for `pool P`, a parameter's
/// own type, and for a type that holds no pool.
pub(crate) fn param_holding_pools(t: TypeRef<'_>) -> Option<String> {
    match t.shape() {
        TypeShape::Pool { .. } => None,
        _ => written_pool(t),
    }
}

/// Whether `t` is a pool's type: the live actors of a kind or protocol,
/// whose number is known only at run time.
pub(crate) fn is_pool(t: &Ty) -> bool {
    matches!(t, Ty::Array(e, None) if matches!(**e, Ty::Kind(_) | Ty::Protocol(_)))
}

/// The names a pool argument `e` can be: itself where it is a name, and
/// through parentheses and either value of an `if` at any depth (`rocks`
/// in `(rocks)` and in `if c { rocks } else { darts }`), each of which
/// both checkers take as a pool argument, so a fact attributed at a call
/// to the pool passed (03 ▸ Pool parameters) is attributed to every pool
/// the argument can be. Iterative, so a chain of `else if`s costs no
/// stack.
pub(crate) fn arg_names(e: Expr<'_>) -> Vec<Node<'_>> {
    let mut out = Vec::new();
    let mut todo = vec![e];
    while let Some(e) = todo.pop() {
        match e {
            Expr::Name(_) => out.push(e.syntax()),
            Expr::Paren(p) => todo.extend(p.inner()),
            Expr::If(i) => todo.extend(i.then_value().into_iter().chain(i.else_value())),
            _ => {}
        }
    }
    out
}

/// The kind or protocol of the pool `t` is or holds as an element, an
/// optional's inner type or a ring's (`[into, into]`): where a pool can
/// live is the rule, not how its type was spelled (rulings ▸ Seventieth
/// round 2; review rv61 F4). None where it holds none.
fn pool_within(t: &Ty) -> Option<&str> {
    match t {
        Ty::Array(e, None) => match &**e {
            Ty::Kind(k) | Ty::Protocol(k) => Some(k),
            _ => None,
        },
        Ty::Array(e, Some(_)) | Ty::Optional(e) | Ty::Ring(e, _) => pool_within(e),
        _ => None,
    }
}

impl<'a> Checker<'a, '_> {
    /// D-POOL-TYPE-PLACE at `binder`, a `let` or `var` (`keyword`) or a
    /// destructuring's component, whose type `ty`, written or inferred, is
    /// or holds a pool ([`pool_within`]): a pool can be a
    /// parameter's type only, so it never outlives the call it was passed
    /// to (03 ▸ Pool parameters; rulings ▸ Seventieth round 2: `let p =
    /// into` is refused as `let p: pool Rock = into` is).
    pub(crate) fn pool_local(&mut self, keyword: &str, binder: Option<Name<'a>>, ty: &Ty) {
        let (Some(b), Some(kind)) = (binder, pool_within(ty)) else {
            return;
        };
        let top = matches!(self.owner, crate::check::Owner::Top);
        let place = if top { keyword } else { "local" };
        let args = [("place", place), ("name", b.text), ("kind", kind)];
        let d = self.diagnostic(Code::PoolTypePlace, b.token.start, b.token.end(), &args);
        let d = if top {
            d
        } else {
            d.with_remedy(local_pool_remedy(b.text))
        };
        self.out.diags.push(d);
    }

    /// D-POOL-TYPE-PLACE where written type `t` of `place` `name` (a field,
    /// at the field's name, or a result, at `t`, from `start` to `end`) is
    /// a pool: a pool can be a parameter's type only (03 ▸ Pool
    /// parameters). Out of line: items.rs's loops call it once a field.
    #[inline(never)]
    pub(crate) fn pool_written(
        &mut self,
        place: &str,
        name: &str,
        (start, end): (usize, usize),
        t: TypeRef<'a>,
    ) {
        let Some(kind) = written_pool(t) else {
            return;
        };
        let args = [("place", place), ("name", name), ("kind", kind.as_str())];
        let d = self.diagnostic(Code::PoolTypePlace, start, end, &args);
        self.out.diags.push(d);
    }

    /// D-POOL-TYPE-PLACE at parameter `name` whose written type `t` holds
    /// pools without being `pool P` ([`param_holding_pools`]), at its name:
    /// a parameter may be `pool P` only (03 ▸ Pool parameters; review rv63
    /// S1).
    #[inline(never)]
    pub(crate) fn pool_param_held(&mut self, name: Name<'a>, t: TypeRef<'a>) {
        let Some(kind) = param_holding_pools(t) else {
            return;
        };
        let args = [
            ("place", PARAM_PLACE),
            ("name", name.text),
            ("kind", kind.as_str()),
        ];
        let (start, end) = (name.token.start, name.token.end());
        let d = self.diagnostic(Code::PoolTypePlace, start, end, &args);
        self.out.diags.push(d);
    }

    /// D-POOL-TYPE-PLACE at each value of an `emit` of `event` (its
    /// arguments `args`, typed `vals`) that is or holds a pool
    /// ([`pool_within`]): the `emit` carries it past the call to a handler
    /// whose binder keeps it (rulings ▸ Seventy-fifth round 1). The
    /// handler's binder is not reported again: one mistake, one diagnostic.
    /// A pair's component that is a pool (`emit E((rocks, 1))`, at any
    /// depth of pairs) is reported at the component, as the elaborator
    /// does (elab/emit_values.rs ▸ pair_pools; review rv66c F3): the pair
    /// has no type of its own here, so it agreed with anything.
    #[inline(never)]
    pub(crate) fn pool_emitted(
        &mut self,
        event: &str,
        args: &[ldh_syntax::ast::Arg<'a>],
        vals: &[crate::events::Value],
    ) {
        for (i, (a, v)) in args.iter().zip(vals).enumerate() {
            let Some(e) = a.value() else { continue };
            let mut at: Vec<(Node<'a>, String)> = self.pair_pools(e);
            if at.is_empty()
                && let crate::events::Value::Typed(t) = v
                && let Some(kind) = pool_within(t)
            {
                at.push((e.syntax(), kind.to_owned()));
            }
            for (n, kind) in at {
                let (place, name) = emit_place(event, i + 1);
                let args = [("place", place.as_str()), ("name", &name), ("kind", &kind)];
                let (start, end) = n.range();
                let d = self
                    .diagnostic(Code::PoolTypePlace, start, end, &args)
                    .with_remedy(emit_pool_remedy(event));
                self.out.diags.push(d);
            }
        }
    }

    /// The components of pair `e` (inside any parentheses), at any depth of
    /// pairs, that are names of a pool (a declared pool or a pool
    /// parameter), each with its pool's kind or protocol, in source order;
    /// none where `e` is no pair.
    pub(crate) fn pair_pools(&self, e: Expr<'a>) -> Vec<(Node<'a>, String)> {
        let mut out = Vec::new();
        let Some(t) = crate::tuples::whole_tuple(e) else {
            return out;
        };
        let mut todo: Vec<Expr<'a>> = t.items().collect();
        todo.reverse();
        while let Some(e) = todo.pop() {
            if let Some(t) = crate::tuples::whole_tuple(e) {
                let mut items: Vec<Expr<'a>> = t.items().collect();
                items.reverse();
                todo.extend(items);
                continue;
            }
            // A name only, as the elaborator reads it without typing it.
            if !matches!(e, Expr::Name(_)) {
                continue;
            }
            let ty = self.out.expr_types.get(&self.key(e.syntax()));
            if let Some(kind) = ty.and_then(pool_within) {
                out.push((e.syntax(), kind.to_owned()));
            }
        }
        out
    }

    /// D-TYPE-MISMATCH where a pool is expected (`want`, a pool
    /// parameter's type) and `got`, the type of value `e`, is a known type
    /// that is no pool; whether it reported. A pool of another kind is
    /// left to check_mismatch, which compares the elements.
    pub(crate) fn no_pool_argument(
        &mut self,
        want: &Ty,
        got: &Ty,
        e: Expr<'a>,
        place: &str,
    ) -> bool {
        if !is_pool(want) || is_pool(got) || matches!(got, Ty::Unknown | Ty::Unit) {
            return false;
        }
        let (start, end) = e.syntax().range();
        let want_text = want.to_string();
        let d = self
            .diagnostic(
                Code::TypeMismatch,
                start,
                end,
                &[
                    ("want", &want_text),
                    ("place", place),
                    ("got", &got.to_string()),
                    ("expr", e.syntax().text()),
                ],
            )
            .with_remedy(format!(
                "write a value of {want_text}, or change the declaration"
            ));
        crate::shadow::judge_site(&mut self.out.diags, d);
        true
    }
}
