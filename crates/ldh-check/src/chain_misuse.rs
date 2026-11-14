//! D-OPTIONAL-RESULT (rulings ▸ Fifty-first round 13; the optional-chaining
//! design ▸ P3): a chain's optional value is used up where it stands, by
//! `if let`, `guard let`, `let … else`, `match`, `??`, `==` or `!=`.
//! Stored, passed, returned, ordered or used in arithmetic, it is refused,
//! one message per misuse, at the chain. Not fixable: the default is the
//! writer's choice.

use ldh_syntax::ast::{BinExpr, BinOp, Expr, Node, Place, PlaceSeg};

use crate::check::Checker;
use crate::ty::Ty;

/// Whether `op` needs a plain operand, so an optional one is refused:
/// every operator but `==` and `!=` (P8). A logic operator takes a `bool`
/// and a range a number, neither of which a chain's value is (review rv31
/// F3).
fn refuses_optional(op: BinOp) -> bool {
    !matches!(op, BinOp::Eq | BinOp::Ne)
}

/// Whether `t` is the optional value a chain ends in: an optional of
/// anything but a reference, a `Dir` (both storable: design ▸ P2), a
/// sprite's frame or animation, or a type the checker does not know.
pub(crate) fn is_chained_value(t: &Ty) -> bool {
    let Ty::Optional(inner) = t else { return false };
    !(inner.is_actor_ref()
        || matches!(&**inner, Ty::Enum(e) if e == "Dir")
        || matches!(&**inner, Ty::Unknown | Ty::Anim(_) | Ty::Frame(_)))
}

/// The type of an `if` expression whose branches are typed `a` and `b`:
/// their type when they agree; a branch that is a chain's optional value
/// makes the whole one, so D-OPTIONAL-RESULT follows it where it goes
/// (review rv31 F3); two map handles meet (map_types.rs ▸ meet: two
/// tilesets' maps as a bare `map`, review rv58 F2); Unknown otherwise.
pub(crate) fn branches(a: Ty, b: Ty) -> Ty {
    if a == b || is_chained_value(&a) {
        a
    } else if is_chained_value(&b) {
        b
    } else if let Some(m) = crate::map_types::meet(&a, &b) {
        m
    } else {
        Ty::Unknown
    }
}

/// The type of an `if` expression with no expected type whose values are
/// typed `a` and `b`, `a_none` and `b_none` saying which is the literal
/// `none` (typed Unknown here): an actor reference beside `none` or beside
/// its own optional meets in the optional, as the elaborator types it (part
/// 12 Revision 35), so the flow walk judges a read through the `if`'s value
/// (review rv66b F2: `let d = if t { c } else { none }` then `d.hp` was
/// clean); [`branches`] otherwise.
pub(crate) fn if_meet(a: Ty, b: Ty, (a_none, b_none): (bool, bool)) -> Ty {
    let optional = |t: Ty| match t {
        Ty::Optional(_) => t,
        t => Ty::Optional(Box::new(t)),
    };
    match (a_none, b_none) {
        (true, false) if b.is_actor_ref() => return optional(b),
        (false, true) if a.is_actor_ref() => return optional(a),
        _ => {}
    }
    match (&a, &b) {
        (Ty::Optional(o), t) | (t, Ty::Optional(o)) if t.is_actor_ref() && **o == *t => {
            optional(t.clone())
        }
        _ => branches(a, b),
    }
}

impl<'a> Checker<'a, '_> {
    /// The type of `e`, already typed, where it is a list literal whose
    /// typed elements share one known type, literals beside them taking it:
    /// that type's array of the list's length, as the elaborator types a
    /// list with nothing expected (elab/constructs.rs ▸ untyped_list). None
    /// for any other `e`, a list of literals alone, or one whose elements
    /// differ. The checker types a list only against an expected array,
    /// so an `emit`'s value and a pool kept in an array local read this
    /// (review rv61 F2, F4).
    pub(crate) fn list_by_elements(&self, e: Expr<'a>) -> Option<Ty> {
        let Expr::List(l) = e else { return None };
        let mut one: Option<Ty> = None;
        let mut n = 0u32;
        for item in l.items() {
            n += 1;
            let nested = self.list_by_elements(item);
            match nested
                .as_ref()
                .or(self.out.expr_types.get(&self.key(item.syntax())))?
            {
                Ty::IntLit(_) | Ty::FixedLit => {}
                t if !t.is_known() || one.as_ref().is_some_and(|o| o != t) => return None,
                t => one = Some(t.clone()),
            }
        }
        Some(Ty::Array(Box::new(one?), Some(n)))
    }

    /// Types list literal `l`'s elements, each against `elem` when the
    /// context gives the list a type: D-OPTIONAL-RESULT for one that is a
    /// chain's optional value (review rv33 F3). Out of line: this runs on
    /// the expression walk (tests/depth.rs).
    #[inline(never)]
    pub(crate) fn list_items(&mut self, l: ldh_syntax::ast::ListExpr<'a>, elem: Option<&Ty>) -> Ty {
        for item in l.items() {
            match elem {
                // Held to the element type as any stored value is: a
                // literal's range, a narrowing, a mismatch (review rv37
                // F2: `[1.5, 0]` and `[b, 0]` in a `u8[2]` checked clean).
                Some(want) => {
                    let t = self.expr_expecting(item, want);
                    self.value_into(want, &t, item);
                }
                None => {
                    let t = self.expr(item);
                    self.optional_result(&t, item);
                }
            }
        }
        Ty::Unknown
    }

    /// Whether `t`, the type of `e`, is a chain's optional value used where
    /// a value is held (the elaborator's D-OPTIONAL-RESULT).
    pub(crate) fn optional_result(&mut self, t: &Ty, e: Expr<'a>) -> bool {
        is_chained_value(t) && !self.refused_where_held(e)
    }

    /// Whether `e` is a local, whose optional value, if it has one, was
    /// refused where the local took it (stored_untyped; D-OPTIONAL-VALUE
    /// for a written `u8?`), so a use of it draws no second report.
    fn refused_where_held(&self, e: Expr<'a>) -> bool {
        matches!(e, Expr::Name(n) if n.name().is_some_and(|w| self.local(w.text).is_some()))
    }

    /// Types condition `e`, refusing a chain's optional value there (`if
    /// b?.alive`: review rv31 F3).
    #[inline(never)]
    pub(crate) fn condition(&mut self, e: Expr<'a>) -> Ty {
        let t = self.expr(e);
        self.optional_result(&t, e);
        t
    }

    /// D-OPTIONAL-RESULT when the condition `e`, already typed, is a
    /// chain's optional value: a statement read through its parts (`wait
    /// until`, `expect`).
    #[inline(never)]
    pub(crate) fn typed_condition(&mut self, e: Expr<'a>) {
        let key = self.key(e.syntax());
        if let Some(t) = self.out.expr_types.get(&key).cloned() {
            self.optional_result(&t, e);
        }
    }

    /// `expect c` or `expect within N: c`, test statement `n`, already
    /// checked: its condition, the last expression, may not be a chain's
    /// optional value.
    #[inline(never)]
    pub(crate) fn expect_condition(&mut self, n: Node<'a>) {
        if n.words().next().map(|w| w.text) == Some("expect")
            && let Some(c) = n.children().filter_map(Expr::cast).last()
        {
            self.typed_condition(c);
        }
    }

    /// Whether `&p` lends through a chain (`inc(&b?.hp)`), which the
    /// elaborator refuses (D-OPTIONAL-RESULT; question 391).
    pub(crate) fn lent_through_chain(&mut self, p: Place<'a>) -> bool {
        p.segments()
            .iter()
            .any(|s| matches!(s, PlaceSeg::OptField(_)))
            && p.0.text().contains("?.")
    }

    /// The type local `name` takes from initializer `value`, typed `v`:
    /// Unknown after D-OPTIONAL-RESULT when it is a chain's optional value
    /// or a ring's `T?`, neither of which a local holds (rulings ▸
    /// Seventy-third round 7). With a written type (`typed`) the elaborator
    /// refuses it instead (D-OPTIONAL-RESULT).
    pub(crate) fn stored_untyped(
        &mut self,
        v: Ty,
        value: Option<Expr<'a>>,
        name: Option<&str>,
        typed: bool,
    ) -> Ty {
        match (value, name) {
            (Some(e), Some(_))
                if !typed
                    && (self.ring_result_held(&v, e)
                        || self.optional_result(&v, e)
                        || self.none_in_untyped_if(e)) =>
            {
                Ty::Unknown
            }
            _ => v,
        }
    }

    /// D-OPTIONAL-RESULT at the first operand of `b`, typed `l` and `r`,
    /// that is a chain's optional value, when `b`'s operator orders or
    /// computes; whether one was.
    #[inline(never)]
    pub(crate) fn optional_operand(&mut self, b: BinExpr<'a>, l: &Ty, r: &Ty) -> bool {
        if !b.op().is_some_and(refuses_optional) {
            return false;
        }
        [(b.lhs(), l), (b.rhs(), r)]
            .into_iter()
            .any(|(e, t)| e.is_some_and(|e| self.optional_result(t, e)))
    }

    /// [`Self::optional_operand`] for operands given as nodes, as a
    /// compound assignment's place and value are.
    #[inline(never)]
    pub(crate) fn optional_operand_nodes(
        &mut self,
        operands: &[(Option<Node<'a>>, &Ty); 2],
    ) -> bool {
        operands.iter().any(|(n, t)| {
            n.and_then(Expr::cast)
                .is_some_and(|e| self.optional_result(t, e))
        })
    }
}
