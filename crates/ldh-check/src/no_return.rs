//! D-NO-RETURN (rulings ▸ Hundred-twenty-first round 5; 08 Revision 1215):
//! a `fn`, `proc` or `task` that declares a result returns a value of it
//! on every path that reaches its body's end; an optional result returns
//! `none` explicitly, with no implicit one at the end. Whether a path
//! reaches the end is the flow walk's judgment (optional_flow.rs), the one
//! D-ELSE-MUST-LEAVE makes of an `else`, so a `goto`, the trail's own
//! `kill` and a loop with no exit end a path for both rules alike. A
//! result type refused for itself (`-> pool Rock`, `-> u8?`, a name that
//! declares nothing) is that error's alone: the fix may be to drop it.

use std::collections::HashMap;

use ldh_diag::{Code, Diagnostic, Severity};
use ldh_syntax::ast::{BinOp, Callable, Expr, ForStmt, Item, ItemKind, LitKind, Node, TypeShape};
use ldh_syntax::{NodeKind, Parse, Token, TokenKind};

/// Drops each D-NO-RETURN of `walk` (the CST passes') whose callable's
/// written result type holds the start of an error of `walk` or of
/// `elab` (the elaborator's, the desugarer's and the resolver's, before
/// the merge can drop one beside the passes' errors: owners.rs). Linear:
/// one pass over the items, the errors' starts sorted per file.
pub(crate) fn beside_refused_results(
    files: &[Parse],
    walk: &mut Vec<Diagnostic>,
    elab: &[&[Diagnostic]],
) {
    if !walk.iter().any(|d| d.code == Code::NoReturn) {
        return;
    }
    // Each callable's closing brace, by file and byte, to its result type.
    let mut results: HashMap<(&str, usize), (usize, usize)> = HashMap::new();
    for parse in files {
        for item in parse.file().items() {
            if let Some(c) = item.callable()
                && let Some(ret) = c.ret()
                && let Some(brace) = closing_brace(&c)
            {
                results.insert((parse.file_name(), brace.start), ret.0.range());
            }
        }
    }
    let mut errors: HashMap<&str, Vec<usize>> = HashMap::new();
    for d in walk.iter().chain(elab.iter().flat_map(|ds| ds.iter())) {
        if d.severity == Severity::Error && d.code != Code::NoReturn {
            errors
                .entry(&d.primary.file)
                .or_default()
                .push(d.primary.start);
        }
    }
    for starts in errors.values_mut() {
        starts.sort_unstable();
    }
    let refused: Vec<bool> = walk
        .iter()
        .map(|d| {
            d.code == Code::NoReturn
                && results
                    .get(&(d.primary.file.as_str(), d.primary.start))
                    .is_some_and(|&(start, end)| {
                        errors.get(d.primary.file.as_str()).is_some_and(|s| {
                            let i = s.partition_point(|&x| x < start);
                            s.get(i).is_some_and(|&x| x < end)
                        })
                    })
        })
        .collect();
    let mut i = 0;
    walk.retain(|_| {
        i += 1;
        !refused[i - 1]
    });
}

/// A callable's body's closing brace; none under recovery.
fn closing_brace(c: &Callable<'_>) -> Option<Token> {
    c.body()?
        .syntax()
        .tokens()
        .filter(|t| !t.kind.is_trivia())
        .last()
        .filter(|t| t.kind == TokenKind::RBrace)
}

/// D-NO-RETURN for `item`, a callable whose body's end a path reaches (the
/// flow walk's state there), or None where it declares no result.
pub(crate) fn at_end(parse: &Parse, item: &Item<'_>) -> Option<Diagnostic> {
    let c = item.callable()?;
    let ret = c.ret()?;
    let kind = match item.kind {
        ItemKind::Fn => "fn",
        ItemKind::Proc => "proc",
        _ => "task",
    };
    let name = item.name().map_or("", |n| n.text);
    // Where the path ends.
    let brace = closing_brace(&c)?;
    let ty = ret.0.text().trim();
    let ret_form = match ret.shape() {
        TypeShape::Named {
            path,
            optional: true,
        } => {
            let base: Vec<&str> = path.iter().map(|n| n.text).collect();
            format!("a return of type {}, or return none", base.join("."))
        }
        _ => format!("a return of type {ty}"),
    };
    let span = parse.span(brace.start, brace.end());
    let line = span.line.to_string();
    let label = format!("{kind} {name}");
    Some(
        Diagnostic::from_catalog(
            Code::NoReturn,
            span,
            &[
                ("kind", kind),
                ("name", name),
                ("ty", ty),
                ("line", &line),
                ("ret", &ret_form),
            ],
        )
        .expect("08's template, filled with its holes")
        .with_item(label),
    )
}

/// Whether loop `n`, a `repeat` or a `for`, surely runs a pass: `repeat N`
/// with N a positive integer literal, a `for` over a range of two integer
/// literals that holds a value, or over an array (whose length is fixed;
/// one of length 0 runs none). A pool, a ring, a protocol's set or any
/// other count may run none.
pub(crate) fn runs_a_pass(program: &crate::CheckedProgram<'_>, file: usize, n: Node<'_>) -> bool {
    match n.kind() {
        NodeKind::RepeatStmt => n
            .children()
            .find_map(Expr::cast)
            .and_then(int_literal)
            .is_some_and(|k| k > 0),
        NodeKind::ForStmt => {
            let Some(source) = ForStmt(n).iterable() else {
                return false;
            };
            if let Expr::Binary(b) = source
                && let Some(op @ (BinOp::Range | BinOp::RangeIncl)) = b.op()
            {
                let (Some(lo), Some(hi)) =
                    (b.lhs().and_then(int_literal), b.rhs().and_then(int_literal))
                else {
                    return false;
                };
                return if op == BinOp::Range {
                    lo < hi
                } else {
                    lo <= hi
                };
            }
            matches!(
                program.expr_types.get(&crate::NodeKey::of(file, source.syntax())),
                Some(crate::ty::Ty::Array(_, Some(len))) if *len > 0
            )
        }
        _ => false,
    }
}

/// An integer literal's value, parenthesized or not.
fn int_literal(e: Expr<'_>) -> Option<i64> {
    match e {
        Expr::Paren(p) => p.inner().and_then(int_literal),
        Expr::Literal(l) if l.kind() == LitKind::Int => crate::expr::parse_int(l.text().trim()),
        _ => None,
    }
}

/// Whether loop body `body` holds a `continue` of its own loop: one not
/// inside a loop nested in it. By a stack, not recursion.
pub(crate) fn continues(body: Node<'_>) -> bool {
    let mut todo: Vec<Node<'_>> = body.children().collect();
    while let Some(n) = todo.pop() {
        match n.kind() {
            NodeKind::ContinueStmt => return true,
            NodeKind::WhileStmt | NodeKind::LoopStmt | NodeKind::RepeatStmt | NodeKind::ForStmt => {
            }
            _ => todo.extend(n.children()),
        }
    }
    false
}
