//! D-PROC-IN-EXPRESSION, with the fix that hoists the call into a `let` on
//! the line before its statement (03 ▸ Where a proc may be called).
//!
//! A fix must never change meaning (08 ▸ Style guide 5), so the fix is
//! withheld, and the diagnostic kept, wherever the hoisted call would run
//! when, as often, or in an order the original would not: where it runs
//! conditionally or repeatedly within its statement (site.rs ▸ Site), and
//! where something the statement evaluates before the call reads what the
//! call writes, writes what it reads or writes, or has effects the checker
//! cannot see (site.rs ▸ reorders).
//!
//! The hoisted local takes a name no file of the program spells and no
//! other hoist in the check has taken: a name taken only from the source
//! would let two hoists in one statement bind the same local, the second
//! shadowing the first.

use std::collections::{HashMap, HashSet};

use ldh_diag::{Code, Diagnostic};

use super::body::Body;
use super::callables::{Context, head};
use super::calls::Call;
use super::local::Local;
use super::site::reorders;

/// The hoist's state across one check: the names the program spells and
/// the names hoists have taken, read once, so each diagnostic costs only
/// its own statement.
pub(crate) struct Hoists<'c, 'a> {
    ctx: &'c Context<'c, 'a>,
    /// Every identifier-shaped word of every file.
    used: HashSet<&'a str>,
    /// The next number to try for each first letter.
    next: HashMap<String, usize>,
}

impl<'c, 'a> Hoists<'c, 'a> {
    pub fn new(ctx: &'c Context<'c, 'a>) -> Self {
        let mut used = HashSet::new();
        let mut files = HashSet::new();
        for b in ctx.bodies {
            if files.insert(b.file) {
                used.extend(words(b.parse.source()));
            }
        }
        Hoists {
            ctx,
            used,
            next: HashMap::new(),
        }
    }

    pub fn proc_in_expression(
        &mut self,
        body: &Body<'a>,
        local: &Local<'a>,
        call: &Call<'a>,
    ) -> Diagnostic {
        let text = call.node.text();
        let (start, end) = call.node.range();
        let src = body.parse.source();
        let stmt = call.site.stmt.map(|i| &local.stmts[i]);
        let stmt_range = stmt.map(|s| s.node.range());
        let local_name = self.fresh_name(call.name);
        let expr = stmt_range.map_or(text.to_owned(), |(s, e)| {
            let t = &src[s..e];
            let h = head(t);
            if t.contains('{') {
                format!("{h} {{ … }}")
            } else {
                h
            }
        });
        let d = body.diagnostic(
            Code::ProcInExpression,
            start,
            end,
            &[("call", text), ("expr", &expr), ("local", &local_name)],
        );
        let (Some(stmt), Some((s0, _))) = (stmt, stmt_range) else {
            return d;
        };
        let before = &stmt.events[..call.site.before];
        if call.site.cond || reorders(call, before, &local.calls, |n| self.ctx.callable(n)) {
            return d;
        }
        let line_start = src[..s0].rfind('\n').map_or(0, |i| i + 1);
        let indent = &src[line_start..s0];
        if !indent.chars().all(|c| c == ' ' || c == '\t') {
            return d;
        }
        d.with_fix(
            body.parse.span(s0, s0),
            "",
            format!("let {local_name} = {text}\n{indent}"),
        )
        .and_then(|d| d.with_fix(body.parse.span(start, end), text, local_name.clone()))
        .expect("a hoisting fix")
    }

    /// A name for a hoisted local that no file spells and no hoist has
    /// taken: the callee's first letter, then that letter numbered.
    fn fresh_name(&mut self, callee: &str) -> String {
        let first = callee
            .chars()
            .next()
            .filter(|c| c.is_ascii_alphabetic())
            .map_or("v".to_owned(), |c| c.to_ascii_lowercase().to_string());
        let n = self.next.entry(first.clone()).or_insert(1);
        loop {
            let name = if *n == 1 {
                first.clone()
            } else {
                format!("{first}{n}")
            };
            *n += 1;
            if !self.used.contains(name.as_str()) {
                return name;
            }
        }
    }
}

/// The identifier-shaped words of `src`.
fn words(src: &str) -> impl Iterator<Item = &str> {
    src.split(|c: char| !(c.is_alphanumeric() || c == '_'))
        .filter(|w| !w.is_empty())
}
