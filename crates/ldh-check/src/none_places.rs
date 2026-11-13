//! `none` outside a binary operator where no optional meets it (review
//! rv64b F6): D-TYPE-MISMATCH at each `none`, plain or among an `if`'s
//! literal values, worded as the elaborator words it
//! (elab/none_positions.rs). A unary operand (`-none` a number, `~none` an
//! integer, `!none` a `bool`), a numeric built-in's argument (`abs(none)`
//! a number), `min` or `max` beside a typed argument (its type) or a
//! literal (a number), an array literal's element beside a typed one (its
//! type), and an untyped local's `if` of literals that holds `none` beside
//! a number (each `none` a number in the value of its `if`). Each was
//! accepted: none_operand.rs judged binary operands only.

use ldh_syntax::ast::{Arg, Expr, ListExpr, UnOp};

use crate::check::Checker;
use crate::mismatch::is_none;
use crate::none_operand::{NONE_AS_INTEGER, NONE_AS_NUMBER, NONE_IN_LOGIC};
use crate::operand_ifs::unparen;
use crate::ty::Ty;

impl<'a> Checker<'a, '_> {
    /// `op o` where `o` is or holds `none`: each reported; whether any was.
    #[inline(never)]
    pub(crate) fn none_unary(&mut self, op: Option<UnOp>, o: Expr<'a>) -> bool {
        let nones = self.literal_nones(o);
        let (want, place, remedy) = match op {
            Some(UnOp::Not) => ("bool", "operand of !", NONE_IN_LOGIC),
            Some(UnOp::Neg) => ("a number", "operand of -", NONE_AS_NUMBER),
            _ => ("an integer", "operand of ~", NONE_AS_INTEGER),
        };
        for &none in &nones {
            self.none_words(none, (want, place), remedy);
        }
        !nones.is_empty()
    }

    /// A call of built-in `name` (`abs`, `floor`, `ceil`, `round`, `sign`,
    /// or `min` or `max` of two) whose argument is or holds `none`: each
    /// reported, as its argument or beside the other; whether any was.
    #[inline(never)]
    pub(crate) fn none_builtin_args(&mut self, name: &str, args: &[Arg<'a>], tys: &[Ty]) -> bool {
        let values: Vec<Option<Expr<'a>>> = args.iter().map(|a| a.value()).collect();
        match (name, values.as_slice()) {
            ("abs" | "floor" | "ceil" | "round" | "sign", [Some(x)]) => {
                let nones = self.literal_nones(*x);
                let place = format!("argument of {name}");
                for &none in &nones {
                    self.none_words(none, ("a number", &place), NONE_AS_NUMBER);
                }
                !nones.is_empty()
            }
            ("min" | "max", [Some(a), Some(b)]) => {
                let (na, nb) = (self.literal_nones(*a), self.literal_nones(*b));
                let place = format!("operand of {name}");
                // Beside another `none`, the left alone, as under `+`.
                let (nones, partner) = match (na.is_empty(), nb.is_empty()) {
                    (true, true) => return false,
                    (false, _) if !nb.is_empty() && is_none(unparen(*a)) => {
                        (vec![unparen(*a)], None)
                    }
                    (false, _) => (na, Some(1)),
                    (true, false) => (nb, Some(0)),
                };
                let typed = partner
                    .and_then(|i| tys.get(i))
                    .filter(|t| matches!(t.numeric(), Ty::Int(_) | Ty::Fx | Ty::Px));
                for none in nones {
                    match typed {
                        Some(t) => {
                            self.check_mismatch(&t.numeric().clone(), &Ty::Unknown, none, &place);
                        }
                        None => self.none_words(none, ("a number", &place), NONE_AS_NUMBER),
                    }
                }
                true
            }
            _ => false,
        }
    }

    /// List literal `l` with nothing expected, its elements typed: each
    /// `none` among them refused as the one type its typed elements share
    /// (`expected u8 in array element 1`), as the elaborator types such a
    /// list. Nothing where no typed element gives that type.
    #[inline(never)]
    pub(crate) fn none_elements(&mut self, l: ListExpr<'a>) {
        let items: Vec<Expr<'a>> = l.items().collect();
        let mut one: Option<Ty> = None;
        for item in &items {
            if !self.literal_nones(*item).is_empty() {
                continue;
            }
            match self.out.expr_types.get(&self.key(item.syntax())) {
                Some(Ty::IntLit(_) | Ty::FixedLit) => {}
                Some(t) if t.is_known() && one.as_ref().is_none_or(|o| o == t) => {
                    one = Some(t.clone());
                }
                _ => return,
            }
        }
        let Some(t) = one else { return };
        for (i, item) in items.iter().enumerate() {
            for none in self.literal_nones(*item) {
                self.check_mismatch(&t, &Ty::Unknown, none, &format!("array element {i}"));
            }
        }
    }

    /// The initializer `e` of a local with no written type, an `if` of
    /// literals holding `none` beside a number: each `none` refused as a
    /// number in the value of the `if` it stands in (`then value of if`),
    /// as a plain `none` beside a literal is (08 Revision 124); whether
    /// any was. An `if` of nothing but `none`s is left alone.
    #[inline(never)]
    pub(crate) fn none_in_untyped_if(&mut self, e: Expr<'a>) -> bool {
        let e = unparen(e);
        if !self.literal_if(e) {
            return false;
        }
        let arms = self.if_arms(e);
        if arms.iter().all(|(v, _)| is_none(unparen(*v))) {
            return false;
        }
        let mut found = false;
        let mut todo = vec![e];
        while let Some(x) = todo.pop() {
            let Expr::If(i) = unparen(x) else { continue };
            for (v, which) in [(i.then_value(), "then"), (i.else_value(), "else")] {
                let Some(v) = v.map(unparen) else { continue };
                if is_none(v) {
                    let place = format!("{which} value of if");
                    self.none_words(v, ("a number", &place), NONE_AS_NUMBER);
                    found = true;
                } else if matches!(v, Expr::If(_)) {
                    todo.push(v);
                }
            }
        }
        found
    }
}
