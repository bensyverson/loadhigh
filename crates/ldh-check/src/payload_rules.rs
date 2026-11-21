//! The rules on a union variant's payload (03 ▸ Unions), which binds to the
//! variant's fields as a call's arguments bind to its parameters
//! (arg_binding.rs): D-ARG-ORDER, D-ARG-TWICE, D-UNKNOWN-NAME for a label
//! naming no field, and D-ARG-COUNT for a field left unbound, an argument
//! too many and parentheses on a variant with no payload (`Act.Idle()`).
//! The elaborator runs them where it decides the union of a variant's call
//! (elab/payload_checks.rs; design part 12 ▸ Where the checks no judge owns
//! live), reading the CST as the walk did; the walk's D-ARG-COUNT for a
//! call and for a payload variant written bare (`.Move`) shares [`count`]
//! (args.rs).

use ldh_diag::{Code, Diagnostic};
use ldh_syntax::Parse;
use ldh_syntax::ast::{Arg, CallExpr, Node};

use crate::arg_binding::{first_misplaced, param_for};
use crate::symbols::FieldSig;
use crate::ty::Ty;

/// The diagnostics of one payload, in `parse`.
pub(crate) struct PayloadRules<'p> {
    parse: &'p Parse,
    pub diags: Vec<Diagnostic>,
}

impl<'p> PayloadRules<'p> {
    pub fn new(parse: &'p Parse) -> Self {
        PayloadRules {
            parse,
            diags: Vec::new(),
        }
    }

    fn report(&mut self, code: Code, (start, end): (usize, usize), args: &[(&str, &str)]) {
        let d = Diagnostic::from_catalog(code, self.parse.span(start, end), args)
            .expect("08's template, filled with its holes");
        self.diags.push(d);
    }

    /// Every rule on call `c` of variant `callee` (`Act.Heal`), whose
    /// payload's fields are `fields`.
    pub fn call(&mut self, c: CallExpr<'_>, callee: &str, fields: &[FieldSig<'_>]) {
        let args: Vec<Arg<'_>> = c.args().collect();
        if fields.is_empty() && args.is_empty() {
            self.parens_on_bare(c, callee);
            return;
        }
        self.binding(callee, fields, &args);
        for a in &args {
            self.label(callee, fields, *a);
        }
        self.count(c.syntax(), callee, fields, &args);
    }

    /// D-ARG-ORDER at the first positional argument after a labeled one,
    /// and D-ARG-TWICE at each label naming a field an earlier argument
    /// binds.
    fn binding(&mut self, callee: &str, fields: &[FieldSig<'_>], args: &[Arg<'_>]) {
        if let Some(i) = first_misplaced(args) {
            let label = args[..i]
                .iter()
                .rev()
                .find_map(|a| a.label())
                .map_or("", |l| l.text);
            let arg = args[i].0.text();
            self.report(
                Code::ArgOrder,
                args[i].0.range(),
                &[("callee", callee), ("arg", arg), ("label", label)],
            );
            if let Some(d) = self.diags.last_mut() {
                *d = crate::arg_binding::with_order_fix(d.clone(), self.parse, fields, args);
            }
        }
        for (i, a) in args.iter().enumerate() {
            let Some(l) = a.label() else { continue };
            let Some(field) = fields.iter().find(|f| f.name == l.text) else {
                continue;
            };
            if param_for(fields, args, i).is_none() {
                self.report(
                    Code::ArgTwice,
                    (l.token.start, l.token.end()),
                    &[("callee", callee), ("param", field.name)],
                );
            }
        }
    }

    /// D-UNKNOWN-NAME for argument `a`'s label when it names none of
    /// `fields`, as `callee.label`.
    fn label(&mut self, callee: &str, fields: &[FieldSig<'_>], a: Arg<'_>) {
        let Some(l) = a.label() else { return };
        if fields.iter().any(|f| f.name == l.text) {
            return;
        }
        let name = format!("{callee}.{}", l.text);
        let near = crate::nearest::closest(l.text, fields.iter().map(|f| f.name));
        let nearest: Vec<String> = near.iter().map(|n| format!("{callee}.{n}")).collect();
        let span = self.parse.span(l.token.start, l.token.end());
        let d = if nearest.is_empty() {
            Diagnostic::from_catalog_also(Code::UnknownName, span, &[("name", &name)])
                .expect("08's second wording for D-UNKNOWN-NAME")
        } else {
            let nearest = nearest.join(", ");
            Diagnostic::from_catalog(
                Code::UnknownName,
                span,
                &[("name", &name), ("nearest", &nearest)],
            )
            .expect("08's template for D-UNKNOWN-NAME")
        };
        self.diags.push(d);
    }

    /// D-ARG-COUNT over `node`: more arguments than `fields`, or a field
    /// without a default no argument binds (not after a misplaced
    /// argument, which may have been meant for it).
    fn count(&mut self, node: Node<'_>, callee: &str, fields: &[FieldSig<'_>], args: &[Arg<'_>]) {
        if let Some(d) = count(self.parse, node, callee, fields, args) {
            self.diags.push(d);
        }
    }

    /// D-ARG-COUNT for `Act.Idle()`: the variant has no payload, so it is
    /// written without parentheses.
    fn parens_on_bare(&mut self, c: CallExpr<'_>, callee: &str) {
        let written = c.callee().map_or(callee, |e| e.syntax().text());
        let remedy = format!("write {written}, without parentheses");
        let (start, end) = c.syntax().range();
        let d = Diagnostic::from_catalog(
            Code::ArgCount,
            self.parse.span(start, end),
            &[
                ("callee", callee),
                ("takes", "no payload"),
                ("passes", "an empty ()"),
            ],
        )
        .expect("08's template for D-ARG-COUNT")
        .with_remedy(remedy);
        self.diags.push(d);
    }
}

/// D-ARG-COUNT over `node` for a call of `callee` binding `args` to
/// `params`: more arguments than parameters, or a parameter without a
/// default no argument binds. After a misplaced positional argument
/// (D-ARG-ORDER) an unbound parameter is not reported, since that argument
/// may have been meant for it.
pub(crate) fn count(
    parse: &Parse,
    node: Node<'_>,
    callee: &str,
    params: &[FieldSig<'_>],
    args: &[Arg<'_>],
) -> Option<Diagnostic> {
    let (start, end) = node.range();
    count_over(parse.span(start, end), callee, params, args)
}

/// [`count`] over `span`.
pub(crate) fn count_over(
    span: ldh_diag::Span,
    callee: &str,
    params: &[FieldSig<'_>],
    args: &[Arg<'_>],
) -> Option<Diagnostic> {
    if args.len() > params.len() {
        let n = params.len();
        let takes = format!("{n} argument{}", if n == 1 { "" } else { "s" });
        let passes = args.len().to_string();
        let d = Diagnostic::from_catalog(
            Code::ArgCount,
            span,
            &[("callee", callee), ("takes", &takes), ("passes", &passes)],
        )
        .expect("08's template for D-ARG-COUNT");
        return Some(d);
    }
    if first_misplaced(args).is_some() {
        return None;
    }
    let bound: Vec<&str> = (0..args.len())
        .filter_map(|i| param_for(params, args, i).map(|(_, p)| p.name))
        .collect();
    let missing: Vec<String> = params
        .iter()
        .filter(|p| !p.defaulted && !bound.contains(&p.name))
        .map(|p| match p.ty {
            // A built-in parameter whose type the call decides
            // (`settile`'s tile) or the design does not state.
            Ty::Unknown => p.name.to_owned(),
            _ => format!("{}: {}", p.name, p.ty),
        })
        .collect();
    if missing.is_empty() {
        return None;
    }
    let d = Diagnostic::from_catalog_also(
        Code::ArgCount,
        span,
        &[("callee", callee), ("params", &missing.join(", "))],
    )
    .expect("08's second wording for D-ARG-COUNT");
    Some(d)
}
