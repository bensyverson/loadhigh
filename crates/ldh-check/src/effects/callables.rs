//! The rules on callable kinds (03 ▸ Callables): a task that never waits,
//! a proc that waits, an impure fn, a task called without `await` and a
//! proc or fn awaited, a proc call inside an expression, and recursion.

use std::collections::HashMap;

use ldh_diag::{Code, Diagnostic};
use ldh_syntax::ast::Node;

use super::body::{Body, BodyKind};
use super::facts::{Effects, Waits};
use super::local::{Call, Callee, Local};
use crate::symbols::Def;

pub(crate) struct Context<'c, 'a> {
    pub bodies: &'c [Body<'a>],
    pub locals: &'c [Local<'a>],
    pub effects: &'c [Effects],
    pub index: &'c HashMap<&'a str, usize>,
}

impl<'a> Context<'_, 'a> {
    /// The transitive facts of callable `name`, if it is declared.
    pub fn callable(&self, name: &str) -> Option<&Effects> {
        self.index.get(name).map(|&i| &self.effects[i])
    }

    /// Every call of callable `name` in the program, with its body.
    fn calls_of(&self, name: &str) -> Vec<(&Body<'a>, &Call<'a>)> {
        self.bodies
            .iter()
            .zip(self.locals)
            .flat_map(|(b, l)| l.calls.iter().map(move |c| (b, c)))
            .filter(|(_, c)| c.name == name && matches!(c.callee, Callee::User(_)))
            .collect()
    }
}

pub(crate) fn check(ctx: &Context<'_, '_>, cycles: &[(usize, usize)]) -> Vec<Diagnostic> {
    let mut out = Vec::new();
    for (i, body) in ctx.bodies.iter().enumerate() {
        let local = &ctx.locals[i];
        let facts = &ctx.effects[i];
        match body.kind {
            BodyKind::Task if facts.complete && facts.waits == Waits::Never => {
                out.push(task_never_waits(ctx, body));
            }
            BodyKind::Proc => out.extend(proc_waits(ctx, body, local)),
            BodyKind::Fn => out.extend(fn_impure(ctx, body, local)),
            _ => {}
        }
        for call in &local.calls {
            out.extend(call_kind(body, call));
            if call.in_expr && is_proc_call(call) {
                out.push(proc_in_expression(body, call));
            }
        }
    }
    let mut reported = Vec::new();
    for &(caller, callee) in cycles {
        if reported.contains(&callee) {
            continue;
        }
        reported.push(callee);
        let b = &ctx.bodies[callee];
        let (start, end) = name_range(b);
        let kind = &b.label[..b.label.find(' ').unwrap_or(0)];
        let via = ctx.bodies[caller].name;
        out.push(b.diagnostic(
            Code::Recursion,
            start,
            end,
            &[("kind", kind), ("name", b.name), ("via", via)],
        ));
    }
    out
}

/// The range of a callable's name: the item's second word.
fn name_range(b: &Body<'_>) -> (usize, usize) {
    let src = b.parse.source();
    let after = b.head.1;
    let rest = &src[after..];
    let skip = rest.len() - rest.trim_start().len();
    let start = after + skip;
    let len = src[start..]
        .find(|c: char| !(c.is_alphanumeric() || c == '_'))
        .unwrap_or(src.len() - start);
    (start, start + len)
}

fn task_never_waits(ctx: &Context<'_, '_>, body: &Body<'_>) -> Diagnostic {
    let (start, end) = body.head;
    let mut d = body.diagnostic(Code::TaskNeverWaits, start, end, &[("task", body.name)]);
    d = d
        .with_fix(body.parse.span(start, end), "task", "proc")
        .expect("a task keyword");
    for (b, call) in ctx.calls_of(body.name) {
        if let Some((kw, _)) = call.await_kw {
            let to = callee_start(call.node);
            let old = &b.parse.source()[kw..to];
            d = d
                .with_fix(b.parse.span(kw, to), old, "")
                .expect("an await before its callee");
        }
    }
    d
}

/// Where a call's callee starts.
fn callee_start(n: Node<'_>) -> usize {
    n.children().next().map_or(n.range().0, |c| c.range().0)
}

fn proc_waits(ctx: &Context<'_, '_>, body: &Body<'_>, local: &Local<'_>) -> Option<Diagnostic> {
    // An await is reported from its keyword.
    let from = |n: Node<'_>| {
        let (start, end) = n.range();
        let src = body.parse.source();
        let before = src[..start].trim_end();
        let start = before.strip_suffix("await").map_or(start, |b| b.len());
        (start, end)
    };
    let wait = local.waits.first().map(|w| (from(w.node), w.node.text()));
    let awaited = local.calls.iter().find_map(|c| {
        let waits = ctx.callable(c.name)?.waits;
        (c.await_kw.is_some() && waits != Waits::Never).then_some((from(c.node), c.name))
    });
    let ((start, end), via) = [wait, awaited]
        .into_iter()
        .flatten()
        .min_by_key(|((s, _), _)| *s)?;
    let via = head(via);
    let line = body.line(start).to_string();
    Some(body.diagnostic(
        Code::ProcWaits,
        start,
        end,
        &[("proc", body.name), ("line", &line), ("via", &via)],
    ))
}

/// A statement's text up to its first block or line break.
pub(crate) fn head(text: &str) -> String {
    let cut = text.find(['{', '\n']).unwrap_or(text.len());
    text[..cut].trim().to_owned()
}

fn fn_impure(ctx: &Context<'_, '_>, body: &Body<'_>, local: &Local<'_>) -> Option<Diagnostic> {
    let write = local
        .writes
        .iter()
        .find(|(t, _)| !matches!(t, super::facts::Target::Param(_)))
        .map(|(t, n)| (*n, t.to_string()));
    let proc_call = local
        .calls
        .iter()
        .find(|c| is_proc_call(c))
        .map(|c| (c.node, format!("{}()", c.name)));
    let (node, field) = [write, proc_call]
        .into_iter()
        .flatten()
        .min_by_key(|(n, _)| n.range().0)?;
    let line = body.line(node.range().0).to_string();
    let mut d = body.at(
        Code::FnImpure,
        node,
        &[("fn_name", body.name), ("field", &field), ("line", &line)],
    );
    let inner = ctx.calls_of(body.name).into_iter().find(|(_, c)| c.in_expr);
    match inner {
        Some((b, c)) => {
            let at = b.line(c.node.range().0);
            d.message.push_str(&format!(
                "; not fixable: {}() is called inside an expression at :{at}",
                body.name
            ));
        }
        None => {
            let (start, end) = body.head;
            d = d
                .with_fix(body.parse.span(start, end), "fn", "proc")
                .expect("a fn keyword");
        }
    }
    Some(d)
}

fn is_proc_call(c: &Call<'_>) -> bool {
    matches!(c.callee, Callee::User(Def::Proc)) || (c.callee == Callee::Builtin && c.name == "rand")
}

/// D-TASK-WITHOUT-AWAIT and D-AWAIT-NOT-TASK.
fn call_kind(body: &Body<'_>, call: &Call<'_>) -> Option<Diagnostic> {
    let Callee::User(def) = call.callee else {
        return None;
    };
    let text = call.node.text();
    match (def, call.await_kw) {
        (Def::Task, None) if !call.in_expr => {
            let d = body.at(
                Code::TaskWithoutAwait,
                call.node,
                &[("task", call.name), ("call", text)],
            );
            let at = call.node.range().0;
            Some(
                d.with_fix(body.parse.span(at, at), "", "await ")
                    .expect("an insertion"),
            )
        }
        (Def::Proc | Def::Fn, Some((kw, _))) => {
            let to = callee_start(call.node);
            let d = body.diagnostic(Code::AwaitNotTask, kw, to, &[("call", text)]);
            let old = &body.parse.source()[kw..to];
            Some(
                d.with_fix(body.parse.span(kw, to), old, "")
                    .expect("an await before its callee"),
            )
        }
        _ => None,
    }
}

/// D-PROC-IN-EXPRESSION, with the fix that hoists the call into a `let` on
/// the line before its statement.
fn proc_in_expression(body: &Body<'_>, call: &Call<'_>) -> Diagnostic {
    let text = call.node.text();
    let (start, end) = call.node.range();
    let stmt = body
        .stmts
        .iter()
        .flat_map(|s| {
            s.syntax()
                .node
                .descendants()
                .into_iter()
                .map(|n| Node::new(n, s.syntax().source))
                .chain(std::iter::once(s.syntax()))
        })
        .filter(|n| ldh_syntax::ast::StmtKind::of(n.kind()).is_some())
        .filter(|n| n.range().0 <= start && end <= n.range().1)
        .min_by_key(|n| n.range().1 - n.range().0);
    let local = call
        .name
        .chars()
        .next()
        .map_or("v".to_owned(), |c| c.to_string());
    let expr = stmt.map_or(text.to_owned(), |s| {
        let h = head(s.text());
        if s.text().contains('{') {
            format!("{h} {{ … }}")
        } else {
            h
        }
    });
    let d = body.diagnostic(
        Code::ProcInExpression,
        start,
        end,
        &[("call", text), ("expr", &expr), ("local", &local)],
    );
    let Some(stmt) = stmt else { return d };
    let src = body.parse.source();
    let s0 = stmt.range().0;
    let line_start = src[..s0].rfind('\n').map_or(0, |i| i + 1);
    let indent = &src[line_start..s0];
    if !indent.chars().all(|c| c == ' ' || c == '\t') {
        return d;
    }
    d.with_fix(
        body.parse.span(s0, s0),
        "",
        format!("let {local} = {text}\n{indent}"),
    )
    .and_then(|d| d.with_fix(body.parse.span(start, end), text, local.clone()))
    .expect("a hoisting fix")
}
