//! Checks of an expression's typed parts, moved here from the walk over
//! the CST (design part 12 ▸ Where the checks no judge owns live; question
//! 428 (c)), each with the walk's wording and span and reported as a moved
//! check is (moved_checks.rs ▸ report_moved).

use ldh_ir::ast::Origin;
use ldh_syntax::Parse;
use ldh_syntax::TokenKind;

use super::Elab;

/// The bytes `let NAME = ` (or `let NAME: T = `) take before the call at
/// `start..end` of `src`, where that `let` begins its line and `NAME` is
/// not written again before its block closes (in a template too): the
/// edit that keeps the call and drops the binding no read could see
/// (diagnostics audit ▸ Part 1). None for any other shape.
fn unread_let(parse: &Parse, start: usize, end: usize) -> Option<(usize, usize)> {
    let src = parse.source();
    let line = src[..start].rfind('\n').map_or(0, |i| i + 1);
    let head = &src[line..start];
    let from = line + (head.len() - head.trim_start_matches([' ', '\t']).len());
    let rest = head.trim_start_matches([' ', '\t']).strip_prefix("let")?;
    let rest = rest.strip_prefix([' ', '\t'])?.trim_start();
    let word = |b: u8| b.is_ascii_alphanumeric() || b == b'_';
    let n = rest.bytes().take_while(|&b| word(b)).count();
    let name = &rest[..n];
    let after = rest[n..].trim_start();
    let typed = after
        .strip_prefix(':')
        .map(|t| t.split_once('=').map(|x| x.1));
    let tail = match typed {
        Some(Some(t)) => t,
        Some(None) => return None,
        None => after.strip_prefix('=')?,
    };
    if n == 0 || name == "mut" || !tail.trim().is_empty() {
        return None;
    }
    // The rest of the block, read from the tokens so a brace in a comment
    // or a string does not end it: up to the `}` that closes it.
    let tokens: Vec<_> = parse
        .root()
        .tokens()
        .into_iter()
        .filter(|t| t.start >= end)
        .collect();
    let mut depth = 0usize;
    let mut read = false;
    for t in &tokens {
        match t.kind {
            TokenKind::LBrace => depth += 1,
            TokenKind::RBrace if depth == 0 => break,
            TokenKind::RBrace => depth -= 1,
            TokenKind::Ident => read |= &src[t.start..t.end()] == name,
            _ => {}
        }
    }
    (!read).then_some((from, start))
}

impl<'a> Elab<'a, '_> {
    /// D-NO-RESULT at `e`, a value of no result (`()`) where a value
    /// stands, when it is a call or an `await`, worded with its text, as
    /// the walk reported it (rulings ▸ Forty-sixth round 9; moved here,
    /// question 428 (c)).
    /// Any other such value under a want is a fault reported elsewhere;
    /// with no want, None: it is no value asked for.
    #[inline(never)]
    pub(super) fn no_result(
        &mut self,
        e: &ldh_ir::ast::Expr,
        want: &super::Want,
    ) -> Option<super::Reported> {
        use ldh_ir::ast::ExprKind as K;
        if matches!(e.kind, K::Call(_) | K::ChainCall(_) | K::Await(_)) {
            let text = self.text(e.origin);
            let d = self.catalog(ldh_diag::Code::NoResult, e.origin, &[("call", text)]);
            let parse = &self.files[e.origin.file.0 as usize];
            let src = parse.source();
            let d = match unread_let(
                parse,
                e.origin.span.start as usize,
                e.origin.span.end as usize,
            ) {
                Some((from, to)) => {
                    let span = self.span(
                        e.origin.file.0,
                        ldh_ir::ast::Span {
                            start: from as u32,
                            end: to as u32,
                        },
                    );
                    d.clone()
                        .with_suggestion(span, &src[from..to], "")
                        .unwrap_or(d)
                }
                None => d,
            };
            self.report_moved(vec![d]);
            return Some(super::Reported::issued());
        }
        match want {
            super::Want::Nothing => None,
            _ => Some(self.elsewhere(e.origin, "a value with no result")),
        }
    }

    /// Task `n` called without `await`. One that declares no result is
    /// typed as its call, `()`, so where a value stands it is D-NO-RESULT
    /// alone (rulings ▸ Forty-eighth round 18; fit_typed.rs), and the CST
    /// passes leave out D-TASK-WITHOUT-AWAIT there (effects/callables.rs ▸
    /// call_kind); a call statement of it is theirs
    /// ([`Self::call_statement`]), as is any bare call of a task with a
    /// result.
    pub(super) fn bare_task_call(
        &mut self,
        c: &super::super::tree::Call<'a>,
        n: &str,
    ) -> super::Val {
        let unit = self
            .decls
            .syms
            .callable(n)
            .is_some_and(|s| s.ret == crate::ty::Ty::Unit);
        if unit {
            self.declared_call(c, n, crate::symbols::Def::Task)
        } else {
            self.not_callable(c, "a task called outside await")
        }
    }

    /// `call` standing as a statement (a call statement, a match arm's
    /// whole expression): a task's, outside `await`, is the CST passes'
    /// D-TASK-WITHOUT-AWAIT, since a task is called only under `await`
    /// ([`Self::bare_task_call`]).
    pub(super) fn call_statement(
        &mut self,
        call: ldh_ir::ast::Call,
        at: Origin,
    ) -> Result<ldh_ir::ast::StmtKind, super::Reported> {
        match call.callee {
            ldh_ir::ast::Callee::Task(_) => Err(self.elsewhere(at, "a task called outside await")),
            _ => Ok(ldh_ir::ast::StmtKind::Call(call)),
        }
    }

    /// D-TYPE-AS-VALUE for `sprite.m`, a part's enum named alone where a
    /// value or a place stands (`lead.Hat`), spanning from `at`'s start to
    /// `m`'s end, as the walk spanned it (parts.rs ▸ part_enum_as_value).
    /// None where `m` names no part's enum.
    #[inline(never)]
    pub(super) fn part_enum_as_value(
        &mut self,
        at: Origin,
        sprite: &str,
        m: super::super::tree::Ident<'a>,
    ) -> Option<super::Reported> {
        let span = self.span(
            at.file.0,
            ldh_ir::ast::Span {
                start: at.span.start,
                end: m.span.end,
            },
        );
        let d = crate::parts::part_enum_as_value(self.decls.syms, sprite, m.text, span)?;
        self.report_moved(vec![d]);
        Some(super::Reported::issued())
    }
}
