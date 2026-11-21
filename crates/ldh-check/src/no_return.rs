//! D-NO-RETURN (rulings ▸ Hundred-twenty-first round 5; 08 Revision 1215):
//! a `fn`, `proc` or `task` that declares a result returns a value of it
//! on every path that reaches its body's end; an optional result returns
//! `none` explicitly, with no implicit one at the end. Whether a path
//! reaches the end is the flow walk's judgment (optional_flow.rs), the one
//! D-ELSE-MUST-LEAVE makes of an `else`, so a `goto`, the trail's own
//! `kill`, a loop with no exit, a counted loop every pass of which leaves
//! (08 Revisions 1201 and 1202) and a call of a callable that cannot
//! return (08 Revision 1260; question 983 (b)) end a path for both rules
//! alike; a call that only may stop the trail ends none. A result type
//! refused for itself (`-> pool Rock`, `-> u8?`, a name that declares
//! nothing) is that error's alone: the fix may be to drop it. So is a call
//! statement headed by an undeclared name, which may be the way out
//! misspelled; and a body the parser could not read is not judged.

use std::cell::OnceCell;
use std::collections::{HashMap, HashSet};

use ldh_diag::{Code, Diagnostic, Severity};
use ldh_syntax::ast::{BinOp, Callable, Expr, ForStmt, Item, ItemKind, LitKind, Node, TypeShape};
use ldh_syntax::{NodeKind, Parse, Token, TokenKind};

use crate::const_values::ConstValues;
use crate::program::{NodeKey, Resolution};
use crate::symbols::Def;

/// Drops each D-NO-RETURN of `walk` (the CST passes') that another error
/// of `walk` or of `elab` (the elaborator's, the desugarer's and the
/// resolver's, before the merge can drop one beside the passes' errors:
/// owners.rs) is the cause of: one starting in the callable's written
/// result type, or a D-UNKNOWN-NAME heading a call statement of its body
/// (`retrun(x)`), which may be a misspelled `return` or `goto`, or a
/// misspelled call of a callable that never returns (question 983 (b);
/// review rv210 F6). Linear: one pass over the items, and over the body
/// of each callable a D-NO-RETURN names; the errors' starts sorted per
/// file.
pub(crate) fn beside_other_errors(
    files: &[Parse],
    walk: &mut Vec<Diagnostic>,
    elab: &[&[Diagnostic]],
) {
    if !walk.iter().any(|d| d.code == Code::NoReturn) {
        return;
    }
    // Each callable's closing brace, by file and byte, to its result type's
    // range and its body.
    let mut results: HashMap<(&str, usize), Judged<'_>> = HashMap::new();
    for parse in files {
        for item in parse.file().items() {
            if let Some(c) = item.callable()
                && let Some(ret) = c.ret()
                && let Some(body) = c.body()
                && let Some(brace) = closing_brace(&c)
            {
                let judged = Judged {
                    result: ret.0.range(),
                    body: body.0,
                };
                results.insert((parse.file_name(), brace.start), judged);
            }
        }
    }
    let mut errors: HashMap<&str, Vec<usize>> = HashMap::new();
    let mut unknown: HashSet<(&str, usize)> = HashSet::new();
    for d in walk.iter().chain(elab.iter().flat_map(|ds| ds.iter())) {
        if d.severity == Severity::Error && d.code != Code::NoReturn {
            errors
                .entry(&d.primary.file)
                .or_default()
                .push(d.primary.start);
            if d.code == Code::UnknownName {
                unknown.insert((&d.primary.file, d.primary.start));
            }
        }
    }
    for starts in errors.values_mut() {
        starts.sort_unstable();
    }
    let explained = |d: &Diagnostic| {
        let file = d.primary.file.as_str();
        let Some(&Judged {
            result: (start, end),
            body,
        }) = results.get(&(file, d.primary.start))
        else {
            return false;
        };
        let in_result = errors.get(file).is_some_and(|s| {
            let i = s.partition_point(|&x| x < start);
            s.get(i).is_some_and(|&x| x < end)
        });
        in_result || (!unknown.is_empty() && unknown_call(body, |at| unknown.contains(&(file, at))))
    };
    let refused: Vec<bool> = walk
        .iter()
        .map(|d| d.code == Code::NoReturn && explained(d))
        .collect();
    let mut i = 0;
    walk.retain(|_| {
        i += 1;
        !refused[i - 1]
    });
}

/// A callable a D-NO-RETURN may name: its written result type's range, and
/// its body.
#[derive(Clone, Copy)]
struct Judged<'a> {
    result: (usize, usize),
    body: Node<'a>,
}

/// Whether `body` holds a call statement whose first byte `unknown` says
/// an undeclared name starts at. By a stack, not recursion.
fn unknown_call(body: Node<'_>, unknown: impl Fn(usize) -> bool) -> bool {
    let mut todo = vec![body];
    while let Some(n) = todo.pop() {
        if n.kind() == NodeKind::CallStmt && unknown(n.range().0) {
            return true;
        }
        todo.extend(n.children());
    }
    false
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
/// with N a positive count, a `for` over a range of two counts that holds
/// a value, over an array (whose length is fixed; one of length 0 runs
/// none) or over a table with rows. A count is an integer literal or a
/// top-level `let` the checker folds (const_values.rs, built at its first
/// use in `consts`). A pool, a ring, a protocol's set or any other count
/// may run none.
pub(crate) fn runs_a_pass<'a>(
    program: &crate::CheckedProgram<'a>,
    consts: &OnceCell<ConstValues<'a>>,
    file: usize,
    n: Node<'a>,
) -> bool {
    let count = |e: Expr<'a>| count(program, consts, file, e);
    match n.kind() {
        NodeKind::RepeatStmt => n
            .children()
            .find_map(Expr::cast)
            .and_then(count)
            .is_some_and(|k| k > 0),
        NodeKind::ForStmt => {
            let Some(source) = ForStmt(n).iterable() else {
                return false;
            };
            if let Expr::Binary(b) = source
                && let Some(op @ (BinOp::Range | BinOp::RangeIncl)) = b.op()
            {
                let (Some(lo), Some(hi)) = (b.lhs().and_then(count), b.rhs().and_then(count))
                else {
                    return false;
                };
                return if op == BinOp::Range {
                    lo < hi
                } else {
                    lo <= hi
                };
            }
            let key = NodeKey::of(file, source.syntax());
            if let Expr::Name(name) = source
                && program.resolutions.get(&key) == Some(&Resolution::Item(Def::Table))
                && let Some(t) = name.name().and_then(|t| program.symbols.tables.get(t.text))
            {
                return t.rows.is_some_and(|r| r > 0);
            }
            matches!(
                program.expr_types.get(&key),
                Some(crate::ty::Ty::Array(_, Some(len))) if *len > 0
            )
        }
        _ => false,
    }
}

/// The value of count `e`: an integer literal, parenthesized or not, or a
/// name of a top-level `let` the checker folds to an integer.
fn count<'a>(
    program: &crate::CheckedProgram<'a>,
    consts: &OnceCell<ConstValues<'a>>,
    file: usize,
    e: Expr<'a>,
) -> Option<i64> {
    match e {
        Expr::Paren(p) => p.inner().and_then(|e| count(program, consts, file, e)),
        Expr::Literal(l) if l.kind() == LitKind::Int => crate::expr::parse_int(l.text().trim()),
        Expr::Name(name)
            if program.resolutions.get(&NodeKey::of(file, name.0))
                == Some(&Resolution::Item(Def::Const)) =>
        {
            let text = name.name()?.text;
            consts
                .get_or_init(|| crate::const_values::index(program.files))
                .integer(text)
        }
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
