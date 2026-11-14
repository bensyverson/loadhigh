//! A refused program has a typed AST too (design part 12 ▸ The typed AST,
//! Revision 65), with an Error node wherever typing failed; the
//! interpreter reads the tree's verdict and runs none of it.

use crate::support::{check, input, parse_clean};

fn refused(src: &str) {
    let files = parse_clean("t.ldh", src);
    let checked = check(&files);
    assert!(
        checked
            .diagnostics
            .iter()
            .any(|d| d.code.name().starts_with("D-")),
        "{src}: no error"
    );
    assert!(!checked.typed.runnable(), "{src}: runnable");
    assert!(checked.runnable().is_none(), "{src}: runnable");
    match ldh_interp::trace(&checked, &input(1, &[])) {
        Err(ldh_interp::RunError::Unsupported(u)) => assert_eq!(u.what, ldh_interp::REFUSED),
        other => panic!("{src}: expected REFUSED, got {other:?}"),
    }
}

/// A type error: its statement is an Error node.
#[test]
fn a_tree_holding_an_error_statement_is_not_run() {
    refused("var g: u8 = 0\nscene S {\n  g = true\n  loop { yield }\n}\nstart S\n");
}

/// An error of the walk's (no judge owns D-MATCH-NOT-EXHAUSTIVE): the tree
/// may hold no Error node, and its verdict still refuses it.
#[test]
fn a_tree_the_walk_refused_is_not_run() {
    refused(
        "enum M { a, b }\nvar m: M = .a\nvar g: u8 = 0\nscene S {\n  match m {\n    .a => {\n      g = 1\n    }\n  }\n  loop { yield }\n}\nstart S\n",
    );
}

/// A form the elaborator cannot build yet: D-CHECKER-GAP, never run. An
/// `asm proc` called (the typed AST holds no `asm` item, question 432
/// (5)); a range as a value was the example until question 432 made it
/// D-TYPE-MISMATCH.
#[test]
fn a_checker_gap_is_not_run() {
    refused(
        "asm proc a(t: u16 in hl) {\n  model { }\n  gb \"\"\"\n  nop\n  \"\"\"\n}\nscene S {\n  a(1)\n  loop { yield }\n}\nstart S\n",
    );
}
