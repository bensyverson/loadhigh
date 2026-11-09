//! Exclusivity at a call (03 ▸ Callables ▸ Parameters; check m3): an
//! `inout` argument, or an actor argument the callee writes, may not
//! overlap another argument of the same call. Overlap with the globals and
//! fields the callee reads or writes needs the effect facts, which come
//! with part 2.

use std::collections::HashMap;

use ldh_diag::Code;
use ldh_syntax::ast::{Arg, Expr, Item, Node, PlaceSeg};
use ldh_syntax::{NodeKind, Parse};

use crate::check::{Checker, Owner};
use crate::symbols::Symbols;

/// For each callable, which of its parameters its body writes: assigns
/// through, passes as `&` to another call, or passes to a parameter the
/// callee writes. An `inout` parameter counts as written.
pub(crate) fn param_writes<'a>(
    syms: &Symbols<'a>,
    files: &'a [Parse],
) -> HashMap<&'a str, Vec<bool>> {
    let callables: Vec<(&'a str, Vec<&'a str>, Node<'a>)> = files
        .iter()
        .flat_map(|f| f.file().items().collect::<Vec<Item<'a>>>())
        .filter_map(|item| {
            let c = item.callable()?;
            let params = c
                .params()
                .filter_map(|p| p.name().map(|n| n.text))
                .collect();
            Some((c.name()?.text, params, c.body()?.syntax()))
        })
        .collect();
    let mut writes: HashMap<&'a str, Vec<bool>> = callables
        .iter()
        .map(|(name, params, _)| {
            let sig = syms.callable(name);
            let marks = (0..params.len())
                .map(|i| sig.and_then(|s| s.params.get(i)).is_some_and(|p| p.marked))
                .collect();
            (*name, marks)
        })
        .collect();
    // A fixed point over the call graph; it is acyclic (D-RECURSION), so
    // as many rounds as callables suffice.
    for _ in 0..=callables.len() {
        let mut changed = false;
        for (name, params, body) in &callables {
            for n in body.node.descendants() {
                let n = Node::new(n, body.source);
                for (i, p) in params.iter().enumerate() {
                    if !writes[name][i] && writes_param(n, p, &writes) {
                        writes.get_mut(name).expect("a callable")[i] = true;
                        changed = true;
                    }
                }
            }
        }
        if !changed {
            break;
        }
    }
    writes
}

/// Whether node `n` (one of a body's) writes parameter `p`.
fn writes_param(n: Node<'_>, p: &str, writes: &HashMap<&str, Vec<bool>>) -> bool {
    match n.kind() {
        NodeKind::Assign => n
            .child(NodeKind::Place)
            .and_then(|pl| pl.words().next())
            .is_some_and(|w| w.text == p),
        NodeKind::Arg => {
            // `&p…` passed to any call.
            n.child(NodeKind::Place)
                .and_then(|pl| pl.words().next())
                .is_some_and(|w| w.text == p)
        }
        NodeKind::CallStmt | NodeKind::CallExpr => {
            let callee = n.children().next().and_then(|c| c.words().next());
            let Some(marks) = callee.and_then(|c| writes.get(c.text)) else {
                return false;
            };
            let args = n
                .child(NodeKind::Args)
                .map(|a| a.children().collect::<Vec<_>>())
                .unwrap_or_default();
            args.iter().enumerate().any(|(i, a)| {
                marks.get(i).copied().unwrap_or(false)
                    && a.children()
                        .next()
                        .is_some_and(|e| e.kind() == NodeKind::NameRef && e.text() == p)
            })
        }
        _ => false,
    }
}

impl<'a> Checker<'a, '_> {
    /// D-EXCLUSIVITY at a call of `callee` with `args`.
    pub fn exclusivity(&mut self, call: Node<'a>, callee: &str, args: &[Arg<'a>]) {
        let Some(sig) = self.syms.callable(callee) else {
            return;
        };
        let writes = self.param_writes.get(callee);
        for (i, arg) in args.iter().enumerate() {
            let Some(param) = sig.params.get(i) else {
                break;
            };
            let written_ref =
                param.ty.is_actor_ref() && writes.is_some_and(|w| w.get(i) == Some(&true));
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
                let Some(pj) = self.arg_path(*other) else {
                    continue;
                };
                if !overlap(&pi, &pj) || self.out_of_reach(&param.ty, &pi, &pj) {
                    continue;
                }
                let text = call.text();
                let both_inout = param.marked && sig.params.get(j).is_some_and(|p| p.marked);
                let mut d = self.diagnostic(
                    Code::Exclusivity,
                    call.range().0,
                    call.range().1,
                    &[("call", text)],
                );
                if !both_inout {
                    // 08's second wording for D-EXCLUSIVITY (Revision 5),
                    // which the catalog's one template cannot fill.
                    let a = arg.syntax().text().trim_start_matches('&');
                    let b = other.syntax().text().trim_start_matches('&');
                    d.message =
                        format!("{text}: {a} is written by {callee}, and {b} is passed beside it");
                }
                self.out.diags.push(d);
                return;
            }
        }
    }

    /// Whether `other` names a field of the actor `written` names that a
    /// parameter of type `ty` cannot reach: through a protocol, only the
    /// protocol's fields and the root `Actor`'s (provisional, open question
    /// 17).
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
                    PlaceSeg::Field(f) => f.text.to_owned(),
                    PlaceSeg::Index(_) => "[]".to_owned(),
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
            p.push("[]".to_owned());
            Some(p)
        }
        Expr::Paren(p) => expr_path(p.inner()?),
        _ => None,
    }
}

/// Two paths overlap when one is a prefix of the other; an index overlaps
/// any index (a dynamic index is rejected conservatively).
fn overlap(a: &[String], b: &[String]) -> bool {
    a.iter()
        .zip(b)
        .all(|(x, y)| x == y || x == "[]" || y == "[]")
}
