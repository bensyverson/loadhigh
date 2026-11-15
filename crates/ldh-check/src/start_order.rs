//! D-VAR-NOT-STARTED (question 558 (b), rulings ▸ Eighty-ninth round 2):
//! every top-level `var` starts at power-on in declaration order, file by
//! file in the program's order (04 ▸ Power-on), so a `var`'s start that
//! reads a `var` declared at or after it reads a value that does not exist
//! yet. Its start is its initializer outside a stored template's holes,
//! the defaults it reaches, and the bodies of the `fn`s either calls
//! (start_reach.rs); with no initializer, its type's defaults. Once per
//! `var` and `var` read, at the first place, the read labeled when it is
//! not in the initializer itself.
//!
//! A top-level `let` reading a `var` at all is D-LET-NOT-CONSTANT's, and a
//! `let` read is a constant, so neither is judged here. A proc's call is
//! D-PROC-IN-EXPRESSION's at the `var`, so its body is not followed.

use std::collections::HashMap;

use ldh_diag::{Code, Diagnostic};
use ldh_syntax::NodeKind;
use ldh_syntax::ast::ItemKind;

use crate::program::{CheckedProgram, NodeKey, Resolution};
use crate::start_reach::Defaults;
use crate::start_walk::{Body, fn_bodies, walk_start};
use crate::symbols::Def;
use crate::tile_handles::label;

/// A `var` a start reads early: its name, the range in the start's `var`
/// through which it is reached, and, when the read is not in the
/// initializer itself, its file, range and body.
type Early<'a> = (
    &'a str,
    (usize, usize),
    Option<(usize, (usize, usize), Body<'a>)>,
);

/// The diagnostics of every top-level `var`'s start in `program`.
pub(crate) fn check<'a>(program: &CheckedProgram<'a>, defaults: &Defaults<'a>) -> Vec<Diagnostic> {
    // Where each `var` is declared, the first of a name (a second is
    // D-DECLARED-TWICE).
    let mut declared: HashMap<&str, (usize, usize)> = HashMap::new();
    for (file, parse) in program.files.iter().enumerate() {
        for item in parse.file().items().filter(|i| i.kind == ItemKind::Var) {
            if let Some(name) = item.binding().and_then(|b| b.name()) {
                declared
                    .entry(name.text)
                    .or_insert((file, name.token.start));
            }
        }
    }
    if declared.is_empty() {
        return Vec::new();
    }
    let fns = fn_bodies(program);
    let mut out = Vec::new();
    for (file, parse) in program.files.iter().enumerate() {
        for item in parse.file().items().filter(|i| i.kind == ItemKind::Var) {
            let Some(name) = item.binding().and_then(|b| b.name()) else {
                continue;
            };
            let var = name.text;
            let here = (file, name.token.start);
            let has_init = item.binding().and_then(|b| b.init()).is_some();
            // Each `var` read early, at its first place.
            let mut early: Vec<Early<'a>> = Vec::new();
            walk_start(program, defaults, file, &item, Some(&fns), |v| {
                if v.node.kind() != NodeKind::NameRef
                    || program.resolutions.get(&NodeKey::of(v.file, v.node))
                        != Some(&Resolution::Item(Def::Var))
                {
                    return;
                }
                let read = v.node.text().trim();
                if declared.get(read).is_none_or(|at| *at < here)
                    || early.iter().any(|e| e.0 == read)
                {
                    return;
                }
                let inner = (v.body != Body::Init).then(|| (v.file, v.node.range(), v.body));
                early.push((read, v.root, inner));
            });
            for (read, root, inner) in early {
                let reader = if has_init {
                    format!("the initializer of var {var}")
                } else {
                    format!("the start of var {var}")
                };
                let span = parse.span(root.0, root.1);
                let args = [("reader", reader.as_str()), ("read", read), ("var", var)];
                let d = if read == var {
                    Diagnostic::from_catalog_also(Code::VarNotStarted, span, &args).map(|d| {
                        d.with_remedy(format!("start {var} at a constant and set it in a script"))
                    })
                } else {
                    Diagnostic::from_catalog(Code::VarNotStarted, span, &args)
                }
                .expect("08's template for D-VAR-NOT-STARTED");
                let d = match inner {
                    Some((f, (s, e), body)) => {
                        let who = match body {
                            Body::Default(i) => defaults.list[i].describe(),
                            Body::Fn(name) => format!("fn {name}"),
                            Body::Init => String::new(),
                        };
                        d.with_label(program.files[f].span(s, e), format!("{who} reads {read}"))
                    }
                    None => d,
                };
                out.push(d.with_item(label(&item, root.0)));
            }
        }
    }
    out
}
