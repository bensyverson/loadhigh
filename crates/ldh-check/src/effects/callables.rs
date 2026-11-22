//! The rules on callable kinds (03 ▸ Callables): a task that never waits,
//! a proc that waits, an impure fn, a task called without `await` and a
//! proc or fn awaited, a proc call inside an expression, and recursion.

use std::collections::{HashMap, HashSet};

use ldh_diag::{Code, Diagnostic};
use ldh_syntax::NodeKind;
use ldh_syntax::ast::Node;

use super::body::{Body, BodyKind};
use super::callable_waits::{Waiter, callable_waits};
use super::calls::{Call, Callee};
use super::facts::{Effects, Target, Waits};
use super::local::Local;
use super::site::CallPos;
use super::strays;
use crate::symbols::Def;

pub(crate) struct Context<'c, 'a> {
    pub bodies: &'c [Body<'a>],
    pub locals: &'c [Local<'a>],
    pub effects: &'c [Effects],
    pub index: &'c HashMap<&'a str, usize>,
    /// The type the checker gave each expression (CheckedProgram).
    pub expr_types: &'c HashMap<crate::program::NodeKey, crate::ty::Ty>,
    /// The std modules' callables' facts, by qualified name (closure.rs).
    pub external: &'c HashMap<&'c str, &'c Effects>,
    /// Each declared callee's calls, as (body, call) indices.
    pub calls: HashMap<&'a str, Vec<(usize, usize)>>,
    /// The callables that reach a callee whose facts are unknown
    /// (reach.rs).
    pub unknown_callees: HashSet<&'a str>,
    /// The fns that write a place the facts cannot name (reach.rs).
    pub unplaced_fns: HashSet<&'a str>,
    /// Each declared callable's calls that stand in no body — a raster
    /// band, a top-level `var`'s or `let`'s start, a test, a scene's map
    /// index, a legend spawn's argument or a scene's field default — with
    /// each shape once (strays.rs). The call list below holds no body's
    /// only, so a rule that needs every call of a callable reads these too.
    pub strays: HashMap<&'a str, Vec<strays::Stray>>,
    /// Each test's statements as a body, and their walk (body.rs ▸ tests),
    /// which no rule but `check_tests` and the task conversion reads.
    pub tests: &'c [Body<'a>],
    pub test_locals: &'c [Local<'a>],
}

/// Every call of a declared callable, by callee, from one pass over the
/// bodies, so each rule that needs a callable's calls finds them without
/// rescanning the program.
pub(crate) fn calls_by_callee<'a>(locals: &[Local<'a>]) -> HashMap<&'a str, Vec<(usize, usize)>> {
    let mut out: HashMap<&'a str, Vec<(usize, usize)>> = HashMap::new();
    for (b, l) in locals.iter().enumerate() {
        for (i, c) in l.calls.iter().enumerate() {
            if matches!(c.callee, Callee::User(_)) {
                out.entry(c.name).or_default().push((b, i));
            }
        }
    }
    out
}

impl<'a> Context<'_, 'a> {
    /// The transitive facts of callable `name`, if it is declared: the
    /// program's own, or a std module's by its qualified name.
    pub fn callable(&self, name: &str) -> Option<&Effects> {
        match self.index.get(name) {
            Some(&i) => Some(&self.effects[i]),
            None => self.external.get(name).copied(),
        }
    }

    /// The transitive facts of what call `c` runs: a declared callable's,
    /// or a left-out default's (starts.rs).
    pub fn effects_of(&self, c: &Call<'_>) -> Option<&Effects> {
        match c.callee {
            Callee::Default(j) => self.effects.get(j),
            _ => self.callable(c.name),
        }
    }

    /// The body call `c` runs, when the program declares it.
    pub fn callee_body(&self, c: &Call<'_>) -> Option<usize> {
        super::calls::callee_body(c, self.index)
    }

    /// The most the await form `w` in a body with `local` can wait.
    pub fn await_waits(&self, local: &Local<'_>, w: Node<'_>) -> Waits {
        super::calls::await_waits(local, w, |n| self.callable(n).map(|e| e.waits))
    }

    /// Whether callable `name` gets D-TASK-NEVER-WAITS: a task whose facts
    /// say it never waits. `waits` is an upper bound even where the facts
    /// are incomplete (facts.rs), so a read or write they cannot place
    /// does not silence the rule; a callee whose facts are unknown does,
    /// since it may be a task called without `await` (no rule reports it).
    fn never_waits(&self, name: &str) -> bool {
        self.index.get(name).is_some_and(|&i| {
            let e = &self.effects[i];
            self.bodies[i].kind == BodyKind::Task
                && e.waits == Waits::Never
                && !self.unknown_callees.contains(name)
        })
    }

    /// Every call of callable `name` in the program, with its body.
    pub(super) fn calls_of(&self, name: &str) -> impl Iterator<Item = (&Body<'a>, &Call<'a>)> {
        self.calls
            .get(name)
            .into_iter()
            .flatten()
            .map(|&(b, i)| (&self.bodies[b], &self.locals[b].calls[i]))
    }

    /// Every call of callable `name` in a test, with its test.
    fn test_calls_of(&self, name: &str) -> impl Iterator<Item = (&Body<'a>, &Call<'a>)> {
        self.tests
            .iter()
            .zip(self.test_locals)
            .flat_map(move |(b, l)| l.calls.iter().map(move |c| (b, c)))
            .filter(move |(_, c)| c.name == name && matches!(c.callee, Callee::User(_)))
    }

    /// Where each call of callable `name` that stands in no body is
    /// (strays.rs), which `calls_of` cannot see.
    pub(super) fn strays_of(&self, name: &str) -> impl Iterator<Item = strays::Stray> {
        self.strays.get(name).into_iter().flatten().copied()
    }
}

pub(crate) fn check(ctx: &Context<'_, '_>, cycles: &[(usize, usize)]) -> Vec<Diagnostic> {
    let mut out = Vec::new();
    let mut hoists = super::hoist::Hoists::new(ctx);
    for (i, body) in ctx.bodies.iter().enumerate() {
        // A default's own calls are judged where it is declared
        // (decl_calls.rs; starts.rs).
        if body.kind == BodyKind::Default {
            continue;
        }
        let local = &ctx.locals[i];
        match body.kind {
            BodyKind::Task if ctx.never_waits(body.name) => {
                out.push(task_never_waits(ctx, body));
            }
            BodyKind::Proc => out.extend(callable_waits(ctx, body, local, Waiter::Proc)),
            BodyKind::Fn => {
                out.extend(fn_impure(ctx, body, local));
                out.extend(callable_waits(ctx, body, local, Waiter::Fn));
            }
            _ => {}
        }
        for (ci, call) in local.calls.iter().enumerate() {
            out.extend(call_kind(ctx, body, call));
            if proc_in_expression(ctx, body.file, call) {
                out.push(hoists.proc_in_expression(i, body, local, ci));
            }
        }
    }
    out.extend(check_tests(ctx, &mut hoists));
    let mut reported = Vec::new();
    for &(caller, callee) in cycles {
        if reported.contains(&callee) {
            continue;
        }
        reported.push(callee);
        let b = &ctx.bodies[callee];
        let (start, end) = name_range(b);
        let kind = &b.label[..b.label.find(' ').unwrap_or(0)];
        // A callable that calls itself is named with the line of that
        // call; `via` is for a cycle through another (diagnostics audit ▸
        // Part 1).
        let own_call = (caller == callee)
            .then(|| ctx.calls.get(b.name))
            .flatten()
            .and_then(|calls| calls.iter().find(|&&(at, _)| at == callee))
            .map(|&(at, i)| ctx.locals[at].calls[i].node.range().0);
        if let Some(call) = own_call {
            let line = b.line(call).to_string();
            let d = Diagnostic::from_catalog_alternative(
                Code::Recursion,
                2,
                b.parse.span(start, end),
                &[("kind", kind), ("name", b.name), ("line", &line)],
            )
            .expect("08's fourth wording for D-RECURSION")
            .with_item(b.label.clone());
            out.push(d);
            continue;
        }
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

/// D-PROC-IN-EXPRESSION, D-AWAIT-NOT-TASK and D-TASK-WITHOUT-AWAIT at
/// each test's calls: 03 ▸ Where a proc may be called holds a test to its
/// rule as a body, and an `await` names a task there too (review rv242 F1
/// and F3), so a task is called with one (leaf `V8LV44`). The test's
/// statements are walked as a body's (body.rs ▸ tests), so the hoist and
/// its guards are a body's: a line comes before each statement of a test.
fn check_tests<'c, 'a>(
    ctx: &'c Context<'c, 'a>,
    hoists: &mut super::hoist::Hoists<'c, 'a>,
) -> Vec<Diagnostic> {
    let mut out = Vec::new();
    for (t, (body, local)) in ctx.tests.iter().zip(ctx.test_locals).enumerate() {
        for (ci, call) in local.calls.iter().enumerate() {
            out.extend(test_call_kind(ctx, body, call));
            if proc_in_expression(ctx, body.file, call) {
                let bi = ctx.bodies.len() + t;
                out.push(hoists.proc_in_expression(bi, body, local, ci));
            }
        }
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
    if let Some(stray) = ctx.strays_of(body.name).find(|s| !s.proc_may_stand()) {
        // A call no body holds where a proc cannot stand (strays.rs) makes
        // the conversion introduce D-PROC-IN-EXPRESSION there (leaf
        // `yBwCvW`), so the remedy asks for the move instead and no fix is
        // offered. A test's statement or a scene's field default's whole
        // value may hold a proc, so it withholds nothing (review rv240).
        d.message.push_str(&format!(
            "; not fixable: {}() is called in {}",
            body.name,
            stray.place()
        ));
        return d.with_remedy(format!(
            "move the call {}, then declare it proc and call it without await",
            stray.out_of()
        ));
    }
    d = d
        .with_fix(body.parse.span(start, end), "task", "proc")
        .expect("a task keyword");
    // A test's `await` goes with the body's: on the proc it would be
    // D-AWAIT-NOT-TASK (review rv242 F1).
    for (b, call) in ctx.calls_of(body.name).chain(ctx.test_calls_of(body.name)) {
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

/// A statement's text up to its first block or line break.
pub(crate) fn head(text: &str) -> String {
    let cut = text.find(['{', '\n']).unwrap_or(text.len());
    text[..cut].trim().to_owned()
}

/// D-FN-IMPURE's remedy for a fn that declares no result.
const NO_RESULT_FN_REMEDY: &str = "make it a proc; it has no result, so call it as a statement";

/// Which of 08's wordings a D-FN-IMPURE takes.
#[derive(Clone, Copy)]
enum Impurity {
    /// A write to a place the facts name.
    Named,
    /// A write the facts cannot name (the second wording).
    Unplaced,
    /// A call of a proc, or of an impure fn, the callee's kind given (the
    /// third wording; it named the call as a field, review rv189).
    Call(&'static str),
}

fn fn_impure(ctx: &Context<'_, '_>, body: &Body<'_>, local: &Local<'_>) -> Option<Diagnostic> {
    let beyond = |t: &Target| !matches!(t, Target::Param(_));
    let write = local
        .writes
        .iter()
        .find(|(t, _)| beyond(t))
        .map(|(t, n)| (*n, t.to_string(), Impurity::Named, None));
    // A write the facts cannot name is still a write: it may reach an
    // actor or a global, and a fn must be shown pure (03 ▸ Callables).
    let unplaced = local
        .unplaced
        .first()
        .map(|&(n, text)| (n, text.to_owned(), Impurity::Unplaced, None));
    let proc_call = local.calls.iter().find(|c| impure_call(ctx, c)).map(|c| {
        (
            c.node,
            format!("{}()", c.name),
            Impurity::Call(callee_kind(c)),
            None,
        )
    });
    // A default a construction leaves out runs there (starts.rs), so its
    // writes and its calls, its callees' and nested defaults' included,
    // are the fn's, at the construction (03 Revisions 330 and 400).
    let default_write = local.calls.iter().find_map(|c| {
        let Callee::Default(j) = c.callee else {
            return None;
        };
        let (field, how) = match ctx.effects[j].writes().find(|(t, _)| beyond(t)) {
            Some((t, _)) => (t.to_string(), Impurity::Named),
            None => default_impurity(ctx, j)?,
        };
        Some((c.node, field, how, Some(j)))
    });
    let (node, field, how, through) = [write, unplaced, proc_call, default_write]
        .into_iter()
        .flatten()
        .min_by_key(|(n, _, _, _)| n.range().0)?;
    let line = body.line(node.range().0).to_string();
    let args = [("fn_name", body.name), ("field", &field), ("line", &line)];
    // A write the facts cannot name takes 08's second wording, which says
    // so, and a call the third, which names it as a call.
    let mut d = match how {
        Impurity::Named => body.at(Code::FnImpure, node, &args),
        Impurity::Unplaced => body.at_also(Code::FnImpure, node, &args),
        Impurity::Call(callee) => body.at_alternative(
            Code::FnImpure,
            1,
            node,
            &[
                ("fn_name", body.name),
                ("callee", callee),
                ("call", &field),
                ("line", &line),
            ],
        ),
    };
    if let Some(j) = through {
        d.message
            .push_str(&format!(", through {}", ctx.bodies[j].label));
    }
    if !body.returns {
        // 08's remedy binds the call's value, `let t = f()`, which is
        // D-NO-RESULT for a fn with no result (review rv20 F2).
        d = d.with_remedy(NO_RESULT_FN_REMEDY);
    }
    let inner = ctx
        .calls_of(body.name)
        .find(|(_, c)| !c.pos.proc_may_stand());
    // A call no body holds (strays.rs) stands where a proc cannot: a band,
    // a top-level start, a map index or a legend argument, or an
    // expression in a test or a scene's field default. The conversion is
    // withheld and the remedy asks for the move (leaf `yBwCvW`; review
    // rv240 F1 and F3).
    if let Some(stray) = ctx.strays_of(body.name).find(|s| !s.proc_may_stand()) {
        d.message.push_str(&format!(
            "; not fixable: {0}() is called in {1}",
            body.name,
            stray.place()
        ));
        let mut remedy = format!("move the call {}", stray.out_of());
        if !body.returns {
            remedy.push_str(", then make it a proc; it has no result, so call it as a statement");
        } else {
            remedy.push_str(", then make it a proc");
        }
        return Some(d.with_remedy(remedy));
    }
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

/// The kind of callee an impure call `c` calls, as D-FN-IMPURE's third
/// wording names it: a proc (`rand` included), or an impure fn.
fn callee_kind(c: &Call<'_>) -> &'static str {
    if is_proc_call(c) { "proc" } else { "impure fn" }
}

/// Whether call `c` alone makes the fn that makes it impure: a proc
/// call, or a call of a fn that is itself impure, so a chain of fns over
/// one write is reported, and fixed, at every link at once.
fn impure_call(ctx: &Context<'_, '_>, c: &Call<'_>) -> bool {
    let impure_fn = || {
        c.callee == Callee::User(Def::Fn)
            && (ctx.unplaced_fns.contains(c.name)
                || ctx
                    .callable(c.name)
                    .is_some_and(Effects::writes_beyond_params))
    };
    is_proc_call(c) || impure_fn()
}

/// The first impure call (`one()`) default body `j` makes, or a default it
/// leaves out in turn makes, when its closed facts hold no write: a proc
/// that writes nothing is still a proc (03 ▸ Callables). A worklist, not a
/// recursion, over each default once, so a cycle through defaults
/// (D-RECURSION's, default_cycles.rs) ends and a deep chain costs no stack.
fn default_impurity(ctx: &Context<'_, '_>, j: usize) -> Option<(String, Impurity)> {
    let mut seen = HashSet::from([j]);
    let mut work = vec![j];
    while let Some(d) = work.pop() {
        if let Some(c) = ctx.locals[d].calls.iter().find(|c| impure_call(ctx, c)) {
            return Some((format!("{}()", c.name), Impurity::Call(callee_kind(c))));
        }
        for c in ctx.locals[d].calls.iter().rev() {
            if let Callee::Default(k) = c.callee
                && seen.insert(k)
            {
                work.push(k);
            }
        }
    }
    None
}

/// Whether call `c`, in file `file`, is D-PROC-IN-EXPRESSION's: a proc
/// call, or a ring's writing method (question 415), inside an expression
/// whose callee gives a value. One with no result there is D-NO-RESULT
/// alone (rulings ▸ Forty-seventh round 1: one diagnostic per cause), and
/// has nothing to hoist.
pub(crate) fn proc_in_expression(ctx: &Context<'_, '_>, file: usize, c: &Call<'_>) -> bool {
    !c.pos.proc_may_stand()
        && (is_proc_call(c) || c.callee == Callee::Ring)
        && !no_result(ctx, file, c)
}

/// Whether the checker typed call `c` `()`: its callee declares no result.
fn no_result(ctx: &Context<'_, '_>, file: usize, c: &Call<'_>) -> bool {
    let key = crate::program::NodeKey::of(file, c.node);
    ctx.expr_types.get(&key) == Some(&crate::ty::Ty::Unit)
}

/// Whether call `c` gives `()` where a value stands: an expression (a
/// whole right-hand side included), not a call statement or a match arm's
/// whole expression, which stand as statements.
fn bare_value(ctx: &Context<'_, '_>, file: usize, c: &Call<'_>) -> bool {
    c.pos != CallPos::Arm && c.node.kind() == NodeKind::CallExpr && no_result(ctx, file, c)
}

pub(crate) fn is_proc_call(c: &Call<'_>) -> bool {
    matches!(c.callee, Callee::User(Def::Proc)) || (c.callee == Callee::Builtin && c.name == "rand")
}

/// D-TASK-WITHOUT-AWAIT and D-AWAIT-NOT-TASK.
fn call_kind(ctx: &Context<'_, '_>, body: &Body<'_>, call: &Call<'_>) -> Option<Diagnostic> {
    let text = call.node.text();
    match (call.callee, call.await_kw) {
        // A task with no result where a value stands is D-NO-RESULT alone
        // (rulings ▸ Forty-eighth round 18): the elaborator's.
        (Callee::User(Def::Task), None) if bare_value(ctx, body.file, call) => None,
        // A task that never waits gets D-TASK-NEVER-WAITS, whose fix makes
        // it a proc, after which a bare call of it is right: this rule
        // stays quiet there, so the two fixes compose.
        (Callee::User(Def::Task), None) if !ctx.never_waits(call.name) => {
            let mut d = body.at(
                Code::TaskWithoutAwait,
                call.node,
                &[("task", call.name), ("call", text)],
            );
            if call.pos != CallPos::Whole {
                // `await` is a whole right-hand side, never a sub-expression
                // (02 ▸ Notes on the grammar), so no edit in place can add it.
                d.message.push_str(&format!(
                    "; not fixable: await cannot stand inside an expression; bind it first: let v = await {text}"
                ));
                // The catalog's "write await …" cannot be followed here.
                let remedy = if call.pos == CallPos::Arm {
                    format!(
                        "write the arm as a block, {{ await {text} }}, or make {} a proc",
                        call.name
                    )
                } else {
                    format!(
                        "await it in a statement before and use the result: let v = await {text}, or make {} a proc",
                        call.name
                    )
                };
                return Some(d.with_remedy(remedy));
            }
            let at = call.node.range().0;
            Some(
                d.with_fix(body.parse.span(at, at), "", "await ")
                    .expect("an insertion"),
            )
        }
        (_, Some(_)) => await_not_task(body, call),
        _ => None,
    }
}

/// [`call_kind`] at a test's call: a task called without `await` is
/// D-TASK-WITHOUT-AWAIT as in a body, but a test does not wait (the
/// interpreter stops a test body that waits, review rv240 F3), so no
/// `await` is inserted and the remedy names the move, as D-PROC-WAITS's
/// does for a call in a test (strays.rs ▸ `out_of`).
fn test_call_kind(ctx: &Context<'_, '_>, body: &Body<'_>, call: &Call<'_>) -> Option<Diagnostic> {
    let d = call_kind(ctx, body, call)?;
    if d.code != Code::TaskWithoutAwait {
        return Some(d);
    }
    let d = body.at(
        Code::TaskWithoutAwait,
        call.node,
        &[("task", call.name), ("call", call.node.text())],
    );
    Some(d.with_remedy(format!(
        "move the call out of the test, or make {} a proc",
        call.name
    )))
}

/// D-AWAIT-NOT-TASK at call `call` of `body` when it awaits a proc, a fn
/// or a built-in, with the fix that drops the `await`. A built-in awaited
/// by name never waits: the built-ins that do, `say`, `dialog`, `menu` and
/// `fade`, are wait forms, not calls.
fn await_not_task(body: &Body<'_>, call: &Call<'_>) -> Option<Diagnostic> {
    let (Callee::User(Def::Proc | Def::Fn) | Callee::Builtin, Some((kw, _))) =
        (call.callee, call.await_kw)
    else {
        return None;
    };
    let to = callee_start(call.node);
    let d = body.diagnostic(Code::AwaitNotTask, kw, to, &[("call", call.node.text())]);
    let old = &body.parse.source()[kw..to];
    Some(
        d.with_fix(body.parse.span(kw, to), old, "")
            .expect("an await before its callee"),
    )
}
