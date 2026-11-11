//! Review of 92fa7e3 (rev92): probes.

use ldh_diag::Diagnostic;

const DECLS: &str =
    "union Action { Fight(target: u8), Fire, Heal(target: u8), Run }\nenum Mood { calm, angry }\n";

fn both(src: &str) -> (Vec<Diagnostic>, Vec<Diagnostic>) {
    let parse = ldh_syntax::check("t.ldh", src);
    let syntax = parse.errors().to_vec();
    let parses = [parse];
    let checked = ldh_check::check(&parses).diagnostics;
    (syntax, checked)
}

fn names(ds: &[Diagnostic]) -> Vec<String> {
    ds.iter()
        .map(|d| {
            format!(
                "{}@{}:{}: {} | fixes {:?}",
                d.code.name(),
                d.primary.line,
                d.primary.col,
                d.message,
                d.fixes
                    .iter()
                    .map(|f| (f.span.start, f.span.end, f.replacement.clone()))
                    .collect::<Vec<_>>()
            )
        })
        .collect()
}

fn fixed(src: &str) -> String {
    let (s, c) = both(src);
    let mut edits: Vec<_> = s.into_iter().chain(c).flat_map(|d| d.fixes).collect();
    edits.sort_by_key(|e| std::cmp::Reverse(e.span.start));
    let mut out = src.to_owned();
    let mut floor = usize::MAX;
    for e in edits {
        // Overlapping fixes from two diagnostics: keep the later one only.
        if e.span.end > floor {
            continue;
        }
        floor = e.span.start;
        out.replace_range(e.span.start..e.span.end, &e.replacement);
    }
    out
}

fn codes(ds: &[Diagnostic]) -> Vec<String> {
    ds.iter()
        .map(|d| format!("{}: {}", d.code.name(), d.message))
        .collect()
}

// ---- F1: D-ANNOTATION-NEEDED's in-expression fix after a reserved word ------

/// `return.angry` is legal since Twenty-eighth round 5 (a reserved word never
/// ends an operand), but the fix inserts `Mood` at the dot, gluing it to the
/// keyword: `returnMood.angry as u8`, which does not parse.
#[test]
fn rev92_annotation_fix_after_a_touching_keyword_parses_and_checks_clean() {
    let src = format!("{DECLS}fn g() -> u8 {{\n  return.angry as u8\n}}\n");
    let (s, c) = both(&src);
    assert!(s.is_empty(), "{:?}", codes(&s));
    assert!(
        c.iter().any(|d| d.code.name() == "D-ANNOTATION-NEEDED"),
        "{:?}",
        codes(&c)
    );
    let f = fixed(&src);
    let (s2, c2) = both(&f);
    assert!(
        s2.is_empty() && c2.is_empty(),
        "{f}\n{:?}\n{:?}",
        codes(&s2),
        codes(&c2)
    );
}

// ---- F2: `is` on an operand whose type has no variants ---------------------

/// 03 ▸ Unions: "the variant must be one of x's type". A `u8` has none, yet
/// both spellings are accepted silently.
#[test]
fn rev92_is_on_an_operand_with_no_variants_is_refused() {
    for test in ["x is .calm", "x is Mood.calm"] {
        let src = format!("{DECLS}fn g(x: u8) -> bool {{\n  return {test}\n}}\n");
        let (s, c) = both(&src);
        assert!(s.is_empty(), "{:?}", codes(&s));
        assert!(!c.is_empty(), "{test}: accepted silently");
    }
}

// ---- F3: `is` qualified by a declared name that is not an enum or union ----

/// `a is Rr.x` with `Rr` a record says "Rr is not declared; nearest: Rr".
#[test]
fn rev92_is_qualified_by_a_record_does_not_call_it_undeclared() {
    let src = format!(
        "{DECLS}record Rr {{ x: u8 }}\nfn g(a: Action) -> bool {{\n  return a is Rr.x\n}}\n"
    );
    let (_, c) = both(&src);
    assert!(!c.is_empty(), "accepted silently");
    assert!(
        !c.iter()
            .any(|d| d.message.starts_with("Rr is not declared")),
        "{:?}",
        codes(&c)
    );
}

// ---- F4: a qualified pattern whose qualifier or member does not exist ------

/// `Mod.calm` (a typo), `Mood.nosuch` and `Rr.calm` in a match arm are all
/// accepted silently when a `_` arm follows; `.nosuch` is D-UNKNOWN-NAME.
#[test]
fn rev92_a_qualified_pattern_naming_nothing_is_refused() {
    for pat in ["Mod.calm", "Mood.nosuch", "Rr.calm"] {
        let src = format!(
            "{DECLS}record Rr {{ x: u8 }}\nfn g(m: Mood) -> u8 {{\n  match m {{\n    {pat} => {{ return 1 }}\n    _ => {{ return 2 }}\n  }}\n  return 0\n}}\n"
        );
        let (s, c) = both(&src);
        assert!(s.is_empty(), "{:?}", codes(&s));
        assert!(
            c.iter().any(|d| d.code.name() == "D-UNKNOWN-NAME"),
            "{pat}: {:?}",
            codes(&c)
        );
    }
}

/// Without a `_` arm the typo is reported only as a missing member
/// (D-MATCH-NOT-EXHAUSTIVE, since 92fa7e3 skips another qualifier's arm),
/// which never names the typo.
#[test]
fn rev92_a_typoed_qualifier_is_named_not_only_counted_missing() {
    let src = format!(
        "{DECLS}fn g(m: Mood) -> u8 {{\n  match m {{\n    Mod.calm => {{ return 1 }}\n    .angry => {{ return 2 }}\n  }}\n  return 0\n}}\n"
    );
    let (_, c) = both(&src);
    assert!(
        c.iter().any(|d| d.code.name() == "D-UNKNOWN-NAME"),
        "{:?}",
        codes(&c)
    );
}

// ---- F8: the memberless-type wording against an untyped literal ------------

/// `5 == .calm` names the literal's value as a type: "5.calm is not
/// declared". The new memberless-type branch of implicit_member formats the
/// expected type with Display, and an integer literal's type prints its value.
#[test]
fn rev92_member_against_an_integer_literal_names_a_type_not_a_value() {
    let src = format!("{DECLS}fn g() -> bool {{\n  return 5 == .calm\n}}\n");
    let (_, c) = both(&src);
    assert!(!c.is_empty(), "accepted silently");
    assert!(
        !c.iter().any(|d| d.message.starts_with("5.calm")),
        "{:?}",
        codes(&c)
    );
}

#[test]
#[ignore = "exploration: REV92 holds @@@-separated programs (DECLS expands)"]
fn dump() {
    let cases: Vec<String> = std::env::var("REV92")
        .map(|s| s.split("@@@").map(str::to_owned).collect())
        .unwrap_or_default();
    for c in cases {
        let src = c.replace("\\n", "\n").replace("DECLS", DECLS);
        let (s, k) = both(&src);
        println!(
            "=== {src}\n syntax {:#?}\n check {:#?}",
            names(&s),
            names(&k)
        );
        let f = fixed(&src);
        if f != src {
            let (s2, k2) = both(&f);
            println!(
                " FIXED: {f}\n  syntax {:#?}\n  check {:#?}",
                names(&s2),
                names(&k2)
            );
        }
    }
}
