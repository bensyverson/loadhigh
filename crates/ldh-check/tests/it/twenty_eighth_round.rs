//! Rulings ▸ Twenty-eighth round, where ldh-check meets them: the recovered
//! `x is Fire` and `struct R { … }` still check, and their fixes check
//! clean (1, 10); `is` checks the variant it names (leaf uqoIRB, F6); and the
//! review of 43d5326's other findings that need more than its probes say.

use ldh_diag::Diagnostic;

const DECLS: &str =
    "union Action { Fight(target: u8), Fire, Heal(target: u8), Run }\nenum Mood { calm, angry }\n";

/// Syntax errors (allowed here) and the checker's diagnostics.
fn both(src: &str) -> (Vec<Diagnostic>, Vec<Diagnostic>) {
    let parse = ldh_syntax::check("t.ldh", src);
    let syntax = parse.errors().to_vec();
    let parses = [parse];
    let checked = ldh_check::check(&parses).diagnostics;
    (syntax, checked)
}

fn names(ds: &[Diagnostic]) -> Vec<String> {
    ds.iter()
        .map(|d| format!("{}: {}", d.code.name(), d.message))
        .collect()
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

#[track_caller]
fn clean(src: &str) {
    let (s, c) = both(src);
    assert!(
        s.is_empty() && c.is_empty(),
        "{src}\n{:?}\n{:?}",
        names(&s),
        names(&c)
    );
}

// ---- `x is Fire` (ruling 1) ------------------------------------------------

#[test]
fn a_recovered_bare_is_checks_its_variant_and_adds_nothing() {
    let src = format!("{DECLS}fn f(a: Action) -> bool {{\n  return a is Fire\n}}\n");
    let (s, c) = both(&src);
    let s = names(&s);
    assert!(s.len() == 1 && s[0].starts_with("D-BARE-MEMBER"), "{s:?}");
    assert!(c.is_empty(), "{:?}", names(&c));
}

#[test]
fn the_bare_is_fix_checks_clean() {
    let src = format!("{DECLS}proc f(a: Action) {{\n  if a is Fire {{ return }}\n}}\n");
    clean(&fixed(&src));
}

#[test]
fn a_recovered_bare_is_naming_no_variant_is_unknown() {
    let src = format!("{DECLS}fn f(a: Action) -> bool {{\n  return a is Nosuch\n}}\n");
    let (_, c) = both(&src);
    assert!(
        names(&c)
            .iter()
            .any(|n| n.starts_with("D-UNKNOWN-NAME: Action.Nosuch")),
        "{:?}",
        names(&c)
    );
}

#[test]
fn is_on_a_union_of_unknown_type_says_nothing() {
    // Guard: an Unknown operand absorbs (03 ▸ Inference, rule 4).
    let src = format!("{DECLS}fn f() -> bool {{\n  return nosuch is .Fire\n}}\n");
    let (_, c) = both(&src);
    assert_eq!(names(&c).len(), 1, "{:?}", names(&c));
}

// ---- `struct` (ruling 10) --------------------------------------------------

#[test]
fn a_recovered_struct_declares_its_record() {
    let src = "struct Stats { hp: u8, atk: u8 }\nvar s: Stats = Stats(hp: 1, atk: 2)\nproc f() {\n  s.hp = s.atk\n}\n";
    let (s, c) = both(src);
    let s = names(&s);
    assert_eq!(s.len(), 1, "{s:?}");
    assert!(s[0].starts_with("D-RECORD-SPELLING"), "{s:?}");
    assert!(c.is_empty(), "{:?}", names(&c));
}

#[test]
fn the_struct_fix_checks_clean() {
    clean(&fixed(
        "struct Stats { hp: u8, atk: u8 }\nvar s: Stats = Stats(hp: 1, atk: 2)\n",
    ));
}

// ---- `.member` with no expected type inside an expression (F3) -------------

#[test]
fn a_member_inside_an_expression_is_fixed_to_its_qualified_form() {
    let src = format!("{DECLS}proc f() {{\n  let e = .angry as u8\n}}\n");
    let (_, c) = both(&src);
    let d = c
        .iter()
        .find(|d| d.code.name() == "D-ANNOTATION-NEEDED")
        .unwrap_or_else(|| panic!("{:?}", names(&c)));
    // An insertion before the dot, as D-BARE-MEMBER inserts the dot.
    assert_eq!(d.fixes[0].replacement, "Mood");
    assert_eq!(d.fixes[0].span.start, d.primary.start);
    clean(&fixed(&src));
}

#[test]
fn a_member_no_type_declares_is_unknown() {
    let src = format!("{DECLS}proc f() {{\n  let e = .nosuch as u8\n}}\n");
    let (_, c) = both(&src);
    assert!(
        names(&c).iter().any(|n| n.starts_with("D-UNKNOWN-NAME")),
        "{:?}",
        names(&c)
    );
}

// ---- `.member` against a type with no members (F2) -------------------------

#[test]
fn a_member_where_a_number_is_expected_is_unknown_name() {
    let src = format!("{DECLS}proc f() {{\n  let x: u8 = .up\n}}\n");
    let (_, c) = both(&src);
    assert_eq!(names(&c), ["D-UNKNOWN-NAME: u8.up is not declared"]);
}

// ---- a refutable binder stays a binder (F1) --------------------------------

#[test]
fn a_bare_sub_pattern_named_like_a_member_still_fires() {
    // The note under Twenty-eighth round 4: a sub-pattern of a variant
    // pattern is a refutable position.
    let src = "union O { wrap(e: Mood), nothing }\nenum Mood { calm, angry }\nproc f(o: O) {\n  if let .wrap(calm) = o { }\n}\n";
    let (_, c) = both(src);
    assert!(
        names(&c).iter().any(|n| n.starts_with("D-BARE-MEMBER")),
        "{:?}",
        names(&c)
    );
}

// ---- D-TYPE-MISMATCH on a qualified pattern of another type (F7) -----------

#[test]
fn a_qualified_pattern_of_another_enum_is_a_mismatch_and_covers_nothing() {
    let src = "enum Mood { up, down }\nfn f(d: Dir) -> u8 {\n  match d {\n    Mood.up => { return 1 }\n    _ => { return 2 }\n  }\n  return 0\n}\n";
    let (_, c) = both(src);
    assert_eq!(
        names(&c),
        ["D-TYPE-MISMATCH: expected Dir in a match pattern, found Mood (Mood.up)"]
    );
}
