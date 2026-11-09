//! The recovered conditionals, `a if c else b` and `c ? a : b`, read as the
//! `if c { a } else { b }` they stand for: `IfExpr::cond` is the condition
//! and `then_value` the value, whatever order the source wrote them in, and a
//! chain's else value is the nested conditional (leaf ClXBay).

use ldh_syntax::ast::{Expr, IfExpr};
use ldh_syntax::parse;

fn text(e: Option<Expr<'_>>) -> String {
    e.map(|e| e.syntax().text().trim().to_owned())
        .unwrap_or_default()
}

/// The parts of the `if` that `let X = …` binds: (cond, then, else).
fn parts(src: &str) -> (String, String, String) {
    let p = parse("t.ldh", src);
    let file = p.file();
    let item = file.items().next().unwrap();
    let Some(Expr::If(e)) = item.binding().unwrap().init() else {
        panic!("an if expression: {src:?}")
    };
    triple(&e)
}

fn triple(e: &IfExpr<'_>) -> (String, String, String) {
    (text(e.cond()), text(e.then_value()), text(e.else_value()))
}

fn want(c: &str, a: &str, b: &str) -> (String, String, String) {
    (c.into(), a.into(), b.into())
}

#[test]
fn every_spelling_reads_condition_then_value_then_else() {
    for src in [
        "let X = a if b else c\n",
        "let X = b ? a : c\n",
        "let X = if b { a } else { c }\n",
    ] {
        assert_eq!(parts(src), want("b", "a", "c"), "{src:?}");
    }
}

/// A chain nests one node per link, so a long one meets the tree's depth
/// limit (tests/deep.rs): an error, never a stack overflow on a walk.
#[test]
fn a_chain_past_the_depth_limit_is_too_deep() {
    let run = || {
        for link in ["a if b else ", "b ? a : "] {
            let src = format!("let X = {}c\n", link.repeat(10_000));
            let p = ldh_syntax::check("t.ldh", &src);
            let codes: Vec<&str> = p.errors().iter().map(|d| d.code.name()).collect();
            assert!(codes.contains(&"D-NESTING-TOO-DEEP"), "{codes:?}");
            assert!(!codes.contains(&"D-COND-SPELLING"), "{codes:?}");
            let _ = format!("{:?}", p.root()).len();
            assert_eq!(p.reprint(), src);
        }
    };
    std::thread::Builder::new()
        .stack_size(2 << 20)
        .spawn(run)
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn a_chain_nests_to_the_right() {
    for src in [
        "let X = a if b else c if d else e\n",
        "let X = b ? a : d ? c : e\n",
    ] {
        let p = parse("t.ldh", src);
        let file = p.file();
        let item = file.items().next().unwrap();
        let Some(Expr::If(outer)) = item.binding().unwrap().init() else {
            panic!("{src:?}")
        };
        assert_eq!(text(outer.cond()), "b", "{src:?}");
        assert_eq!(text(outer.then_value()), "a", "{src:?}");
        let Some(Expr::If(inner)) = outer.else_value() else {
            panic!("the else value is the nested conditional: {src:?}")
        };
        assert_eq!(triple(&inner), want("d", "c", "e"), "{src:?}");
    }
}
