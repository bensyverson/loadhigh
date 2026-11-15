//! Rulings ▸ Fifty-first round 3, question 364: there is no `if var`. `var`
//! starting a clause of an `if`, an `else if` or a `guard` is
//! D-VAR-IN-CONDITION, with its own wording and the remedy `write if let b;
//! to change it inside the block, declare var t = b there`, read as `let` so
//! the rest still parses; the fix writes `let` only where no bound name is
//! assigned or lent in the clause's scope. `while var` is the same code with
//! a while's wording and no fix; `var` used as a name stays D-RESERVED-NAME.

use ldh_diag::{Code, Diagnostic};
use ldh_syntax::check;

fn errors(src: &str) -> Vec<Diagnostic> {
    check("t.ldh", src).errors().to_vec()
}

/// `stmts` as a proc's body, its first line starting at 2:3.
fn body(stmts: &str) -> String {
    format!("proc p(b: B?, d: B) {{\n  {stmts}\n}}\n")
}

#[track_caller]
fn only_error(src: &str) -> Diagnostic {
    let errs = errors(src);
    assert_eq!(errs.len(), 1, "{src:?}: {errs:#?}");
    errs.into_iter().next().unwrap()
}

#[track_caller]
fn assert_parses(src: &str) {
    let errs = errors(src);
    assert!(errs.is_empty(), "{src:?}: {errs:#?}");
}

/// `src` with every fix of every error applied.
fn fixed(src: &str) -> String {
    let mut edits: Vec<_> = errors(src).into_iter().flat_map(|d| d.fixes).collect();
    edits.sort_by_key(|e| std::cmp::Reverse(e.span.start));
    let mut out = src.to_owned();
    for e in edits {
        out.replace_range(e.span.start..e.span.end, &e.replacement);
    }
    out
}

#[track_caller]
fn assert_slip(src: &str, at: (u32, u32), message: &str, remedy: &str) -> Diagnostic {
    let d = only_error(src);
    assert_eq!(d.code, Code::VarInCondition, "{d:#?}");
    assert_eq!((d.primary.line, d.primary.col), at, "{d:#?}");
    assert_eq!(&src[d.primary.start..d.primary.end], "var");
    assert_eq!(d.message, message);
    assert_eq!(d.remedy.as_deref(), Some(remedy));
    d
}

#[track_caller]
fn assert_fix_to_let(src: &str, d: &Diagnostic) {
    assert_eq!(d.fixes.len(), 1, "{d:#?}");
    assert_eq!(d.fixes[0].replacement, "let");
    assert_eq!(d.fixes[0].span.start, d.primary.start);
    assert_eq!(d.fixes[0].span.end, d.primary.end);
    assert_parses(&fixed(src));
}

const IF_MESSAGE: &str = "there is no if var in LoadHigh; a condition binds with let";

// ---- the wording, and the fix where it is safe -----------------------------

#[test]
fn if_var_name_is_the_slip_with_the_ruled_remedy() {
    let src = body("if var b { kill b }");
    let d = assert_slip(
        &src,
        (2, 6),
        IF_MESSAGE,
        "write if let b; to change it inside the block, declare var t = b there",
    );
    assert_fix_to_let(&src, &d);
}

#[test]
fn if_var_binding_names_the_clause_as_written() {
    let src = body("if var t = b { d.hp = t.hp }");
    let d = assert_slip(
        &src,
        (2, 6),
        IF_MESSAGE,
        "write if let t = b; to change it inside the block, declare var u = t there",
    );
    assert_fix_to_let(&src, &d);
}

#[test]
fn else_if_var_is_the_slip() {
    let src = body("if d.hp == 1 { } else if var b { }");
    let d = assert_slip(
        &src,
        (2, 28),
        IF_MESSAGE,
        "write if let b; to change it inside the block, declare var t = b there",
    );
    assert_fix_to_let(&src, &d);
}

#[test]
fn a_later_clause_is_the_slip_too() {
    let src = body("if let q = b, var c = b { }");
    let d = assert_slip(
        &src,
        (2, 17),
        IF_MESSAGE,
        "write if let c = b; to change it inside the block, declare var t = c there",
    );
    assert_fix_to_let(&src, &d);
}

#[test]
fn guard_var_names_the_guard_and_the_rest_of_the_block() {
    let src = body("guard var c = b else { return }\n  kill c");
    let d = assert_slip(
        &src,
        (2, 9),
        "there is no guard var in LoadHigh; a condition binds with let",
        "write guard let c = b; to change it after the guard, declare var t = c there",
    );
    assert_fix_to_let(&src, &d);
}

#[test]
fn guard_var_name_unwraps() {
    let src = body("guard var b else { return }");
    let d = assert_slip(
        &src,
        (2, 9),
        "there is no guard var in LoadHigh; a condition binds with let",
        "write guard let b; to change it after the guard, declare var t = b there",
    );
    assert_fix_to_let(&src, &d);
}

#[test]
fn a_tuple_pattern_copies_its_first_name() {
    let src = body("if var (x, y) = h.pop() { }");
    let d = assert_slip(
        &src,
        (2, 6),
        IF_MESSAGE,
        "write if let (x, y) = h.pop(); to change it inside the block, declare var t = x there",
    );
    assert_fix_to_let(&src, &d);
}

#[test]
fn a_clause_over_lines_is_shortened_in_the_remedy() {
    let src = body("if var t = f(1,\n    2) { }");
    let d = assert_slip(
        &src,
        (2, 6),
        IF_MESSAGE,
        "write if let t = …; to change it inside the block, declare var u = t there",
    );
    assert_fix_to_let(&src, &d);
}

// ---- the fix is withheld where `let` would not check -----------------------

#[test]
fn an_assignment_in_the_block_withholds_the_fix() {
    for stmt in [
        "if var b { b = d }",
        "if var t = b { t = d }",
        "if var b {\n    if d.hp == 1 { b = d }\n  }",
        "if var b { f(&b) }",
        "if var (x, y) = h.pop() { y += 1 }",
        "if d.hp == 1 { } else if var b { b = d }",
        // A write to a place the name starts: a `let` record value's field
        // is D-LET-REASSIGNED, and the parser cannot tell a reference.
        "if var b { b.hp = 2 }",
        "if var t = b { t.pos.x += 1 }",
        "if var r = h.top() { r.xs[0] = 1 }",
        "if var b { f(&b.hp) }",
    ] {
        let src = body(stmt);
        let d = only_error(&src);
        assert_eq!(d.code, Code::VarInCondition, "{stmt}: {d:#?}");
        assert!(d.fixes.is_empty(), "{stmt}: {d:#?}");
    }
}

#[test]
fn an_assignment_after_a_guard_withholds_the_fix() {
    let src = body("guard var c = b else { return }\n  c = d");
    let d = only_error(&src);
    assert_eq!(d.code, Code::VarInCondition);
    assert!(d.fixes.is_empty(), "{d:#?}");
}

#[test]
fn writes_that_are_no_assignment_of_the_name_keep_the_fix() {
    for stmt in [
        // a member of the same name, assigned
        "if var b { d.b = 1 }",
        // the name assigned after the block
        "if var b { }\n  b = d",
        // a comparison
        "if var b { if b == d { } }",
        // another name
        "if var b { e = d }",
        // a read of a field
        "if var b { d.hp = b.hp }",
    ] {
        let src = body(stmt);
        let d = only_error(&src);
        assert_eq!(d.code, Code::VarInCondition, "{stmt}: {d:#?}");
        assert_eq!(d.fixes.len(), 1, "{stmt}: {d:#?}");
        assert_parses(&fixed(&src));
    }
}

#[test]
fn a_guard_in_a_nested_block_scans_only_to_that_block_s_end() {
    let src = body("if d.hp == 1 {\n    guard var c = b else { return }\n  }\n  c = d");
    let d = only_error(&src);
    assert_eq!(d.code, Code::VarInCondition);
    assert_eq!(d.fixes.len(), 1, "{d:#?}");
}

// ---- while -----------------------------------------------------------------

#[test]
fn while_var_is_the_slip_with_a_while_s_wording_and_no_fix() {
    let src = body("while var b { break }");
    let d = assert_slip(
        &src,
        (2, 9),
        "there is no while var in LoadHigh; a while condition is one bool test",
        "unwrap it inside the loop: if let b { … }",
    );
    assert!(d.fixes.is_empty(), "{d:#?}");
}

#[test]
fn while_var_binding_names_the_clause() {
    let src = body("while var t = b max 4 { break }");
    let d = assert_slip(
        &src,
        (2, 9),
        "there is no while var in LoadHigh; a while condition is one bool test",
        "unwrap it inside the loop: if let t = b { … }",
    );
    assert!(d.fixes.is_empty(), "{d:#?}");
}

// ---- recovery, and `var` as a name -----------------------------------------

#[test]
fn the_slip_recovers_and_the_next_line_is_still_parsed() {
    for stmt in [
        "if var b { }\n  let x = = 1",
        "guard var b else { return }\n  let x = = 1",
        "while var b { break }\n  let x = = 1",
    ] {
        let src = body(stmt);
        let codes: Vec<(Code, u32)> = errors(&src)
            .iter()
            .map(|d| (d.code, d.primary.line))
            .collect();
        assert_eq!(
            codes,
            [(Code::VarInCondition, 2), (Code::Syntax, 3)],
            "{stmt}"
        );
    }
}

#[test]
fn var_used_as_a_name_is_still_reserved_name() {
    for stmt in [
        "if var { }",
        "if var == 1 { }",
        "if var\n  { }",
        "while var { break }",
        "let x = if var b { 1 } else { 2 }",
    ] {
        let src = body(stmt);
        let errs = errors(&src);
        assert_eq!(
            errs.first().map(|d| d.code),
            Some(Code::ReservedName),
            "{stmt}: {errs:#?}"
        );
    }
}
