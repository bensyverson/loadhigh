//! Review rv60's probes of 0affd34's `-d` (a `Dir` negated is its unit
//! `v2` negated, 04 Revision 116): ldh-interp holds a `Dir` as its `u8`
//! tag and reads the checker's type of the operand to tell them apart.

use crate::support::{input, run};

const DECLS: &str = "var pos: v2 = (10, 20)\nvar ok: bool = false\n\
var facing: Dir = .left\nvar ds: Dir[2]\n\
var n: u8 = 3\n\
fn way(d: Dir) -> Dir {\n  return d\n}\n\
fn neg(d: Dir) -> v2 {\n  return -d\n}\n\
proc put(v: v2) {\n  pos = v\n}\n";

fn ok_after(stmts: &str) -> i64 {
    let src = format!(
        "game T {{ target: dmg, edition: 1 }}\n{DECLS}\
         scene S {{\n{stmts}\n  loop {{ yield }}\n}}\nstart S\n"
    );
    let parse = ldh_syntax::check("t.ldh", &src);
    assert!(parse.errors().is_empty(), "{:?}", parse.errors());
    let files = vec![parse];
    let checked = crate::support::check(&files);
    let errs: Vec<_> = checked
        .diagnostics
        .iter()
        .filter(|d| d.code.name().starts_with("D-"))
        .map(|d| d.message.clone())
        .collect();
    assert!(errs.is_empty(), "{stmts}: refused {errs:?}");
    let r = run(&files, &input(1, &[])).unwrap_or_else(|e| panic!("{stmts}: {e:?}"));
    r.last().expect("a record").vars["ok"]
}

/// What held: `-d` through a global, a parenthesized operand, an array
/// element, a call, a function's return, an argument, a double negation,
/// an `if`, and a `Dir?` unwrapped.
#[test]
fn rv60_ok_negated_dir_positions() {
    let mut bad = Vec::new();
    for (stmts, want) in [
        ("  pos = -facing", "(1, 0)"),
        ("  pos = -(facing)", "(1, 0)"),
        ("  pos = -((facing))", "(1, 0)"),
        ("  ds[1] = .right\n  pos = -ds[1]", "(-1, 0)"),
        ("  pos = -ds[n - 3]", "(0, 1)"),
        ("  pos = -way(.down)", "(0, -1)"),
        ("  pos = neg(.up)", "(0, 1)"),
        ("  put(-facing)", "(1, 0)"),
        ("  pos = -(-facing)", "(-1, 0)"),
        ("  pos = -(if ok { facing } else { Dir.up })", "(0, 1)"),
        ("  let d = facing\n  pos = -d", "(1, 0)"),
        ("  let v: v2 = -facing\n  pos = v", "(1, 0)"),
        ("  pos = -facing * 2", "(2, 0)"),
        ("  pos = 2 * -facing", "(2, 0)"),
        ("  pos = pos - -facing", "(9, 20)"),
        ("  pos -= -facing", "(9, 20)"),
        ("  pos = -facing + -Dir.up", "(1, 1)"),
    ] {
        let s = format!("{stmts}\n  ok = pos == {want}");
        let got = std::panic::catch_unwind(|| ok_after(&s));
        match got {
            Ok(1) => {}
            Ok(v) => bad.push(format!("{stmts}: ok = {v}")),
            Err(e) => bad.push(format!(
                "{stmts}: {}",
                e.downcast_ref::<String>().cloned().unwrap_or_default()
            )),
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}
