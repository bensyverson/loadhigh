//! Rulings ▸ Fifty-first round 3, question 364, where ldh-check meets it:
//! the parser reads `if var` and `guard var` as `let`, so the recovered
//! statement checks as the `let` form does; the fix, where it is offered,
//! checks clean; where the block assigns the name, the fix is withheld and
//! the checker's D-LET-REASSIGNED points at the assignment.

use ldh_diag::{Code, Diagnostic};

const DECLS: &str = "actor B 8x8 {\n  hp: u8 = 1\n  loop { yield }\n}\n";

/// `stmts` as the body of `proc go(b: B?, d: B)`, after [`DECLS`].
fn program(stmts: &str) -> String {
    format!("{DECLS}proc go(b: B?, d: B) {{\n  {stmts}\n}}\n")
}

/// Syntax errors (allowed here) and the checker's diagnostics.
fn both(src: &str) -> (Vec<Diagnostic>, Vec<Diagnostic>) {
    let parse = ldh_syntax::check("t.ldh", src);
    let syntax = parse.errors().to_vec();
    let parses = [parse];
    let checked = ldh_check::check(&parses).diagnostics;
    (syntax, checked)
}

fn codes(ds: &[Diagnostic]) -> Vec<Code> {
    ds.iter().map(|d| d.code).collect()
}

/// `src` with every fix applied, syntax and checker alike.
fn fixed(src: &str) -> String {
    let (s, c) = both(src);
    let mut edits: Vec<_> = s.into_iter().chain(c).flat_map(|d| d.fixes).collect();
    edits.sort_by_key(|e| std::cmp::Reverse(e.span.start));
    let mut out = src.to_owned();
    for e in edits {
        out.replace_range(e.span.start..e.span.end, &e.replacement);
    }
    out
}

#[test]
fn the_slip_is_the_one_diagnostic_and_its_fix_checks_clean() {
    for stmt in [
        "if var b { kill b }",
        "if var t = b { d.hp = t.hp }",
        "if d.hp == 1 { } else if var b { kill b }",
        "guard var c = b else { return }\n  kill c",
        "if let q = b, var c = b { d.hp = q.hp + c.hp }",
    ] {
        let src = program(stmt);
        let (s, c) = both(&src);
        assert_eq!(codes(&s), [Code::VarInCondition], "{stmt}: {s:#?}");
        assert!(c.is_empty(), "{stmt}: {c:#?}");
        assert_eq!(s[0].fixes.len(), 1, "{stmt}");
        let after = fixed(&src);
        assert!(!after.contains(" var "), "{after}");
        let (s, c) = both(&after);
        assert!(s.is_empty() && c.is_empty(), "{after}: {s:#?} {c:#?}");
    }
}

#[test]
fn an_assignment_in_the_block_withholds_the_fix_and_is_let_reassigned() {
    let src = program("if var b { b = d }");
    let (s, c) = both(&src);
    assert_eq!(codes(&s), [Code::VarInCondition], "{s:#?}");
    assert!(s[0].fixes.is_empty(), "{s:#?}");
    assert_eq!(codes(&c), [Code::LetReassigned], "{c:#?}");
}

#[test]
fn the_clause_binds_its_name_for_the_block() {
    // The recovered clause binds `t`, so a misspelled read in the block is
    // the checker's to find, as after `if let`.
    let src = program("if var t = b { d.hp = tt.hp }");
    let (s, c) = both(&src);
    assert_eq!(codes(&s), [Code::VarInCondition], "{s:#?}");
    assert_eq!(codes(&c), [Code::UnknownName], "{c:#?}");
}
