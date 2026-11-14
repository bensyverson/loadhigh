//! The array rule `[for NAME in A..B: EXPR]` (03 ▸ Arrays; rulings ▸
//! Thirty-third round 1, open question 69): an array of B - A elements,
//! whose length a declaration checks (D-TYPE-MISMATCH). In a top-level
//! `let` it is evaluated at compile time, by the interpreter and the
//! backend, not here, and what it may read is const_let.rs's rule; anywhere
//! else it is a fill, so an expression that uses the name or reads
//! run-time state is D-ARRAY-RULE-NOT-FILL, a CST post-pass ([`check`]).
//!
//! The name is Unknown in the walk's expression: 03 makes it a `u16`
//! unless the context asks otherwise, which the one-pass typing cannot
//! settle before the expression is typed (03 ▸ Inference, rule 4).

use ldh_diag::{Code, Diagnostic};
use ldh_syntax::ast::{ArrayRule, Item, ItemKind, Node};
use ldh_syntax::{NodeKind, Parse};

use crate::check::{Checker, Local, LocalKind};
use crate::program::{CheckedProgram, NodeKey, Resolution};
use crate::symbols::Def;
use crate::ty::Ty;

impl<'a> Checker<'a, '_> {
    /// Types rule `r` where `want` is expected: an array of the expected
    /// element type (or the expression's) and B - A elements, when both
    /// bounds are integer literals; Unknown otherwise.
    pub fn array_rule(&mut self, r: ArrayRule<'a>, want: &Ty) -> Ty {
        let from = r.from().map(|e| self.expr(e));
        let to = r.to().map(|e| self.expr(e));
        let elem_want = match want {
            Ty::Array(elem, _) => (**elem).clone(),
            _ => Ty::Unknown,
        };
        self.push();
        if let Some(name) = r.name() {
            let local = Local {
                ty: Ty::Unknown,
                kind: LocalKind::Let,
            };
            self.bind(name, &format!("array rule name {}", name.text), local);
        }
        let got = r
            .body()
            .map_or(Ty::Unknown, |b| self.expr_expecting(b, &elem_want));
        self.pop();
        let len = match (from, to) {
            (Some(Ty::IntLit(a)), Some(Ty::IntLit(b))) if b >= a => u32::try_from(b - a).ok(),
            _ => None,
        };
        // A nested rule's own type, so its length is compared and named.
        let elem = match got {
            Ty::Array(..) => got,
            _ if elem_want.is_known() => elem_want,
            _ => got,
        };
        match len {
            Some(n) if elem.is_known() => Ty::Array(Box::new(elem), Some(n)),
            _ => Ty::Unknown,
        }
    }
}

/// D-ARRAY-RULE-NOT-FILL for every fill of `program`: each array rule
/// outside a top-level `let`, read with the side tables' resolutions (a
/// CST post-pass, moved from the walk: question 428 (c); design part 12 ▸
/// Where the checks no judge owns live). An item refused for its name is
/// not read, as the walk never read one.
pub(crate) fn check(program: &CheckedProgram<'_>) -> Vec<Diagnostic> {
    let mut out = Vec::new();
    for (file, parse) in program.files.iter().enumerate() {
        let own = crate::use_scope::file_symbols(&program.symbols, program.files, file);
        let syms = own.as_deref().unwrap_or(&program.symbols);
        let fills = Fills {
            program,
            syms,
            file,
        };
        for item in parse.file().items() {
            if item.kind == ItemKind::Const || syms.refused(&item) {
                continue;
            }
            let mut stack = vec![Node::new(item.syntax(), item.source_text())];
            while let Some(n) = stack.pop() {
                if let Some(r) = ArrayRule::cast(n)
                    && let Some(d) = fills.fill(parse, &item, r)
                {
                    out.push(d);
                }
                let children: Vec<Node<'_>> = n.children().collect();
                stack.extend(children.into_iter().rev());
            }
        }
    }
    out
}

/// The fills of one file: its symbols and the program's resolutions.
struct Fills<'p, 'a> {
    program: &'p CheckedProgram<'a>,
    syms: &'p crate::symbols::Symbols<'a>,
    file: usize,
}

impl Fills<'_, '_> {
    /// D-ARRAY-RULE-NOT-FILL at the first name or call in rule `r`'s
    /// expression that is not constant: the rule's own name, a local, a
    /// parameter, a field, a `var`, or a proc or task call. A `fn` call
    /// counts as constant, and a built-in other than `rand` is not judged.
    fn fill(&self, parse: &Parse, item: &Item<'_>, r: ArrayRule<'_>) -> Option<Diagnostic> {
        let (body, name) = (r.body()?, r.name()?);
        let (at, what) = self.not_constant(body.syntax(), name.text)?;
        let d = Diagnostic::from_catalog(
            Code::ArrayRuleNotFill,
            parse.span(at.range().0, at.range().1),
            &[("what", &what), ("expr", at.text())],
        )
        .expect("08's template for D-ARRAY-RULE-NOT-FILL");
        Some(d.with_item(crate::tile_handles::label(item, at.range().0)))
    }

    fn not_constant<'n>(&self, n: Node<'n>, name: &str) -> Option<(Node<'n>, String)> {
        let resolution = |n: Node<'_>| self.program.resolutions.get(&NodeKey::of(self.file, n));
        match n.kind() {
            // A nested rule checks its own expression.
            NodeKind::ArrayRule => return None,
            NodeKind::NameRef => {
                let text = n.text();
                let what = match resolution(n)? {
                    Resolution::Local if text == name => format!("its name {text}"),
                    Resolution::Local => format!("local {text}"),
                    Resolution::Param => format!("parameter {text}"),
                    Resolution::OwnerField | Resolution::ActorField => format!("field {text}"),
                    Resolution::Item(Def::Var) => format!("var {text}"),
                    _ => return None,
                };
                return Some((n, what));
            }
            NodeKind::CallExpr => {
                if let Some(callee) = n
                    .children()
                    .next()
                    .filter(|c| c.kind() == NodeKind::NameRef)
                {
                    let text = callee.text();
                    let what = match resolution(callee) {
                        Some(Resolution::Item(Def::Proc)) => Some(format!("proc {text}")),
                        Some(Resolution::Item(Def::Task)) => Some(format!("task {text}")),
                        _ if text == "rand" && self.syms.def(text).is_none() => {
                            Some("proc rand".into())
                        }
                        _ => None,
                    };
                    if let Some(what) = what {
                        return Some((n, what));
                    }
                }
            }
            _ => {}
        }
        n.children().find_map(|c| self.not_constant(c, name))
    }
}
