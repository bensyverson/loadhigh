//! A reserved word as a `let` name is one D-RESERVED-NAME at the name, as
//! the same word after `var` is (02 ▸ Reserved words; leaf `rCQjxT`). The
//! pattern after `let` reads `back`, `none`, `true` and `false` as literal
//! patterns, which the grammar allows, so `let back = …` was a refutable
//! pattern, D-LET-REFUTABLE. With no `else`, a pattern that binds nothing
//! is not what was meant, so the checker names the word instead. `const`
//! is the one reserved word with a code of its own, D-CONST-SPELLING,
//! wherever a name stands (`var const` too).

use ldh_diag::{Code, Diagnostic};
use ldh_syntax::RESERVED;

/// What `ldh check` reports: the syntax errors, or, with none, the checker's.
fn reported(src: &str) -> Vec<Diagnostic> {
    let parse = ldh_syntax::check("t.ldh", src);
    if !parse.errors().is_empty() {
        return parse.errors().to_vec();
    }
    let parses = [parse];
    ldh_check::check(&parses).diagnostics
}

fn described(ds: &[Diagnostic]) -> Vec<String> {
    ds.iter()
        .map(|d| {
            format!(
                "{}:{} {}: {}",
                d.primary.line,
                d.primary.col,
                d.code.name(),
                d.message
            )
        })
        .collect()
}

#[test]
fn every_reserved_word_as_a_let_name_is_one_reserved_name_at_the_name() {
    let mut wrong = Vec::new();
    for word in RESERVED {
        let src = format!("proc p() {{\n  let {word} = 1\n}}\n");
        let ds = reported(&src);
        let want = if *word == "const" {
            Code::ConstSpelling
        } else {
            Code::ReservedName
        };
        let right = ds.len() == 1
            && ds[0].code == want
            && (ds[0].primary.line, ds[0].primary.col) == (2, 7);
        if !right {
            wrong.push(format!("{word}: {:?}", described(&ds)));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// The report's line, with its later use: one D-RESERVED-NAME, worded as
/// `var back`'s is.
#[test]
fn let_back_reads_as_var_back_does() {
    let src = "var hp: u8 = 3\nscene S {\n  let back = -(hp as i16)\n  goto S\n}\nstart S\n";
    let ds = reported(src);
    assert_eq!(ds.len(), 1, "{:#?}", described(&ds));
    assert_eq!(ds[0].code, Code::ReservedName);
    assert_eq!(ds[0].message, "`back` is a reserved word");
    assert_eq!(ds[0].remedy.as_deref(), Some("rename it"));
    assert_eq!((ds[0].primary.line, ds[0].primary.col), (3, 7));
}

/// Inside a tuple pattern, each such word is named, and nothing else.
#[test]
fn reserved_words_in_a_let_tuple_are_each_reserved_names() {
    let src = "proc p() {\n  let (none, a, true) = (1, 2, 3)\n}\n";
    let ds = reported(src);
    let codes: Vec<&str> = ds.iter().map(|d| d.code.name()).collect();
    assert_eq!(
        codes,
        ["D-RESERVED-NAME", "D-RESERVED-NAME"],
        "{:#?}",
        described(&ds)
    );
}

/// Guard: with `else`, a literal pattern is a test, as the grammar allows;
/// and a literal in a variant's payload is still a refutable pattern.
#[test]
fn a_literal_let_with_else_or_in_a_payload_is_unchanged() {
    let src = "proc p(o: u8?) {\n  let none = o else { return }\n}\n";
    assert!(
        reported(src).iter().all(|d| d.code != Code::ReservedName),
        "{:#?}",
        described(&reported(src))
    );
    let src = "union W { V(b: bool) }\nproc p(w: W) {\n  let .V(true) = w\n}\n";
    let codes: Vec<&str> = reported(src).iter().map(|d| d.code.name()).collect();
    assert_eq!(
        codes,
        ["D-LET-REFUTABLE"],
        "{:#?}",
        described(&reported(src))
    );
}
