//! The statements that choose or repeat (design part 12 ▸ Positions):
//! `if` and `guard` with their clauses (a test `Bool`; a `let` clause's
//! value `Nothing`, optional, its binder taking the value type), `match`
//! (the scrutinee `Nothing`, each pattern looked up in its type, a guard
//! `Bool`), `while … max N` and `repeat n` (`Integer`), and `for`, whose
//! form the iterable's type chooses (range, array or ring, pool, protocol,
//! table).

use ldh_ir::ast::{
    Arm as IrArm, Block as IrBlock, Clause as IrClause, ForSource, Mutability, Origin,
    Stmt as IrStmt, StmtKind as SK, Type,
};
use ldh_syntax::ast::BinOp;

use super::super::resolve::Res;
use super::super::stmt::{Arm, ArmBody, Block, Branch, Clause, Pattern, PatternKind};
use super::super::tree::{Expr, ExprKind};
use super::stmts::parser;
use super::{Elab, Reported, Site, Want};
use crate::pattern_rules::PatternAt;
use crate::symbols::Def;

impl<'a> Elab<'a, '_> {
    /// `if` with its branches: one typed `if` per branch, each later branch
    /// alone in the `else` of the one before.
    #[inline(never)]
    pub(super) fn if_stmt(
        &mut self,
        at: Origin,
        branches: &[Branch<'a>],
        else_block: Option<&Block<'a>>,
    ) -> Result<Box<SK>, Reported> {
        let mut done = Vec::new();
        let mut failed = None;
        for b in branches {
            let narrowed = self.frame.narrowed.len();
            let clauses = self.clauses(&b.clauses, "if");
            let then = self.block(&b.block);
            self.unnarrow(narrowed);
            match clauses {
                Ok(c) => done.push((c, then, b.block.origin)),
                Err(why) => failed = Some(why),
            }
        }
        let otherwise = self.opt_block(else_block);
        self.note_early_exit(branches, else_block);
        if let Some(why) = failed {
            return Err(why);
        }
        let mut otherwise = otherwise;
        let mut first = None;
        for (i, (clauses, then, origin)) in done.into_iter().enumerate().rev() {
            let kind = SK::If {
                clauses,
                then,
                otherwise: otherwise.take(),
            };
            if i == 0 {
                first = Some(kind);
            } else {
                otherwise = Some(vec![IrStmt {
                    origin: if i == 0 { at } else { origin },
                    kind,
                }]);
            }
        }
        first.map(Box::new).ok_or_else(parser)
    }

    /// `guard CLAUSES else { … }`: the clauses' narrowings hold after it,
    /// not in its `else`.
    #[inline(never)]
    pub(super) fn guard_stmt(
        &mut self,
        clauses: &[Clause<'a>],
        else_block: Option<&Block<'a>>,
    ) -> Result<SK, Reported> {
        let before = self.frame.narrowed.len();
        let clauses = self.clauses(clauses, "guard");
        let kept = self.frame.narrowed.split_off(before);
        let otherwise = else_block.ok_or_else(parser).map(|b| self.block(b));
        self.frame.narrowed.extend(kept);
        Ok(SK::Guard {
            clauses: clauses?,
            otherwise: otherwise?,
        })
    }

    /// An `if`'s or `guard`'s clauses, in order, each binder bound as met.
    fn clauses(&mut self, clauses: &[Clause<'a>], of: &str) -> Result<Vec<IrClause>, Reported> {
        let mut out = Vec::new();
        let mut failed = None;
        for c in clauses {
            let r = match c {
                Clause::Test(e) => self.condition(e, of).map(IrClause::Test),
                Clause::Let {
                    pattern,
                    value,
                    unwrap_in_place,
                    origin,
                } => self
                    .let_clause(pattern, value.as_ref(), *unwrap_in_place, *origin, of)
                    // A refused clause's binders read Unknown after it
                    // (part 12 ▸ Unknown is poison), not "no type".
                    .inspect_err(|_| self.poison_binders(pattern)),
            };
            match r {
                Ok(c) => out.push(c),
                Err(why) => failed = Some(why),
            }
        }
        match failed {
            Some(why) => Err(why),
            None => Ok(out),
        }
    }

    #[inline(never)]
    pub(super) fn match_stmt(
        &mut self,
        at: Origin,
        scrutinee: Option<&Expr<'a>>,
        arms: &[Arm<'a>],
    ) -> Result<SK, Reported> {
        let s = scrutinee.ok_or_else(parser)?;
        let v = self.synth(s);
        let number = Self::number_literal(&v);
        let scrutinee = match self.typed(v) {
            Ok(t) => t,
            Err(why) => {
                self.arm_rules(arms, None);
                // Unknown is poison only for what follows from it (part
                // 12): each arm is still judged, its binders Unknown, and an
                // `emit` in it still seen by the event inference (leaf
                // K0cXUh).
                for arm in arms {
                    self.unknown_arm(arm);
                }
                return Err(why);
            }
        };
        self.exhaustive_rule(at, &scrutinee.ty);
        self.arm_rules(arms, Some(&scrutinee.ty));
        self.none_arm_rule(s, &scrutinee.ty, number, arms);
        let mut out = Vec::new();
        let mut failed = None;
        for arm in arms {
            match self.arm(arm, &scrutinee.ty) {
                Ok(a) => out.push(a),
                Err(why) => failed = Some(why),
            }
        }
        match failed {
            Some(why) => Err(why),
            None => Ok(SK::Match {
                scrutinee,
                arms: out,
            }),
        }
    }

    /// The pattern rules on each arm's pattern, matched against the
    /// scrutinee's type `ty` (None: Unknown).
    #[inline(never)]
    fn arm_rules(&mut self, arms: &[Arm<'a>], ty: Option<&Type>) {
        for arm in arms {
            if let Some(p) = &arm.pattern {
                self.pattern_rules(p.origin, ty, PatternAt::Matching, "match");
            }
        }
    }

    /// An arm of a `match` whose scrutinee has no type: its binders read
    /// Unknown, its guard and body are judged.
    fn unknown_arm(&mut self, arm: &Arm<'a>) {
        if let Some(p) = &arm.pattern {
            self.poison_binders(p);
        }
        if let Some(g) = &arm.guard {
            let _ = self.condition(g, "match");
        }
        let _ = match &arm.body {
            ArmBody::Block(b) => Ok(self.block(b)),
            ArmBody::Value(v) => self.arm_value(v),
            ArmBody::Missing => Err(parser()),
        };
    }

    fn arm(&mut self, arm: &Arm<'a>, ty: &Type) -> Result<IrArm, Reported> {
        let pattern = arm.pattern.as_ref().ok_or_else(parser)?;
        let pattern = self.pattern(pattern, matched_type(pattern, ty), "match");
        let guard = arm
            .guard
            .as_ref()
            .map(|g| self.condition(g, "match"))
            .transpose();
        let body = match &arm.body {
            ArmBody::Block(b) => Ok(self.block(b)),
            ArmBody::Value(v) => self.arm_value(v),
            ArmBody::Missing => Err(parser()),
        };
        Ok(IrArm {
            origin: arm.origin,
            pattern: pattern?,
            guard: guard?,
            body: body?,
        })
    }

    /// An arm written as one expression, its value dropped: a call, a
    /// spawn or an `await` is that statement; any other expression is pure
    /// (04:100, D-PROC-IN-EXPRESSION), so dropping it runs nothing, and it
    /// is typed only for its diagnostics.
    fn arm_value(&mut self, v: &Expr<'a>) -> Result<IrBlock, Reported> {
        // A parenthesized arm, `.a => (p())`, is a value, not a statement
        // (the walk's statement_expr; review rv84a F3): the Core drops the
        // parentheses, so the call keeps the arm's origin.
        let statement = (self.parenthesized_origin(v.origin) == v.origin).then_some(v.origin);
        let outer = std::mem::replace(&mut self.arm_statement, statement);
        let e = self.synth(v);
        self.arm_statement = outer;
        let e = self.typed(e)?;
        let kind = match e.kind {
            ldh_ir::ast::ExprKind::Call(call) => self.call_statement(call, v.origin)?,
            ldh_ir::ast::ExprKind::Spawn(spawn) => SK::Spawn {
                spawn,
                otherwise: None,
            },
            ldh_ir::ast::ExprKind::Await(w) => SK::Await(*w),
            // A call whose argument was refused (calls.rs ▸ declared_call).
            ldh_ir::ast::ExprKind::Error => return Err(Reported::issued()),
            _ => return Ok(Vec::new()),
        };
        Ok(vec![IrStmt {
            origin: v.origin,
            kind,
        }])
    }

    #[inline(never)]
    pub(super) fn while_stmt(
        &mut self,
        cond: &Expr<'a>,
        max: Option<&Expr<'a>>,
        body: &Block<'a>,
    ) -> Result<Box<SK>, Reported> {
        let cond = self.condition(cond, "while");
        let max = max
            .map(|m| self.checked(m, Want::Integer(Site::count("while … max"))))
            .transpose();
        let body = self.block(body);
        Ok(Box::new(SK::While {
            cond: cond?,
            max: max?,
            body,
        }))
    }

    #[inline(never)]
    pub(super) fn repeat_stmt(
        &mut self,
        count: Option<&Expr<'a>>,
        body: &Block<'a>,
    ) -> Result<Box<SK>, Reported> {
        let count = count
            .ok_or_else(parser)
            .and_then(|c| self.checked(c, Want::Integer(Site::count("repeat"))));
        let body = self.block(body);
        Ok(Box::new(SK::Repeat {
            count: count?,
            body,
        }))
    }

    #[inline(never)]
    pub(super) fn for_stmt(
        &mut self,
        at: Origin,
        pattern: Option<&Pattern<'a>>,
        iterable: Option<&Expr<'a>>,
        body: &Block<'a>,
    ) -> Result<Box<SK>, Reported> {
        let it = iterable.ok_or_else(parser)?;
        let pattern = pattern.ok_or_else(parser)?;
        // The pattern rules run where the element's type is known, before
        // binding (for_source); a refused iterable leaves them Unknown.
        let mut ruled = false;
        let source = self.for_source(at, pattern, it, &mut ruled);
        if !ruled {
            self.for_pattern_rules(pattern, None, None);
        }
        let source = source.inspect_err(|_| self.poison_binders(pattern));
        let body = self.block(body);
        Ok(Box::new(SK::For {
            source: source?,
            body,
        }))
    }

    /// The `for` form `it`'s type chooses, its binders bound, the pattern
    /// rules run against its element first (`ruled` then true).
    fn for_source(
        &mut self,
        at: Origin,
        p: &Pattern<'a>,
        it: &Expr<'a>,
        ruled: &mut bool,
    ) -> Result<ForSource, Reported> {
        if let ExprKind::Binary(op @ (BinOp::Range | BinOp::RangeIncl), lo, hi) = &it.kind {
            let Some((from, to)) = self.range(it.origin, *op, lo, hi) else {
                return Err(Reported::issued());
            };
            let ty = Self::range_binder_type(*op, &from, &to);
            *ruled = true;
            self.for_pattern_rules(p, None, Some(&ty));
            let binder = self.bind_one(p, ty, Mutability::Let)?;
            return Ok(ForSource::Range {
                binder,
                from,
                to,
                inclusive: *op == BinOp::RangeIncl,
            });
        }
        if let Some(protocol) = self.protocol_named(it) {
            let protocol = protocol?;
            self.record_protocol_loop(it.origin, protocol);
            *ruled = true;
            self.for_pattern_rules(p, None, Some(&Type::Protocol(protocol)));
            let item = self.bind_one(p, Type::Protocol(protocol), Mutability::Let)?;
            return Ok(ForSource::Protocol { item, protocol });
        }
        if let ExprKind::Name(n) = it.kind
            && let Some(&res @ Res::Item(Def::Table)) = self.names.by_origin.get(&it.origin)
        {
            self.resolved(it.origin, res);
            return self.table_source(p, n, it.origin, ruled);
        }
        let v = self.synth(it);
        let source = self.typed(v)?;
        if self.in_chain(it)
            && let Some(inner) = super::fit_typed::chained_value(&source.ty)
        {
            let inner = inner.clone();
            let mut site = Site::cast("");
            site.misuse = "iterated over by for".to_owned();
            return Err(self.optional_result(source.origin, &inner, &site));
        }
        match source.ty.clone() {
            pool if super::pool_params::pool_member(&pool).is_some() => {
                let member = super::pool_params::pool_member(&pool).unwrap_or(pool);
                // A declared pool's slot is its `Index` (03 ▸ Tables,
                // Revision 170); a pool parameter's, a `u8`.
                let slot = match source.kind {
                    ldh_ir::ast::ExprKind::Name(ldh_ir::ast::Name::Pool(q)) => {
                        self.decls.typed_index(ldh_ir::ast::IndexOf::Pool(q))
                    }
                    _ => None,
                }
                .unwrap_or(Type::U8);
                *ruled = true;
                self.for_pattern_rules(p, Some(&slot), Some(&member));
                let (index, item) = match &p.kind {
                    PatternKind::Tuple(subs) if subs.len() == 2 => {
                        let i = self.bind_one(&subs[0], slot, Mutability::Let)?;
                        (Some(i), self.bind_one(&subs[1], member, Mutability::Let)?)
                    }
                    _ => (None, self.bind_one(p, member, Mutability::Let)?),
                };
                Ok(ForSource::Pool {
                    index,
                    item,
                    pool: source,
                })
            }
            Type::Array(elem, n) | Type::Ring(elem, n) => {
                let ix = match &p.kind {
                    PatternKind::Tuple(subs) if subs.len() == 2 => Some(self.pair_index(it, n)),
                    _ => None,
                };
                *ruled = true;
                self.for_pattern_rules(p, ix.as_ref(), Some(&elem));
                if let Some(kept) = self.pool_binder(p, &elem) {
                    return Err(kept);
                }
                let (index, item) = match &p.kind {
                    PatternKind::Tuple(subs) if subs.len() == 2 => {
                        let ix = ix.unwrap_or_else(|| self.pair_index(it, n));
                        let i = self.bind_one(&subs[0], ix, Mutability::Let)?;
                        (Some(i), self.bind_one(&subs[1], *elem, Mutability::Let)?)
                    }
                    _ => (None, self.bind_one(p, *elem, Mutability::Let)?),
                };
                Ok(ForSource::Elements {
                    index,
                    item,
                    source,
                })
            }
            _ => Err(self.no_sequence(&source, at)),
        }
    }

    /// D-POOL-TYPE-PLACE at `p`'s element binder (`x` of `for x in …` or
    /// `for (i, x) in …`) where the element type `elem` is or holds a pool
    /// (`for x in [into, rocks]`): the binder is a local that keeps it, as
    /// today's checker says (loop_binders.rs ▸ pool_binder; review rv63
    /// F8). A discarded element (`_`) keeps nothing.
    #[inline(never)]
    fn pool_binder(&mut self, p: &Pattern<'a>, elem: &Type) -> Option<Reported> {
        let binder = match &p.kind {
            PatternKind::Tuple(subs) if subs.len() == 2 => &subs[1],
            PatternKind::Tuple(_) => return None,
            _ => p,
        };
        let PatternKind::Name(id) = &binder.kind else {
            return None;
        };
        self.pool_local(binder, id.text, elem)
    }

    /// `for r in t` or `for (k, r) in t`: `k` the table's `Index` (03 ▸
    /// Tables, Revision 170), `r` its row record (expr.rs ▸ a table read
    /// as its rows).
    fn table_source(
        &mut self,
        p: &Pattern<'a>,
        n: &str,
        at: Origin,
        ruled: &mut bool,
    ) -> Result<ForSource, Reported> {
        let Some(t) = self.decls.tables.id(n).map(ldh_ir::ast::TableId) else {
            return Err(self.defect(at, format!("no table {n}")));
        };
        let index = self.decls.typed_index(ldh_ir::ast::IndexOf::Table(t));
        let (Some(index), Some(rec)) = (index, self.decls.row_record(t)) else {
            return Err(self.defect(at, format!("no row type for {n}")));
        };
        let rec = Type::Record(rec);
        *ruled = true;
        self.for_pattern_rules(p, Some(&index), Some(&rec));
        let (row, item) = match &p.kind {
            PatternKind::Tuple(subs) if subs.len() == 2 => {
                let k = self.bind_one(&subs[0], index, Mutability::Let)?;
                (Some(k), self.bind_one(&subs[1], rec, Mutability::Let)?)
            }
            _ => (None, self.bind_one(p, rec, Mutability::Let)?),
        };
        Ok(ForSource::Table {
            row,
            item,
            table: t,
        })
    }

    /// The index binder's type of `for (i, x) in e`: a top-level array's
    /// own `Index`, else the smallest unsigned integer counting `n`
    /// elements (loop_binders.rs ▸ pair_index, plain_index).
    fn pair_index(&self, it: &Expr<'a>, n: u32) -> Type {
        if let ExprKind::Name(name) = it.kind
            && matches!(
                self.names.by_origin.get(&it.origin),
                Some(Res::Item(Def::Var | Def::Const))
            )
            && let Some(t) = self
                .decls
                .syms
                .index_of(name)
                .and_then(|t| self.decls.ty(&t))
        {
            return t;
        }
        if n <= 256 { Type::U8 } else { Type::U16 }
    }
}

/// The type pattern `p` is matched against, the scrutinee being of type
/// `ty`: a chain's optional value is matched by its value (03 ▸ Optional
/// references, Revision 82: `match` uses it up), so a value pattern meets
/// the value type and none matches only `_` or a binder.
fn matched_type<'t>(p: &Pattern<'_>, ty: &'t Type) -> &'t Type {
    match (&p.kind, super::fit_typed::chained_value(ty)) {
        (PatternKind::Wildcard | PatternKind::Name(_) | PatternKind::Temp(_), _)
        | (PatternKind::Keyword("none"), _)
        | (_, None) => ty,
        (_, Some(inner)) => inner,
    }
}
