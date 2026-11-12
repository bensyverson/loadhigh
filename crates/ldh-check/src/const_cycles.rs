//! D-RECURSION in its second wording, `let A reads itself via B`: a
//! top-level `let` is evaluated at compile time (03 ▸ Inference), so one
//! whose value reads itself, through other `let`s or the `fn`s it calls,
//! has no value (`let A = B; let B = A`, or `let A = f()` with `f` reading
//! `A`). The interpreter stops on it (`Limit::ConstantCycle`); the checker
//! refuses it, once per cycle, at the first `let` of the cycle in source
//! order, as D-EVENT-CYCLE reports each cycle of events once. A cycle of
//! `fn`s alone is the callables' D-RECURSION (effects/callables.rs).

use std::collections::HashMap;

use ldh_diag::{Code, Diagnostic};
use ldh_syntax::NodeKind;
use ldh_syntax::ast::{ItemKind, Node};

use crate::program::{CheckedProgram, NodeKey, Resolution};
use crate::symbols::Def;

const REMEDY: &str = "give one of them a value that reads none of the others";

/// A top-level `let` or `fn`: where its name is, and the `let`s and
/// `fn`s it names, in source order.
struct Decl<'a> {
    name: &'a str,
    is_let: bool,
    file: usize,
    at: (usize, usize),
    reads: Vec<&'a str>,
}

/// The `let`s and `fn`s `n` names, by the checker's resolution, in source
/// order.
fn reads<'a>(program: &CheckedProgram<'a>, file: usize, n: Node<'a>) -> Vec<&'a str> {
    let source = n.source;
    n.node
        .descendants()
        .into_iter()
        .map(|d| Node::new(d, source))
        .filter(|d| d.kind() == NodeKind::NameRef)
        .filter(|d| {
            matches!(
                program.resolutions.get(&NodeKey::of(file, *d)),
                Some(Resolution::Item(Def::Const | Def::Fn))
            )
        })
        .map(|d| d.text().trim())
        .collect()
}

/// Every top-level `let` and `fn` of the program, in source order.
fn decls<'a>(program: &CheckedProgram<'a>) -> Vec<Decl<'a>> {
    let mut out = Vec::new();
    for (file, parse) in program.files.iter().enumerate() {
        for item in parse.file().items() {
            let node = Node::new(item.syntax(), item.source_text());
            let (name, body, is_let) = match item.kind {
                ItemKind::Const => {
                    let Some(b) = item.binding() else { continue };
                    let (Some(name), Some(init)) = (b.name(), b.init()) else {
                        continue;
                    };
                    (name, init.syntax(), true)
                }
                ItemKind::Fn => match item.name() {
                    Some(name) => (name, node, false),
                    None => continue,
                },
                _ => continue,
            };
            out.push(Decl {
                name: name.text,
                is_let,
                file,
                at: (name.token.start, name.token.end()),
                reads: reads(program, file, body),
            });
        }
    }
    out
}

/// The strongly connected sets of `edges` over `0..n`, each a component
/// id per vertex (Kosaraju's, iterative, linear in the graph).
fn components(n: usize, edges: &[Vec<usize>]) -> Vec<usize> {
    let mut order = Vec::with_capacity(n);
    let mut seen = vec![false; n];
    for s in 0..n {
        if seen[s] {
            continue;
        }
        seen[s] = true;
        let mut stack = vec![(s, 0usize)];
        while let Some((v, i)) = stack.pop() {
            if let Some(&w) = edges[v].get(i) {
                stack.push((v, i + 1));
                if !seen[w] {
                    seen[w] = true;
                    stack.push((w, 0));
                }
            } else {
                order.push(v);
            }
        }
    }
    let mut back = vec![Vec::new(); n];
    for (v, ws) in edges.iter().enumerate() {
        for &w in ws {
            back[w].push(v);
        }
    }
    let mut comp = vec![usize::MAX; n];
    for (c, &s) in order.iter().rev().enumerate() {
        if comp[s] != usize::MAX {
            continue;
        }
        comp[s] = c;
        let mut stack = vec![s];
        while let Some(v) = stack.pop() {
            for &w in &back[v] {
                if comp[w] == usize::MAX {
                    comp[w] = c;
                    stack.push(w);
                }
            }
        }
    }
    comp
}

/// D-RECURSION at each cycle of top-level `let`s, through `fn`s or not.
pub(crate) fn check(program: &CheckedProgram<'_>) -> Vec<Diagnostic> {
    let decls = decls(program);
    let index: HashMap<&str, usize> = decls.iter().enumerate().map(|(i, d)| (d.name, i)).collect();
    let edges: Vec<Vec<usize>> = decls
        .iter()
        .map(|d| {
            d.reads
                .iter()
                .filter_map(|r| index.get(r).copied())
                .collect()
        })
        .collect();
    let comp = components(decls.len(), &edges);
    let mut size: HashMap<usize, usize> = HashMap::new();
    for c in &comp {
        *size.entry(*c).or_default() += 1;
    }
    let mut reported = Vec::new();
    let mut out = Vec::new();
    for (i, d) in decls.iter().enumerate() {
        let c = comp[i];
        let cyclic = size[&c] > 1 || edges[i].contains(&i);
        if !d.is_let || !cyclic || reported.contains(&c) {
            continue;
        }
        reported.push(c);
        let Some(&next) = edges[i].iter().find(|&&w| comp[w] == c) else {
            continue;
        };
        let parse = &program.files[d.file];
        let d = Diagnostic::from_catalog_also(
            Code::Recursion,
            parse.span(d.at.0, d.at.1),
            &[("kind", "let"), ("name", d.name), ("via", decls[next].name)],
        )
        .expect("08's second wording for D-RECURSION")
        .with_remedy(REMEDY)
        .with_item(format!("let {}", d.name));
        out.push(d);
    }
    out
}
