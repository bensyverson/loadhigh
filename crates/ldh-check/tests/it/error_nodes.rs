//! Every program that parses gets a typed AST (design part 12 ▸ The typed
//! AST, Revision 65): a refused one holds an Error node wherever typing
//! failed, and its verdict says so; an elaborator defect with no
//! diagnostic is D-CHECKER-GAP, so it never leaves a program accepted
//! (fail closed); and an Error is poison, so nothing reports through it
//! (rulings ▸ Fifty-eighth round: one fault, one error).

use ldh_ir::ast::{Printer, Type, Verdict};

fn checked(src: &str) -> (Vec<String>, ldh_ir::ast::Program) {
    let parses = [ldh_syntax::check("t.ldh", src)];
    let c = ldh_check::check(&parses);
    let ds = c
        .diagnostics
        .iter()
        .map(|d| format!("{} {}", d.code.name(), d.message))
        .collect();
    (ds, c.typed)
}

fn errors(ds: &[String]) -> Vec<&String> {
    ds.iter().filter(|d| d.starts_with("D-")).collect()
}

#[test]
fn a_clean_program_is_accepted_and_holds_no_error() {
    let (ds, typed) = checked("var g: u8 = 0\nproc p() {\n  g = 1\n}\n");
    assert!(ds.is_empty(), "{ds:#?}");
    assert_eq!(typed.verdict, Verdict::Accepted);
    assert!(!Printer::new(&typed).program().contains("<error>"));
}

/// The failed statement is an Error node; the one after it is typed.
#[test]
fn a_refused_program_has_a_tree_with_an_error_statement() {
    let (ds, typed) = checked("var g: u8 = 0\nproc p() {\n  g = true\n  g = 2\n}\n");
    assert_eq!(errors(&ds).len(), 1, "{ds:#?}");
    assert_eq!(typed.verdict, Verdict::Refused);
    let text = Printer::new(&typed).program();
    assert!(text.contains("<error>"), "{text}");
    assert!(text.contains("g = 2u8"), "{text}");
}

/// A parameter typed by a name that names nothing is an Error type, and
/// the body beside it is typed around it.
#[test]
fn a_parameter_of_an_unknown_type_is_an_error_type_and_its_body_is_typed() {
    let (ds, typed) = checked("var g: u8 = 0\nproc p(z: Nope) {\n  g = 1\n}\n");
    assert_eq!(errors(&ds).len(), 1, "{ds:#?}");
    let p = typed
        .callables
        .iter()
        .find(|c| c.name == "p")
        .expect("p is in the tree");
    assert_eq!(p.params[0].ty, Type::Error);
    assert_eq!(p.body.block.len(), 1, "{:?}", p.body.block);
    assert_eq!(typed.verdict, Verdict::Refused);
}

/// Reading, writing, passing or returning through an Error type reports
/// nothing more: the one fault is the unknown name.
#[test]
fn nothing_reports_through_an_error_type() {
    for src in [
        "proc p(z: Nope) {\n  let y = z\n}\n",
        "var g: u8 = 0\nproc p(z: Nope) {\n  g = z\n}\n",
        "proc p(z: Nope) {\n  z = 1\n}\n",
        "fn f() -> Nope {\n  return none\n}\n",
        "fn f() -> Nope {\n  return .up\n}\n",
        "fn f() -> Nope {\n  return 300\n}\n",
        "proc p(z: Nope) {\n}\nproc q() {\n  p(5)\n}\n",
    ] {
        let (ds, typed) = checked(src);
        assert_eq!(errors(&ds).len(), 1, "{src}\n{ds:#?}");
        assert!(ds[0].starts_with("D-UNKNOWN-NAME"), "{src}\n{ds:#?}");
        assert_eq!(typed.verdict, Verdict::Refused, "{src}");
    }
}

/// An `asm proc` called: the typed AST holds no `asm` item (question 432
/// (5)), a form the elaborator cannot build yet. A range as a value was
/// this file's example until question 432 made it D-TYPE-MISMATCH.
const ASM_CALL: &str = "asm proc a(t: u16 in hl) {\n  model { }\n  gb \"\"\"\n  nop\n  \"\"\"\n}\n";

/// A form the elaborator cannot build yet, which nothing else refuses, is
/// D-CHECKER-GAP naming it: the program is refused, never accepted with
/// a tree the interpreter cannot run.
#[test]
fn an_elaborator_defect_alone_is_a_checker_gap() {
    let (ds, typed) = checked(&format!("{ASM_CALL}proc p() {{\n  a(1)\n}}\n"));
    assert_eq!(
        ds,
        ["D-CHECKER-GAP the checker cannot type this yet: a callable with no signature"],
    );
    assert_eq!(typed.verdict, Verdict::Refused);
}

/// Beside another error, the defect adds nothing: the program is refused
/// already.
#[test]
fn a_defect_beside_an_error_is_not_reported_again() {
    let (ds, typed) = checked(&format!(
        "{ASM_CALL}var g: u8 = 0\nproc p() {{\n  a(1)\n  g = true\n}}\n"
    ));
    assert_eq!(errors(&ds).len(), 1, "{ds:#?}");
    assert!(ds[0].starts_with("D-TYPE-MISMATCH"), "{ds:#?}");
    assert_eq!(typed.verdict, Verdict::Refused);
}

/// A program the parser could not complete has a tree too, refused,
/// though the checker reports nothing of the parser's.
#[test]
fn a_program_with_a_syntax_error_has_a_refused_tree() {
    let (_, typed) = checked("var g: u8 = 0\nproc p() {\n  g = \n}\n");
    assert_eq!(typed.verdict, Verdict::Refused);
}

/// `pool Nope` is one D-UNKNOWN-NAME, at `Nope`, alone or beside another
/// error (review rv70 F2), and its parameter is an Error type.
#[test]
fn an_unknown_pool_kind_is_one_report_at_its_name() {
    let k = "actor K 8x8 {\n  hp: u8 = 3\n}\nvar top: K? = none\nvar g: u8 = 0\n";
    for (src, n) in [
        ("proc q(z: pool Nope) {\n}\n".to_owned(), 1),
        (format!("{k}proc q(z: pool Nope) {{\n  g = top.hp\n}}\n"), 2),
    ] {
        let (ds, typed) = checked(&src);
        let unknown = ds.iter().filter(|d| d.starts_with("D-UNKNOWN-NAME"));
        assert_eq!(unknown.count(), 1, "{src}\n{ds:#?}");
        assert_eq!(errors(&ds).len(), n, "{src}\n{ds:#?}");
        let q = typed.callables.iter().find(|c| c.name == "q").expect("q");
        assert_eq!(q.params[0].ty, Type::Error);
    }
}

/// A cast's type is its target whatever its operand is, so a literal
/// meeting it is judged though the operand failed (review rv70 F4); the
/// cast is an Error node of the target's type.
#[test]
fn a_cast_of_a_failed_operand_keeps_its_target_type() {
    let src = "actor Ball 8x8 {\n  vx: i8 = 0\n}\nvar w: u16 = 0\nproc p(b: Ball?) {\n  w = (b.vx as u8) + 300\n}\n";
    let (ds, typed) = checked(src);
    let codes: Vec<&str> = ds
        .iter()
        .map(|d| d.split(' ').next().unwrap_or(""))
        .collect();
    assert_eq!(
        codes,
        ["D-OPTIONAL-UNCHECKED", "D-LITERAL-RANGE"],
        "{ds:#?}"
    );
    assert_eq!(typed.verdict, Verdict::Refused);
}
