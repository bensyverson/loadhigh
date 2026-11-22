//! Checks of a statement form's typed parts, moved here from the walk
//! over the CST (design part 12 ▸ Where the checks no judge owns live,
//! Revision 79; question 428 (c)), each with the walk's wording and span
//! and reported as a moved check is (moved_checks.rs ▸ report_moved).

use ldh_diag::Code;
use ldh_ir::ast::{Expr as Typed, ExprKind as TKind, Origin};

use crate::core_lang::resolve::Res;
use crate::core_lang::tree::ExprKind as CKind;
use crate::symbols::Def;

use super::Elab;

impl<'a> Elab<'a, '_> {
    /// D-TARGETS-SHAPE for each field `menu targets` reads that the
    /// records of `list` lack (wait_forms.rs ▸ missing_target_fields), at
    /// the list as written in `src`, the `MenuSrc` node, parentheses and
    /// all (review rv81 F4), else at the typed list.
    /// A list that is no array of records (04 §9) takes the second
    /// wording, naming what it is (08 Revision 1388); one whose typing
    /// failed is left to its own error.
    #[inline(never)]
    pub(super) fn targets_shape(&mut self, list: &Typed, src: Option<ldh_syntax::ast::Node<'_>>) {
        let at = self.targets_at(list, src);
        let ty = self.decls.old(&list.ty);
        let Some((record, missing)) =
            crate::wait_forms::missing_target_fields(&ty, self.decls.syms)
        else {
            if let Some(got) = self.not_target_list(&list.ty) {
                let text = self.text(at);
                // The catalog's remedy names a record's missing field; this
                // list has no record to give one.
                let d = self
                    .catalog_also(
                        Code::TargetsShape,
                        at,
                        &[("list", text), ("got", &got), ("field", "hp"), ("ty", "u8")],
                    )
                    .with_remedy(
                        "make it an array of records with name: text and hp: u8, or build the menu from texts",
                    );
                self.report_moved(vec![d]);
            }
            return;
        };
        let text = self.text(at);
        let diags = missing
            .iter()
            .map(|(field, ty)| {
                self.catalog(
                    Code::TargetsShape,
                    at,
                    &[
                        ("list", text),
                        ("record", record),
                        ("field", field),
                        ("ty", ty),
                    ],
                )
            })
            .collect();
        self.report_moved(diags);
    }

    /// What a `menu targets` list of type `t` is, where it is no array of
    /// records: `a pool of Bat`, `an array of u8`, `of type u8`. None for
    /// an array of records, or a type whose typing failed.
    fn not_target_list(&self, t: &ldh_ir::ast::Type) -> Option<String> {
        use ldh_ir::ast::Type;
        fn failed(t: &Type) -> bool {
            match t {
                Type::Error => true,
                Type::Array(t, _) | Type::Ring(t, _) | Type::Optional(t) => failed(t),
                _ => false,
            }
        }
        Some(match t {
            _ if failed(t) => return None,
            Type::Array(elem, _) if matches!(**elem, Type::Record(_)) => return None,
            Type::Array(elem, _) => format!("an array of {}", self.decls.name(elem)),
            Type::Pool(k) => format!("a pool of {}", self.decls.name(&Type::Kind(*k))),
            Type::ProtocolPool(p) => {
                format!("a pool of {}", self.decls.name(&Type::Protocol(*p)))
            }
            _ => format!("of type {}", self.decls.name(t)),
        })
    }

    /// The list as written in `src`, the `MenuSrc` node, parentheses and
    /// all (review rv81 F4), else the typed list.
    fn targets_at(&self, list: &Typed, src: Option<ldh_syntax::ast::Node<'_>>) -> Origin {
        let written = src
            .and_then(|n| {
                n.children()
                    .find(|c| ldh_syntax::ast::Expr::cast(*c).is_some())
            })
            .map(|n| {
                let (start, end) = n.range();
                self.token_origin(ldh_ir::ast::Span {
                    start: start as u32,
                    end: end as u32,
                })
            });
        written.unwrap_or(list.origin)
    }

    /// D-TYPE-MISMATCH at `at`, the name `name`, which names something of
    /// another kind (`got`: a value's type, else what `name` declares:
    /// asset_names.rs ▸ declared_kind) where `place` (`play`, `music`, `on
    /// hit`) expects `want`. None where what it names is not known.
    #[inline(never)]
    pub(super) fn wrong_kind_rule(
        &mut self,
        (at, name): (Origin, &str),
        got: Option<&ldh_ir::ast::Type>,
        (want, place, remedy): (&str, &str, &str),
    ) -> Option<super::Reported> {
        let got = match got {
            Some(t) => Some(self.decls.old(t))
                .filter(crate::ty::Ty::is_known)
                .map(|t| t.to_string()),
            None => crate::asset_names::declared_kind(self.decls.syms, name),
        }?;
        let d = self
            .catalog(
                Code::TypeMismatch,
                at,
                &[
                    ("want", want),
                    ("place", place),
                    ("got", &got),
                    ("expr", name),
                ],
            )
            .with_remedy(remedy);
        self.report_moved(vec![d]);
        Some(super::Reported::issued())
    }

    /// W-UNREACHABLE at the `else` of the spawn statement or `let … =
    /// spawn … else` at `at` when its spawn is into a declared `recycle`
    /// pool, which no local's or parameter's name hides (recycle.rs).
    #[inline(never)]
    pub(super) fn recycling_else_rule(&mut self, at: Origin) {
        use ldh_syntax::ast::{Expr as SExpr, Stmt as SStmt};
        let node = self
            .cst_node(at)
            .or_else(|| self.cst_node_spanning(at, ldh_syntax::NodeKind::LetStmt));
        let Some(node) = node else {
            return;
        };
        let (spawn, otherwise) = match SStmt::cast(node) {
            Some(SStmt::Spawn(s)) => (s.0, s.else_block()),
            Some(SStmt::Let(l)) => match l.value() {
                Some(SExpr::Spawn(s)) => (s.0, l.else_block()),
                _ => return,
            },
            _ => return,
        };
        let (Some(otherwise), Some(pool)) = (otherwise, crate::recycle::spawn_pool(spawn)) else {
            return;
        };
        // The name must mean the pool where it is written: a local, a loop
        // variable or a parameter of its name hides it, and that spawn is
        // refused (spawns.rs ▸ spawn_into_no_pool; review rv81 F2).
        let span = ldh_ir::ast::Span {
            start: pool.token.start as u32,
            end: (pool.token.start + pool.token.len) as u32,
        };
        let names_pool =
            self.names.by_origin.get(&self.token_origin(span)) == Some(&Res::Item(Def::Pool));
        let recycles = names_pool
            && self
                .decls
                .syms
                .pools
                .get(pool.text)
                .is_some_and(|p| p.recycle)
            && self.pool_param(pool.text).is_none();
        if !recycles {
            return;
        }
        let parse = &self.files[at.file.0 as usize];
        let d = crate::recycle::recycling_else(parse, spawn, otherwise, pool.text);
        self.report_moved(vec![d]);
    }

    /// D-WAIT-ZERO over the `wait` statement at `at` whose count `e`
    /// (typed `count` where it fits a count) is a constant 0: a literal, a
    /// top-level `let` folded to 0, or a fold of literals and such `let`s
    /// (`Z + 0`, `W - 4`), whatever the count's type (wait_counts.rs), as
    /// the walk folded it. The remedy names a count written otherwise than
    /// `0`.
    #[inline(never)]
    pub(super) fn wait_zero_rule(
        &mut self,
        at: Origin,
        e: &crate::core_lang::tree::Expr<'a>,
        count: Option<&Typed>,
    ) {
        // A typed count folds as the target computes it, wrapping in its
        // type (review rv83b F1); a count refused for its type (`Z + 0`
        // with `Z: i8`) has no typed value and folds exactly.
        let typed = count.filter(|c| !matches!(c.ty, ldh_ir::ast::Type::Error));
        let value = match typed {
            Some(c) => match &c.kind {
                TKind::Const(v) => Some(v.raw()),
                _ => self.wrapped_value(c),
            },
            None => self.constant_fold(e, 0),
        };
        if value != Some(0) {
            return;
        }
        let written = self.text(at).strip_prefix("wait").unwrap_or("").trim();
        let d = self.catalog(Code::WaitZero, at, &[]);
        let d = if written == "0" {
            d
        } else {
            d.with_remedy(format!("delete it, or yield: {written} is 0"))
        };
        // `wait 0` waits nothing, so deleting it changes nothing (rulings
        // ▸ Hundred-twenty-first round 2).
        let parse = &self.files[at.file.0 as usize];
        let (start, end) = (at.span.start as usize, at.span.end as usize);
        let d = crate::deletion::delete(d, parse, start, end);
        self.report_moved(vec![d]);
    }

    /// The exact value of `e` where it is made of integer literals and
    /// top-level `let`s const_values.rs folds (a typed integer one, or one
    /// folded to 0), negated and combined by `+ - * / %`, whatever their
    /// types: a count the elaborator refuses for its type is still judged
    /// (`wait Z + 0` with `Z: i8`). `depth` bounds the recursion as the
    /// desugarer's limit does.
    fn constant_fold(&self, e: &crate::core_lang::tree::Expr<'_>, depth: usize) -> Option<i64> {
        use ldh_syntax::ast::{BinOp as B, LitKind, UnOp};
        if depth > crate::expr::MAX_EXPR_DEPTH {
            return None;
        }
        match &e.kind {
            CKind::Lit(LitKind::Int, text) => crate::expr::parse_int(text),
            CKind::Folded(crate::core_lang::tree::Folded::Int(v)) => Some(*v),
            CKind::Name(n)
                if self.names.by_origin.get(&e.origin) == Some(&Res::Item(Def::Const)) =>
            {
                match self.decls.constants.get(n) {
                    Some(v) => Some(*v),
                    None => self.decls.zeros.contains(n).then_some(0),
                }
            }
            CKind::Unary(UnOp::Neg, x) => self.constant_fold(x, depth + 1)?.checked_neg(),
            CKind::Binary(op, l, r) => {
                let (a, b) = (
                    self.constant_fold(l, depth + 1)?,
                    self.constant_fold(r, depth + 1)?,
                );
                match op {
                    B::Add => a.checked_add(b),
                    B::Sub => a.checked_sub(b),
                    B::Mul => a.checked_mul(b),
                    B::Div => a.checked_div(b),
                    B::Rem => a.checked_rem(b),
                    _ => None,
                }
            }
            _ => None,
        }
    }
}
