//! D-PROC-IN-EXPRESSION, with the fix that hoists the call into a `let` on
//! the line before its statement (03 ▸ Where a proc may be called).
//!
//! A fix must never change meaning (08 ▸ Style guide 5), so the fix is
//! withheld, and the diagnostic kept, wherever the hoisted call would run
//! when, as often, or in an order the original would not: where it runs
//! conditionally or repeatedly within its statement (site.rs ▸ Site), and
//! where moving it with its arguments ahead of the rest of the statement
//! could change what anything reads (moves.rs).
//!
//! Every offered fix applied together keeps meaning too. A hoistable call
//! inside the arguments of another hoistable call gets no fix of its own:
//! the outermost one's fix hoists the whole nest, one `let` per call in
//! evaluation order, each inner call replaced by its local. Each inner
//! call moves ahead of everything before it in the statement, which its
//! own check allows, so the nest's order is the original's.
//!
//! The hoisted local takes a name no file of the program spells and no
//! other hoist in the check has taken: a name taken only from the source
//! would let two hoists in one statement bind the same local, the second
//! shadowing the first.
//!
//! Each statement is planned once, linear in its events and calls.

use std::collections::{HashMap, HashSet};

use ldh_diag::{Code, Diagnostic};

use super::body::Body;
use super::callables::{Context, head, is_proc_call};
use super::local::Local;
use super::moves::movable;

/// The longest statement head a message quotes; past it, the head is cut
/// with an ellipsis, so N calls in one long statement cost N short
/// messages, not N copies of the statement.
const HEAD_MAX: usize = 60;

/// The hoist's state across one check: the names the program spells and
/// the names hoists have taken, read once, and the plan of the body whose
/// calls are being reported.
pub(crate) struct Hoists<'c, 'a> {
    ctx: &'c Context<'c, 'a>,
    /// Every identifier-shaped word of every file.
    used: HashSet<&'a str>,
    /// The next number to try for each first letter.
    next: HashMap<String, usize>,
    /// The body planned last, by index, and each of its D-PROC-IN-EXPRESSION
    /// calls' plans, by call index.
    plan: Option<(usize, HashMap<usize, Plan>)>,
}

/// One reported call's message parts and fix.
struct Plan {
    local: String,
    expr: String,
    /// Where the statement starts, and the `let` lines to insert there;
    /// the fix also replaces the call with its local.
    fix: Option<(usize, String)>,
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
            plan: None,
        }
    }

    /// The diagnostic of call `ci` of body `bi`, a proc call inside an
    /// expression.
    pub fn proc_in_expression(
        &mut self,
        bi: usize,
        body: &Body<'a>,
        local: &Local<'a>,
        ci: usize,
    ) -> Diagnostic {
        if self.plan.as_ref().is_none_or(|(b, _)| *b != bi) {
            let plan = self.plan_body(body, local);
            self.plan = Some((bi, plan));
        }
        let call = &local.calls[ci];
        let text = call.node.text();
        let (start, end) = call.node.range();
        let plan = match self.plan.as_mut().and_then(|(_, p)| p.remove(&ci)) {
            Some(p) => p,
            None => Plan {
                local: self.fresh_name(call.name),
                expr: text.to_owned(),
                fix: None,
            },
        };
        let d = body.diagnostic(
            Code::ProcInExpression,
            start,
            end,
            &[("call", text), ("expr", &plan.expr), ("local", &plan.local)],
        );
        let Some((at, lets)) = plan.fix else {
            return d;
        };
        // The call's own span, already computed: a column costs the line
        // up to it, and one long line can hold many calls.
        let span = d.primary.clone();
        d.with_fix(body.parse.span(at, at), "", lets)
            .and_then(|d| d.with_fix(span, text, plan.local.clone()))
            .expect("a hoisting fix")
    }

    /// The plans of every D-PROC-IN-EXPRESSION call of a body, statement
    /// by statement.
    fn plan_body(&mut self, body: &Body<'a>, local: &Local<'a>) -> HashMap<usize, Plan> {
        let reported = |i: usize| {
            let c = &local.calls[i];
            !c.pos.proc_may_stand() && is_proc_call(c)
        };
        let mut by_stmt: HashMap<usize, Vec<usize>> = HashMap::new();
        let mut order = Vec::new();
        for (i, c) in local.calls.iter().enumerate() {
            if let Some(s) = c.site.stmt {
                let calls = by_stmt.entry(s).or_insert_with(|| {
                    order.push(s);
                    Vec::new()
                });
                calls.push(i);
            }
        }
        let mut out = HashMap::new();
        for s in order {
            let calls = &by_stmt[&s];
            if calls.iter().any(|&i| reported(i)) {
                self.plan_stmt(body, local, s, calls, &reported, &mut out);
            }
        }
        out
    }

    /// The plans of statement `s`'s reported calls; `calls` are all its
    /// calls, in walk order.
    fn plan_stmt(
        &mut self,
        body: &Body<'a>,
        local: &Local<'a>,
        s: usize,
        calls: &[usize],
        reported: &impl Fn(usize) -> bool,
        out: &mut HashMap<usize, Plan>,
    ) {
        let src = body.parse.source();
        let stmt = &local.stmts[s];
        let (s0, _) = stmt.node.range();
        let expr = stmt_head(stmt.node.text());
        let line_start = src[..s0].rfind('\n').map_or(0, |i| i + 1);
        let indent = &src[line_start..s0];
        let indent_ok = indent.chars().all(|c| c == ' ' || c == '\t');
        let ctx = self.ctx;
        let can_move = movable(&stmt.events, &local.calls, calls, |n| ctx.callable(n));
        let site = |j: usize| local.calls[calls[j]].site;
        let fixable: Vec<bool> = (0..calls.len())
            .map(|j| reported(calls[j]) && !site(j).cond && can_move[j] && indent_ok)
            .collect();
        // Locals in evaluation order, so the lets read in the order they run.
        let mut by_run: Vec<usize> = (0..calls.len()).filter(|&j| reported(calls[j])).collect();
        by_run.sort_by_key(|&j| site(j).end);
        let mut names: HashMap<usize, String> = HashMap::new();
        for j in by_run {
            names.insert(j, self.fresh_name(local.calls[calls[j]].name));
        }
        // Each fixable call's nearest fixable enclosing call, by a stack of
        // the open calls: walk order puts a call after the calls enclosing
        // it, and its event before theirs.
        let mut folded_into: Vec<Option<usize>> = vec![None; calls.len()];
        let mut kids: Vec<Vec<usize>> = vec![Vec::new(); calls.len()];
        let mut open: Vec<usize> = Vec::new();
        for j in 0..calls.len() {
            while open.last().is_some_and(|&t| site(t).end < site(j).end) {
                open.pop();
            }
            if let Some(&parent) = open.last() {
                folded_into[j] = if fixable[parent] {
                    Some(parent)
                } else {
                    folded_into[parent]
                };
            }
            if fixable[j]
                && let Some(a) = folded_into[j]
            {
                kids[a].push(j);
            }
            open.push(j);
        }
        let range = |j: usize| local.calls[calls[j]].node.range();
        for j in (0..calls.len()).filter(|&j| reported(calls[j])) {
            let fix = (fixable[j] && folded_into[j].is_none()).then(|| {
                let lets = nest_lets(j, &kids, &names, &range, src, indent);
                (s0, lets)
            });
            out.insert(
                calls[j],
                Plan {
                    local: names.remove(&j).expect("a reported call's name"),
                    expr: expr.clone(),
                    fix,
                },
            );
        }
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

/// The `let` lines that hoist call `top` and the calls folded into it,
/// innermost first, each line followed by a line break and `indent`.
fn nest_lets(
    top: usize,
    kids: &[Vec<usize>],
    names: &HashMap<usize, String>,
    range: &impl Fn(usize) -> (usize, usize),
    src: &str,
    indent: &str,
) -> String {
    let mut out = String::new();
    // Post-order without recursion: a call's line after its kids'.
    let mut stack = vec![(top, false)];
    while let Some((j, done)) = stack.pop() {
        if !done {
            stack.push((j, true));
            stack.extend(kids[j].iter().rev().map(|&k| (k, false)));
            continue;
        }
        let (mut at, end) = range(j);
        out.push_str(&format!("let {} = ", names[&j]));
        for &k in &kids[j] {
            let (ks, ke) = range(k);
            out.push_str(&src[at..ks]);
            out.push_str(&names[&k]);
            at = ke;
        }
        out.push_str(&src[at..end]);
        out.push('\n');
        out.push_str(indent);
    }
    out
}

/// A statement's head as a message quotes it: up to its first block,
/// shown as `{ … }`, and at most [`HEAD_MAX`] characters.
fn stmt_head(t: &str) -> String {
    let h = head(t);
    let h = match h.char_indices().nth(HEAD_MAX) {
        Some((cut, _)) => format!("{} …", h[..cut].trim_end()),
        None => h,
    };
    if t.contains('{') {
        format!("{h} {{ … }}")
    } else {
        h
    }
}

/// The identifier-shaped words of `src`.
fn words(src: &str) -> impl Iterator<Item = &str> {
    src.split(|c: char| !(c.is_alphanumeric() || c == '_'))
        .filter(|w| !w.is_empty())
}
