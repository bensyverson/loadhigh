//! How a D-MIXED-TYPES remedy writes an operand (mixed_types.rs ▸ side,
//! cast_text, leaves): cast whole, or on its leaves, with the parentheses
//! written around it, which the Core drops, put back.

use ldh_ir::ast::{BinaryOp, Conversion, Expr as Typed, ExprKind as TKind, Origin, UnaryOp};
use ldh_syntax::ast::BinOp as SOp;

use super::Elab;

impl Elab<'_, '_> {
    /// An operand as the remedy writes it: cast to `to` where given, on its
    /// leaves where the cast is `lossless`, else whole.
    pub(super) fn side_text(&self, e: &Typed, to: Option<&str>, lossless: bool) -> String {
        match to {
            Some(t) if lossless => self.leaves(e, t, 0),
            Some(t) => self.cast_whole(e, t),
            None => self.text(self.parenthesized_origin(e.origin)).to_owned(),
        }
    }

    /// `e` cast whole to `to`, parenthesized where it is an operation not
    /// written in parentheses.
    pub(super) fn cast_whole(&self, e: &Typed, to: &str) -> String {
        let written = self.parenthesized_origin(e.origin);
        if written != e.origin {
            return format!("({} as {to})", self.text(written));
        }
        let text = self.text(e.origin);
        match &e.kind {
            TKind::Binary { .. } | TKind::Unary { .. } | TKind::If { .. } | TKind::Is { .. } => {
                format!("(({text}) as {to})")
            }
            TKind::Convert {
                conversion: Conversion::Cast { .. },
                ..
            } => format!("(({text}) as {to})"),
            _ if written_cast(e) => format!("(({text}) as {to})"),
            _ => format!("({text} as {to})"),
        }
    }

    /// `e` with each typed leaf cast to `to`, through the operators whose
    /// value the widening does not change (mixed_types.rs ▸ leaves): `+`,
    /// `-`, `*`, `&`, `|`, `^`, `/` and `%` into an integer, and unary
    /// minus. A literal adapts and is written as it stands.
    pub(super) fn leaves(&self, e: &Typed, to: &str, depth: usize) -> String {
        const LEAF_DEPTH: usize = 32;
        if depth >= LEAF_DEPTH {
            return self.cast_whole(e, to);
        }
        let fixed = matches!(to, "fx" | "px");
        // Into written parentheses only around an operation the cast
        // distributes over; `(n +% 1)` and `(-n)` are cast whole, as
        // mixed_types.rs ▸ leaves casts a parenthesized expression.
        let parens = self.paren_depth(e);
        let through = matches!(
            &e.kind,
            TKind::Binary { op: BinaryOp::Arith(op), .. } if distributes(*op, fixed)
        );
        if parens > 0 && !through {
            // Today casts the innermost pair, `(((n) as u16))` for `((n))`.
            let inner = self.text(self.innermost_parens(e));
            let (open, close) = ("(".repeat(parens - 1), ")".repeat(parens - 1));
            return format!("{open}({inner} as {to}){close}");
        }
        let text = match &e.kind {
            TKind::Const(_) if e.origin.cst_key().is_some() && !written_cast(e) => {
                self.text(e.origin).to_owned()
            }
            TKind::Unary {
                op: UnaryOp::Neg,
                operand,
            } => format!("-{}", self.leaves(operand, to, depth + 1)),
            TKind::Binary {
                op: BinaryOp::Arith(op),
                lhs,
                rhs,
                ..
            } if distributes(*op, fixed) => {
                let op_text = self.op_text(SOp::Add, lhs.origin, rhs.origin);
                format!(
                    "{} {op_text} {}",
                    self.leaves(lhs, to, depth + 1),
                    self.leaves(rhs, to, depth + 1)
                )
            }
            _ => return self.cast_whole(e, to),
        };
        format!("{}{text}{}", "(".repeat(parens), ")".repeat(parens))
    }

    /// `o` widened over the parentheses written around it, which the Core
    /// drops (core_lang/stmt.rs ▸ Program::parens): where today's checker,
    /// walking the CST, names or replaces an operand, `(255 + 1)`. The link
    /// is kept, so only the wording and a fix's span change.
    pub(super) fn parenthesized_origin(&self, o: Origin) -> Origin {
        match self.core.and_then(|c| c.parens.get(&(o.file, o.span))) {
            Some(&span) => Origin { span, ..o },
            None => o,
        }
    }

    /// How many pairs of parentheses are written around `e`; a `(` in a
    /// comment is none (review rv55 F5).
    fn paren_depth(&self, e: &Typed) -> usize {
        let w = self.parenthesized_origin(e.origin);
        let src = self.files[e.origin.file.0 as usize].source();
        let (tokens, _) =
            ldh_syntax::lex(&src[w.span.start as usize..e.origin.span.start as usize]);
        tokens
            .iter()
            .filter(|t| t.kind == ldh_syntax::TokenKind::LParen)
            .count()
    }

    /// `e` with the innermost pair of parentheses written around it (`e`
    /// itself where none is).
    fn innermost_parens(&self, e: &Typed) -> Origin {
        use ldh_syntax::TokenKind;
        let w = self.parenthesized_origin(e.origin);
        let src = self.files[e.origin.file.0 as usize].source();
        let (s, e0, e1, w1) = (
            w.span.start as usize,
            e.origin.span.start as usize,
            e.origin.span.end as usize,
            w.span.end as usize,
        );
        let (before, _) = ldh_syntax::lex(&src[s..e0]);
        let (after, _) = ldh_syntax::lex(&src[e1..w1]);
        let open = before.iter().rev().find(|t| t.kind == TokenKind::LParen);
        let close = after.iter().find(|t| t.kind == TokenKind::RParen);
        match (open, close) {
            (Some(o), Some(c)) => {
                let mut span = e.origin.span;
                span.start = (s + o.start) as u32;
                span.end = (e1 + c.end()) as u32;
                Origin { span, ..e.origin }
            }
            _ => e.origin,
        }
    }
}

/// Whether `e` is a cast as written, folded or not: `1 as u8` folds to a
/// constant, a typed leaf the remedy casts, not a literal that adapts
/// (review rv55 F1).
fn written_cast(e: &Typed) -> bool {
    let cast = ldh_syntax::NodeKind::CastExpr as u16;
    matches!(e.origin.link, ldh_ir::ast::Link::Cst(k) if k.0 == cast)
}

/// Whether a cast distributes over `op` (mixed_types.rs ▸ leaves).
fn distributes(op: ldh_tables::BinOp, fixed: bool) -> bool {
    use ldh_tables::BinOp as B;
    match op {
        B::Add | B::Sub | B::Mul | B::BitAnd | B::BitOr | B::BitXor => true,
        B::Div | B::Rem => !fixed,
        _ => false,
    }
}
