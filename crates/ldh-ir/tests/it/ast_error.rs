//! The Error nodes of a refused program's tree (design part 12 ▸ The typed
//! AST, Revision 65): an expression, a statement and a type where typing
//! failed, printed so a reader sees where, and the verdict the executors
//! read before running anything.

use ldh_ir::ast::*;

use crate::ast_fixture::*;

#[test]
fn an_error_expression_prints_as_error() {
    let e = Expr {
        ty: Type::Error,
        origin: at(),
        kind: ExprKind::Error,
    };
    assert_eq!(show(&e), "<error>");
}

#[test]
fn an_error_type_prints_as_error() {
    let p = program();
    assert_eq!(Printer::new(&p).ty(&Type::Error), "<error>");
}

#[test]
fn an_error_statement_prints_as_error() {
    let p = program();
    let ls = locals();
    let s = Stmt {
        origin: at(),
        kind: StmtKind::Error,
    };
    assert_eq!(
        Printer::new(&p).in_scope(scope(&ls)).block(&vec![s]),
        "<error>\n"
    );
}

/// A tree nobody judged is not runnable: the default verdict refuses.
#[test]
fn a_program_is_refused_until_the_checker_accepts_it() {
    assert_eq!(Program::default().verdict, Verdict::Refused);
    let accepted = Program {
        verdict: Verdict::Accepted,
        ..Program::default()
    };
    assert!(accepted.runnable());
    assert!(!Program::default().runnable());
}
