//! D-PROC-IN-EXPRESSION, with the fix that hoists the call into a `let` on
//! the line before its statement (03 ▸ Where a proc may be called). A call
//! with no result is D-NO-RESULT alone, never this code, and has nothing to
//! hoist (rulings ▸ Forty-seventh round 1; callables.rs ▸
//! proc_in_expression).
//!
//! A fix must never change meaning (08 ▸ Style guide 5), so the fix is
//! withheld, and the diagnostic kept, wherever the hoisted call would run
//! when, as often, or in an order the original would not: where it runs
//! conditionally or repeatedly within its statement (site.rs ▸ Site), and
//! where moving it with its arguments ahead of the rest of the statement
//! could change what anything reads (moves.rs).
//!
//! Every offered fix applied together keeps meaning too, and each
//! statement gets at most one fix, so no two fixes insert at one offset
//! (where the order would be the applier's). A hoistable call inside the
//! arguments of another hoistable call is folded into the outer call: one
//! `let` per call in evaluation order, each inner call replaced by its
//! local. The statement's hoistable outermost calls are folded into the
//! first one's fix the same way. Each call moves ahead of everything
//! before it in the statement, which its own check allows, so the
//! hoisted calls keep the original's order.
//!
//! The hoisted local takes a name no file of the program spells and no
//! other hoist in the check has taken: a name taken only from the source
//! would let two hoists in one statement bind the same local, the second
//! shadowing the first.
//!
//! A ring's `pop` is reported and never hoisted: its `let` would hold the
//! ring's `T?`, which no local may (rulings ▸ Seventy-third round 7), so
//! its remedy names the forms that may (`?? …`, `let … else`).
//!
//! A call inside a template hole is reported with the hole as its
//! expression and never fixed: it stands inside a string, where no `let`
//! can replace it (03 ▸ Templates; rulings ▸ Thirty-eighth round 1).
//!
//! Each statement is planned once, linear in its events and calls.

use std::collections::{HashMap, HashSet};

use ldh_diag::{Code, Diagnostic};
use ldh_syntax::NodeKind;
use ldh_syntax::ast::Node;

use super::body::Body;
use super::callables::{Context, proc_in_expression};
use super::calls::Callee;
use super::local::Local;
use super::moves::movable;
use super::walk::start;
use crate::program::NodeKey;
use crate::ty::Ty;

/// The clause of 08's D-PROC-IN-EXPRESSION remedy that promises the fix.
const FIX_CLAIM: &str = " (fix hoists it)";

/// D-PROC-IN-EXPRESSION's remedy without its promise of a fix, for a site
/// where none is attached (08's wording for that case).
fn without_fix_claim(d: Diagnostic) -> Diagnostic {
    match d.remedy.as_deref().map(|r| r.replacen(FIX_CLAIM, "", 1)) {
        Some(r) => d.with_remedy(r),
        None => d,
    }
}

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
    plan: Option<(usize, HashMap<usize, Plan<'a>>)>,
}

/// One reported call's message parts and fix.
struct Plan<'a> {
    /// The hoisted local's head as its `let` writes it (`r: u16`).
    local: String,
    expr: String,
    /// Where the statement starts, the `let` lines to insert there, and
    /// each hoisted outermost call's range, text and local, which replaces
    /// it.
    fix: Option<(usize, String, Replacements<'a>)>,
}

type Replacements<'a> = Vec<(usize, usize, &'a str, String)>;

impl<'c, 'a> Hoists<'c, 'a> {
    pub fn new(ctx: &'c Context<'c, 'a>) -> Self {
        let mut used = HashSet::new();
        let mut files = HashSet::new();
        for b in ctx.bodies.iter().chain(ctx.tests) {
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
                expr: call
                    .site
                    .hole
                    .map_or(text, |(a, b)| &body.parse.source()[a..b])
                    .to_owned(),
                fix: None,
            },
        };
        let d = body.diagnostic(
            Code::ProcInExpression,
            start,
            end,
            &[("call", text), ("expr", &plan.expr), ("local", &plan.local)],
        );
        if matches!(call.callee, Callee::Ring) {
            return d.with_remedy(format!(
                "let {local} = {text} ?? … or let {local} = {text} else {{ … }} on the line \
                 before; a proc is a statement or a whole right-hand side",
                local = plan.local
            ));
        }
        let Some((at, lets, replaced)) = plan.fix else {
            return without_fix_claim(d);
        };
        let mut d = d
            .with_fix(body.parse.span(at, at), "", lets)
            .expect("a hoisting fix");
        for (s, e, old, new) in replaced {
            d = d
                .with_fix(body.parse.span(s, e), old, new)
                .expect("a hoisting fix");
        }
        d
    }

    /// The plans of every D-PROC-IN-EXPRESSION call of a body, statement
    /// by statement.
    fn plan_body(&mut self, body: &Body<'a>, local: &Local<'a>) -> HashMap<usize, Plan<'a>> {
        let ctx = self.ctx;
        let reported = |i: usize| proc_in_expression(ctx, body.file, &local.calls[i]);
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
        out: &mut HashMap<usize, Plan<'a>>,
    ) {
        let src = body.parse.source();
        let stmt = &local.stmts[s];
        let s0 = start(stmt.node).unwrap_or(0);
        let expr = stmt_head(stmt.node, s0);
        let line_start = src[..s0].rfind('\n').map_or(0, |i| i + 1);
        let indent = &src[line_start..s0];
        let indent_ok = indent.chars().all(|c| c == ' ' || c == '\t');
        let ctx = self.ctx;
        let can_move = movable(&stmt.events, &local.calls, calls, |c| ctx.effects_of(c));
        let site = |j: usize| local.calls[calls[j]].site;
        // A ring's pop is never hoisted: its `let` would hold the ring's
        // `T?`, which no local may (rulings ▸ Seventy-third round 7).
        let fixable: Vec<bool> = (0..calls.len())
            .map(|j| {
                let s = site(j);
                let pop = matches!(local.calls[calls[j]].callee, Callee::Ring);
                reported(calls[j])
                    && !pop
                    && !s.cond
                    && s.hole.is_none()
                    && can_move[j]
                    && indent_ok
            })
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
        // Each hoisted local's `let` head. A declared callable's call has
        // its return type wherever it stands, and a ring's pop its
        // element's optional, so its `let` needs no annotation; any other
        // call (`rand`) may take its type from its context (a `-> u16`
        // proc's return), so its `let` is annotated with the type the
        // checker gave it there.
        let heads: HashMap<usize, String> = names
            .iter()
            .map(|(&j, name)| {
                let c = &local.calls[calls[j]];
                let key = NodeKey::of(body.file, c.node);
                let ty = match c.callee {
                    Callee::User(_) | Callee::Ring => None,
                    _ => ctx.expr_types.get(&key).and_then(Ty::annotation),
                };
                let head = match ty {
                    Some(ty) => format!("{name}: {ty}"),
                    None => name.clone(),
                };
                (j, head)
            })
            .collect();
        // One insertion per statement, so no two fixes insert at one offset,
        // whose order would be the applier's: the first fixable outermost
        // call's fix hoists every fixable outermost call, each with its
        // nest, in evaluation order. Each may move ahead of everything
        // before it, so together they keep their order.
        let mut tops: Vec<usize> = (0..calls.len())
            .filter(|&j| fixable[j] && folded_into[j].is_none())
            .collect();
        tops.sort_by_key(|&j| site(j).end);
        let lets: String = tops
            .iter()
            .map(|&j| nest_lets(j, &kids, (&heads, &names), &range, src, indent))
            .collect();
        let replaced: Replacements<'a> = tops
            .iter()
            .map(|&j| {
                let c = &local.calls[calls[j]];
                let (a, b) = c.node.range();
                (a, b, c.node.text(), names[&j].clone())
            })
            .collect();
        let mut fix = Some((s0, lets, replaced));
        for j in (0..calls.len()).filter(|&j| reported(calls[j])) {
            let fix = if tops.first() == Some(&j) {
                fix.take()
            } else {
                None
            };
            out.insert(
                calls[j],
                Plan {
                    local: heads.get(&j).cloned().expect("a reported call's head"),
                    expr: site(j)
                        .hole
                        .map_or_else(|| expr.clone(), |(a, b)| src[a..b].to_owned()),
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
/// innermost first, each line followed by a line break and `indent`. Each
/// call's line opens with its head (`r: u16`) and reads its kids by name.
fn nest_lets(
    top: usize,
    kids: &[Vec<usize>],
    (heads, names): (&HashMap<usize, String>, &HashMap<usize, String>),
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
        out.push_str(&format!("let {} = ", heads[&j]));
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

/// A statement's head as a message quotes it: up to its first block (a
/// child `Block`, never a template hole's or an if-expression's brace),
/// shown as `{ … }`, or up to its first line break, shown as ` …`, and at
/// most [`HEAD_MAX`] characters. `s0` is where it starts. It reads the
/// source from there, never the statement's whole subtree, so the heads
/// of statements nested on one line cost what they quote.
fn stmt_head(stmt: Node<'_>, s0: usize) -> String {
    let src = stmt.source;
    let block = stmt
        .children()
        .find(|c| c.kind() == NodeKind::Block)
        .and_then(start);
    // Without a block, a statement holds no other statement, so its own
    // text costs only itself.
    let (rest, tail) = match block {
        Some(b) => (&src[s0..b], " { … }"),
        None => (stmt.text(), ""),
    };
    let (h, tail) = match rest.find('\n') {
        Some(l) => (&rest[..l], " …"),
        None => (rest, tail),
    };
    let h = h.trim_end();
    match h.char_indices().nth(HEAD_MAX) {
        Some((cut, _)) => format!("{} …{}", h[..cut].trim_end(), tail.trim_start_matches(" …")),
        None => format!("{h}{tail}"),
    }
}

/// The identifier-shaped words of `src`.
fn words(src: &str) -> impl Iterator<Item = &str> {
    src.split(|c: char| !(c.is_alphanumeric() || c == '_'))
        .filter(|w| !w.is_empty())
}
