//! Exclusivity at a call (03 ▸ Callables ▸ Parameters; check m3): an
//! `inout` argument, or an actor argument the callee writes, may not
//! overlap another argument of the same call, except a by-value argument
//! to a task, which the task copies at the call (rulings ▸ Thirty-third
//! round 3). A by-value or `inout` argument naming a place the callee
//! writes is refused from the effect facts (effects/by_value.rs), which
//! skips a call refused here; an `inout` argument overlapping a place the
//! callee only reads, and an actor argument overlapping a field the callee
//! reads or writes, are not checked yet (open question 272). Each argument
//! binds its parameter by label or else by position (arg_binding.rs ▸
//! param_for).

use std::collections::HashMap;

use ldh_diag::Code;
use ldh_syntax::ast::{Arg, Expr, Item, LitKind, Node, PlaceSeg};
use ldh_syntax::{NodeKind, Parse};

use crate::arg_binding::param_for;
use crate::check::{Checker, Owner};
use crate::symbols::{Def, Symbols};

/// What one callable's body does with its parameters, before the call
/// graph is followed.
struct ParamUse<'a> {
    /// Parameters the body writes itself: `inout`, assigned through, or
    /// passed as `&` to any call.
    direct: Vec<bool>,
    /// Each parameter passed bare to a call: the callee, the index of the
    /// callee's parameter the argument binds, and this parameter's.
    passed: Vec<(&'a str, usize, usize)>,
}

/// For each callable, which of its parameters its body writes: assigns
/// through, passes as `&` to another call, or passes to a parameter the
/// callee writes. An `inout` parameter counts as written.
///
/// One walk of each body, then one visit of each callable in callee-first
/// order, so the cost is linear in the program (03 ▸ Inference).
pub(crate) fn param_writes<'a>(
    syms: &Symbols<'a>,
    files: &'a [Parse],
) -> HashMap<&'a str, Vec<bool>> {
    let mut uses: HashMap<&'a str, ParamUse<'a>> = HashMap::new();
    let mut order: Vec<&'a str> = Vec::new();
    for item in files
        .iter()
        .flat_map(|f| f.file().items().collect::<Vec<Item<'a>>>())
    {
        let Some(c) = item.callable() else { continue };
        let (Some(name), Some(body)) = (c.name(), c.body()) else {
            continue;
        };
        let params: Vec<&'a str> = c
            .params()
            .filter_map(|p| p.name().map(|n| n.text))
            .collect();
        let sig = syms.callable(name.text);
        let direct = (0..params.len())
            .map(|i| sig.and_then(|s| s.params.get(i)).is_some_and(|p| p.marked))
            .collect();
        let mut u = ParamUse {
            direct,
            passed: Vec::new(),
        };
        let body = body.syntax();
        for n in body.node.descendants() {
            param_use(syms, Node::new(n, body.source), &params, &mut u);
        }
        order.push(name.text);
        uses.insert(name.text, u);
    }
    resolve(&order, &uses)
}

/// Records what node `n` (one of a body's) does with the parameters.
fn param_use<'a>(syms: &Symbols<'a>, n: Node<'a>, params: &[&str], u: &mut ParamUse<'a>) {
    let first_word = |n: Node<'a>| n.child(NodeKind::Place).and_then(|pl| pl.words().next());
    match n.kind() {
        // An assignment through `p…`, or `&p…` passed to any call.
        NodeKind::Assign | NodeKind::Arg => {
            if let Some(w) = first_word(n)
                && let Some(i) = params.iter().position(|p| *p == w.text)
            {
                u.direct[i] = true;
            }
        }
        NodeKind::CallStmt | NodeKind::CallExpr => {
            let Some(callee) = n.children().next().and_then(|c| c.words().next()) else {
                return;
            };
            // A callee with no signature has no parameter writes to follow.
            let Some(sig) = syms.callable(callee.text) else {
                return;
            };
            let args: Vec<Arg<'_>> = n
                .child(NodeKind::Args)
                .into_iter()
                .flat_map(|a| a.children().filter_map(Arg::cast))
                .collect();
            for (ai, a) in args.iter().enumerate() {
                let Some(e) = a.value().map(|v| v.syntax()) else {
                    continue;
                };
                if e.kind() != NodeKind::NameRef {
                    continue;
                }
                if let Some(pi) = params.iter().position(|p| *p == e.text())
                    && let Some((ci, _)) = param_for(&sig.params, &args, ai)
                {
                    u.passed.push((callee.text, ci, pi));
                }
            }
        }
        _ => {}
    }
}

/// Follows the call graph callee-first, without recursion, so a long call
/// chain costs no stack. A call that closes a cycle (D-RECURSION, reported
/// by the effect pass) contributes nothing.
fn resolve<'a>(
    order: &[&'a str],
    uses: &HashMap<&'a str, ParamUse<'a>>,
) -> HashMap<&'a str, Vec<bool>> {
    let mut writes: HashMap<&'a str, Vec<bool>> = HashMap::new();
    let mut entered: std::collections::HashSet<&'a str> = std::collections::HashSet::new();
    for &root in order {
        if !entered.insert(root) {
            continue;
        }
        // Each entry: a callable and how many of its calls are visited.
        let mut stack: Vec<(&'a str, usize)> = vec![(root, 0)];
        while let Some((name, next)) = stack.last_mut() {
            let u = &uses[*name];
            if let Some(&(callee, _, _)) = u.passed.get(*next) {
                *next += 1;
                if uses.contains_key(callee) && entered.insert(callee) {
                    stack.push((callee, 0));
                }
                continue;
            }
            let mut w = u.direct.clone();
            for &(callee, ci, pi) in &u.passed {
                if writes.get(callee).and_then(|c| c.get(ci)) == Some(&true) {
                    w[pi] = true;
                }
            }
            writes.insert(*name, w);
            stack.pop();
        }
    }
    writes
}

impl<'a> Checker<'a, '_> {
    /// D-EXCLUSIVITY at a call of `callee` with `args`.
    pub fn exclusivity(&mut self, call: Node<'a>, callee: &str, args: &[Arg<'a>]) {
        let Some(sig) = self.syms.callable(callee) else {
            return;
        };
        let writes = self.param_writes.get(callee);
        for (i, arg) in args.iter().enumerate() {
            let Some((pidx, param)) = param_for(&sig.params, args, i) else {
                continue;
            };
            let written_ref =
                param.ty.is_actor_ref() && writes.is_some_and(|w| w.get(pidx) == Some(&true));
            if !(param.marked || written_ref) {
                continue;
            }
            let Some(pi) = self.arg_path(*arg) else {
                continue;
            };
            for (j, other) in args.iter().enumerate() {
                if i == j {
                    continue;
                }
                // A task copies a by-value argument at the call (rulings ▸
                // Thirty-third round 3), so nothing it writes can reach it.
                let by_value = !param_for(&sig.params, args, j)
                    .is_some_and(|(_, p)| p.marked || p.ty.is_actor_ref());
                if sig.def == Def::Task && by_value {
                    continue;
                }
                let Some(pj) = self.arg_path(*other) else {
                    continue;
                };
                if !overlap(&pi, &pj) || self.out_of_reach(&param.ty, &pi, &pj) {
                    continue;
                }
                let text = call.text();
                let both_inout =
                    param.marked && param_for(&sig.params, args, j).is_some_and(|(_, p)| p.marked);
                let (start, end) = call.range();
                let d = if both_inout {
                    self.diagnostic(Code::Exclusivity, start, end, &[("call", text)])
                } else {
                    // 08's second wording for D-EXCLUSIVITY (Revision 5).
                    let (a, b) = (arg_place_text(*arg), arg_place_text(*other));
                    let d = ldh_diag::Diagnostic::from_catalog_also(
                        Code::Exclusivity,
                        self.parse.span(start, end),
                        &[
                            ("call", text),
                            ("written", a),
                            ("callee", callee),
                            ("beside", b),
                        ],
                    )
                    .expect("08's second wording for D-EXCLUSIVITY");
                    if self.label.is_empty() {
                        d
                    } else {
                        d.with_item(self.label.clone())
                    }
                };
                self.out.diags.push(d);
                let key = self.key(call);
                self.out.exclusive_calls.insert(key);
                return;
            }
        }
    }

    /// Whether `other` names a field of the actor `written` names that a
    /// parameter of type `ty` cannot reach: through a protocol, only the
    /// protocol's fields and the root `Actor`'s (03 ▸ Parameters; rulings ▸
    /// Twenty-fourth round 1, open question 17).
    fn out_of_reach(&self, ty: &crate::ty::Ty, written: &[String], other: &[String]) -> bool {
        let crate::ty::Ty::Protocol(p) = ty else {
            return false;
        };
        let Some(field) = other.get(written.len()) else {
            return false;
        };
        let in_protocol = self
            .syms
            .protocols
            .get(p.as_str())
            .is_some_and(|fs| fs.iter().any(|f| f.name == field));
        !in_protocol && crate::builtins::actor_field(field).is_none()
    }

    /// The storage an argument names, as a path; `[]` for an index. None
    /// for a value that names no storage.
    fn arg_path(&self, arg: Arg<'a>) -> Option<Vec<String>> {
        let mut path = if let Some(p) = arg.place() {
            let mut out = vec![p.base()?.text.to_owned()];
            for s in p.segments() {
                out.push(match s {
                    PlaceSeg::Field(f) | PlaceSeg::OptField(f) => f.text.to_owned(),
                    PlaceSeg::Index(e) => index_step(Some(e)),
                });
            }
            out
        } else {
            expr_path(arg.value()?)?
        };
        let bare_field = self.local(&path[0]).is_none()
            && (self.owner_field(&path[0]).is_some()
                || crate::builtins::actor_field(&path[0]).is_some());
        if bare_field && matches!(self.owner, Owner::Actor(_)) {
            path.insert(0, "self".to_owned());
        }
        Some(path)
    }
}

fn expr_path(e: Expr<'_>) -> Option<Vec<String>> {
    match e {
        Expr::Name(n) => Some(vec![n.name()?.text.to_owned()]),
        Expr::Field(f) => {
            let mut p = expr_path(f.base()?)?;
            p.push(f.name()?.text.to_owned());
            Some(p)
        }
        Expr::Index(i) => {
            let mut p = expr_path(i.base()?)?;
            p.push(index_step(i.index()));
            Some(p)
        }
        Expr::Paren(p) => expr_path(p.inner()?),
        _ => None,
    }
}

/// The path step of an index: `[3]` for an integer literal, `[]` for any
/// other (dynamic) index.
fn index_step(e: Option<Expr<'_>>) -> String {
    let constant = match e {
        Some(Expr::Literal(l)) if l.kind() == LitKind::Int => crate::expr::parse_int(l.text()),
        _ => None,
    };
    constant.map_or_else(|| "[]".to_owned(), |v| format!("[{v}]"))
}

/// The place an argument names, as 08's second wording prints it: its
/// place or value without a label or `&` (`a: &h` is `h`).
fn arg_place_text<'s>(a: Arg<'s>) -> &'s str {
    match (a.place(), a.value()) {
        (Some(p), _) => p.0.text(),
        (None, Some(v)) => v.syntax().text(),
        _ => a.syntax().text().trim_start_matches('&'),
    }
}

/// Two paths overlap when one is a prefix of the other. Two constant
/// indices overlap only when equal; a dynamic index overlaps any index, so
/// overlap that depends on it is rejected conservatively (03 ▸ Parameters).
fn overlap(a: &[String], b: &[String]) -> bool {
    a.iter().zip(b).all(|(x, y)| {
        x == y || ((x == "[]" || y == "[]") && x.starts_with('[') && y.starts_with('['))
    })
}
