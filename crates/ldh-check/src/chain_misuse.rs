//! D-OPTIONAL-RESULT (rulings ▸ Fifty-first round 13; the optional-chaining
//! design ▸ P3): a chain's optional value is used up where it stands, by
//! `if let`, `guard let`, `let … else`, `match`, `??`, `==` or `!=`.
//! Stored, passed, returned, ordered or used in arithmetic, it is refused,
//! one message per misuse, at the chain. Not fixable: the default is the
//! writer's choice.

use ldh_diag::Code;
use ldh_syntax::ast::{BinExpr, BinOp, Expr, Node, Place, PlaceSeg};

use crate::check::Checker;
use crate::ty::Ty;

/// How a chained optional value is used where a plain one is needed.
pub(crate) enum Misuse<'s> {
    /// Stored in the named local, field or global.
    Stored(&'s str),
    /// Passed to the named callable.
    Passed(&'s str),
    Returned,
    /// An operand of this operator.
    Operand(BinOp),
    /// The operand of this unary operator (`!`, `-`, `~`).
    Unary(&'s str),
    /// Converted by `as`.
    Converted,
    /// A subscript's index.
    Index,
    /// A condition: of an `if`, a `while`, an `if` expression, a `wait
    /// until`, an `expect` or a handler's `when`.
    Condition,
    /// A template hole's value, which has no text when none.
    Printed,
    /// Lent with `&` to the named callable.
    Lent(&'s str),
    /// An element of a list literal.
    Element,
    /// A `for` loop's iterable.
    Iterated,
}

impl Misuse<'_> {
    fn words(&self) -> String {
        match self {
            Misuse::Stored(n) => format!("stored in {n}"),
            Misuse::Passed(f) => format!("passed to {f}"),
            Misuse::Returned => "returned".to_owned(),
            Misuse::Operand(op) => operand_words(*op).to_owned(),
            Misuse::Unary("!") => "negated with !".to_owned(),
            Misuse::Unary(op) => format!("an operand of {op}"),
            Misuse::Converted => "converted with as".to_owned(),
            Misuse::Index => "used as an index".to_owned(),
            Misuse::Condition => "used as a condition".to_owned(),
            Misuse::Printed => "printed".to_owned(),
            Misuse::Lent(f) => format!("lent to {f}"),
            Misuse::Element => "put in a list".to_owned(),
            Misuse::Iterated => "iterated over by for".to_owned(),
        }
    }
}

/// What an operand of `op` is said to be.
fn operand_words(op: BinOp) -> &'static str {
    match op {
        BinOp::Add | BinOp::SatAdd | BinOp::WrapAdd => "added",
        BinOp::Sub | BinOp::SatSub | BinOp::WrapSub => "subtracted",
        BinOp::Mul | BinOp::WrapMul => "multiplied",
        BinOp::Div | BinOp::Rem => "divided",
        BinOp::BitAnd => "combined with &",
        BinOp::BitOr => "combined with |",
        BinOp::BitXor => "combined with ^",
        BinOp::Shl | BinOp::Shr => "shifted",
        BinOp::Lt => "compared with <",
        BinOp::Le => "compared with <=",
        BinOp::Gt => "compared with >",
        BinOp::Ge => "compared with >=",
        BinOp::And => "combined with &&",
        BinOp::Or => "combined with ||",
        BinOp::Range | BinOp::RangeIncl => "used as a range bound",
        _ => "used as a plain value",
    }
}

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

/// The default a remedy offers for a value of type `t`, where one reads
/// naturally.
fn default_of(t: &Ty) -> Option<&'static str> {
    match t.numeric() {
        Ty::Int(_) | Ty::IntLit(_) | Ty::Fx | Ty::Px | Ty::FixedLit => Some("0"),
        Ty::Bool => Some("false"),
        Ty::V2 | Ty::Vel2 => Some("(0, 0)"),
        _ => None,
    }
}

/// The name a remedy binds the value of chain `e` to: its last member.
fn bound_name<'a>(e: Expr<'a>) -> &'a str {
    match e {
        Expr::OptField(f) => f.name().map_or("v", |n| n.text),
        Expr::Field(f) => f.name().map_or("v", |n| n.text),
        Expr::Paren(p) => p.inner().map_or("v", bound_name),
        _ => "v",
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
        for (i, item) in l.items().enumerate() {
            match elem {
                // Held to the element type as any stored value is: a
                // literal's range, a narrowing, a mismatch (review rv37
                // F2: `[1.5, 0]` and `[b, 0]` in a `u8[2]` checked clean).
                Some(want) => {
                    let t = self.expr_expecting(item, want);
                    let at = format!("element {i}");
                    self.check_value(want, &t, item, "array", &at, item.syntax());
                }
                None => {
                    let t = self.expr(item);
                    self.optional_result(&t, item, Misuse::Element);
                }
            }
        }
        if elem.is_none() {
            self.none_elements(l);
        }
        Ty::Unknown
    }

    /// D-OPTIONAL-RESULT when `t`, the type of `e`, is a chain's optional
    /// value used as `misuse` says; whether it was.
    #[inline(never)]
    pub(crate) fn optional_result(&mut self, t: &Ty, e: Expr<'a>, misuse: Misuse<'_>) -> bool {
        if !is_chained_value(t) || self.refused_where_held(e) {
            return false;
        }
        let inner = crate::optional_chain::present(t);
        let value = e.syntax().text().trim();
        let name = bound_name(e);
        let default = default_of(inner);
        let (start, end) = e.syntax().range();
        let d = self.diagnostic(
            Code::OptionalResult,
            start,
            end,
            &[
                ("value", value),
                ("use", &misuse.words()),
                ("default", default.unwrap_or("0")),
                ("name", name),
            ],
        );
        let d = match default {
            Some(_) => d,
            None => d.with_remedy(format!("unwrap it: if let {name} = {value} {{ … }}")),
        };
        crate::shadow::judge_site(&mut self.out.diags, d);
        true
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
        self.optional_result(&t, e, Misuse::Condition);
        t
    }

    /// D-OPTIONAL-RESULT when the condition `e`, already typed, is a
    /// chain's optional value: a statement read through its parts (`wait
    /// until`, `expect`).
    #[inline(never)]
    pub(crate) fn typed_condition(&mut self, e: Expr<'a>) {
        let key = self.key(e.syntax());
        if let Some(t) = self.out.expr_types.get(&key).cloned() {
            self.optional_result(&t, e, Misuse::Condition);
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

    /// `&p` lent to `callee` (`n` arguments), where `p` reaches through a
    /// chain (`inc(&b?.hp)`): there is nothing to lend when the chain is
    /// none, so it is D-OPTIONAL-RESULT, remedy the unwrapped lend (review
    /// rv31 F5; question 391, built as refused pending Ben's ruling);
    /// whether it was.
    #[inline(never)]
    pub(crate) fn lent_through_chain(&mut self, callee: &str, n: usize, p: Place<'a>) -> bool {
        if !p
            .segments()
            .iter()
            .any(|s| matches!(s, PlaceSeg::OptField(_)))
        {
            return false;
        }
        let text = p.0.text().trim();
        let Some(at) = text.find("?.") else {
            return false;
        };
        let (base, rest) = (text[..at].trim_end(), &text[at + 2..]);
        let simple = base.chars().all(|c| c.is_alphanumeric() || c == '_');
        // A binder fresh in the item (review rv64b F8).
        let scope = crate::optional_judge::item_scope(self.parse, p.0.range().0);
        let fresh = crate::optional_judge::fresh(scope, "s");
        let (bind, name) = if simple {
            (format!("if let {base}"), base)
        } else {
            (format!("if let {fresh} = {base}"), fresh.as_str())
        };
        let args = if n > 1 { ", …" } else { "" };
        let remedy = format!("unwrap it: {bind} {{ {callee}(&{name}.{rest}{args}) }}");
        let (start, end) = p.0.range();
        let use_words = Misuse::Lent(callee).words();
        let d = self
            .diagnostic(
                Code::OptionalResult,
                start,
                start + (end - start).min(text.len()),
                &[
                    ("value", text),
                    ("use", &use_words),
                    ("default", "0"),
                    ("name", name),
                ],
            )
            .with_remedy(remedy);
        crate::shadow::judge_site(&mut self.out.diags, d);
        true
    }

    /// D-OPTIONAL-UNCHECKED where `e`, typed `got`, is a pool's subscript
    /// or a chain ending in a reference, and stands where `want`, a plain
    /// reference, is expected (`hurt(bs[0])`, `var k: Foe = b?.target`):
    /// it may be none, and never narrows (the optional-chaining design ▸
    /// P4 and P6; review rv31 F4); whether it was. A named optional is the
    /// flow walk's to judge, which may have narrowed it.
    #[inline(never)]
    pub(crate) fn optional_reference_escapes(&mut self, want: &Ty, got: &Ty, e: Expr<'a>) -> bool {
        let plain = matches!(want, Ty::Kind(_) | Ty::Protocol(_));
        if !plain || !matches!(got, Ty::Optional(inner) if inner.is_actor_ref()) {
            return false;
        }
        let mut inner = e;
        while let Expr::Paren(p) = inner {
            match p.inner() {
                Some(i) => inner = i,
                None => return false,
            }
        }
        let subscript = matches!(inner, Expr::Index(_));
        if !subscript && !crate::optional_chain::in_chain(inner) {
            return false;
        }
        let text = e.syntax().text().trim();
        let reason = format!("its type is {got}");
        let initial = match crate::optional_chain::present(got) {
            Ty::Kind(k) | Ty::Protocol(k) => k
                .chars()
                .next()
                .map_or("a".into(), |c| c.to_lowercase().to_string()),
            _ => "a".into(),
        };
        let (start, end) = e.syntax().range();
        // Fresh in the item, so following it shadows nothing (review rv64b
        // F8: `hurt(b.mate?.mate)` named `if let b = …` beside a `b`).
        let scope = crate::optional_judge::item_scope(self.parse, start);
        let binder = crate::optional_judge::fresh(scope, &initial);
        let d = self
            .diagnostic(
                Code::OptionalUnchecked,
                start,
                end,
                &[("name", text), ("reason", &reason)],
            )
            .with_remedy(format!("unwrap it: if let {binder} = {text} {{ … }}"));
        self.out.diags.push(d);
        true
    }

    /// The type local `name` takes from initializer `value`, typed `v`:
    /// Unknown after D-OPTIONAL-RESULT when it is a chain's optional value
    /// or a ring's `T?`, neither of which a local holds (rulings ▸
    /// Seventy-third round 7). With a written type (`typed`) check_value
    /// reports it instead.
    pub(crate) fn stored_untyped(
        &mut self,
        v: Ty,
        value: Option<Expr<'a>>,
        name: Option<&str>,
        typed: bool,
    ) -> Ty {
        match (value, name) {
            (Some(e), Some(n))
                if !typed
                    && (self.ring_result_held(&v, e, n)
                        || self.optional_result(&v, e, Misuse::Stored(n))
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
        let Some(op) = b.op().filter(|op| refuses_optional(*op)) else {
            return false;
        };
        [(b.lhs(), l), (b.rhs(), r)]
            .into_iter()
            .any(|(e, t)| e.is_some_and(|e| self.optional_result(t, e, Misuse::Operand(op))))
    }

    /// [`Self::optional_operand`] for operands given as nodes, as a
    /// compound assignment's place and value are.
    #[inline(never)]
    pub(crate) fn optional_operand_nodes(
        &mut self,
        op: BinOp,
        operands: &[(Option<Node<'a>>, &Ty); 2],
    ) -> bool {
        operands.iter().any(|(n, t)| {
            n.and_then(Expr::cast)
                .is_some_and(|e| self.optional_result(t, e, Misuse::Operand(op)))
        })
    }
}
