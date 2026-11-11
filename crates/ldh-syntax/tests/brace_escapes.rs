//! `\{` and `\}`: escapes for a literal brace in any string, beside
//! `\u{7B}` and `\u{7D}` (rulings ▸ Forty-third round 7, open question 140;
//! 02 ▸ Literals). Escapes are read before holes, so an escaped brace never
//! opens or closes a hole, inside a hole's text included.

use ldh_syntax::ast::{Literal, Node, TemplatePart};
use ldh_syntax::{NodeKind, Parse, TokenKind as K, check, lex};

/// `(code, line, column)` of each error.
fn errors(p: &Parse) -> Vec<(&'static str, u32, u32)> {
    p.errors()
        .iter()
        .map(|d| (d.code.name(), d.primary.line, d.primary.col))
        .collect()
}

fn clean(src: &str) -> Parse {
    let p = check("t.ldh", src);
    assert!(p.errors().is_empty(), "{src:?}: {:?}", p.errors());
    assert_eq!(p.reprint(), src);
    p
}

/// Each part of the file's first string literal: `t:…` for text as
/// written, `h:…` for a hole's expression.
fn parts(p: &Parse) -> Vec<String> {
    let lit = p
        .root()
        .descendants()
        .into_iter()
        .filter_map(|n| Literal::cast(Node::new(n, p.source())))
        .find(|l| l.text().starts_with('"'))
        .expect("a string literal");
    lit.parts()
        .map(|part| match part {
            TemplatePart::Text(t) => format!("t:{}", t.text),
            TemplatePart::Hole(h) => format!(
                "h:{}",
                h.expr()
                    .map_or(String::new(), |e| e.syntax().text().to_owned())
            ),
        })
        .collect()
}

fn no_holes(p: &Parse) -> bool {
    p.root()
        .descendants()
        .iter()
        .all(|n| n.kind != NodeKind::Hole)
}

#[test]
fn a_string_takes_the_brace_escapes() {
    for src in [
        r#""a\{b\}c""#,
        r#""\{""#,
        r#""\}""#,
        r#""x\{""#,
        r#""\\\{""#,
    ] {
        let (tokens, errors) = lex(src);
        assert_eq!(tokens.len(), 1, "{src}");
        assert_eq!(tokens[0].kind, K::String, "{src}");
        assert!(errors.is_empty(), "{src}: {errors:?}");
    }
}

#[test]
fn escaped_braces_alone_are_text_not_a_hole() {
    let p = clean("let A = \"\\{n\\}\"\n");
    assert_eq!(parts(&p), ["t:\\{n\\}"]);
    assert!(no_holes(&p));
}

#[test]
fn escaped_braces_stand_beside_a_real_hole() {
    let p = clean("let A = \"\\{ {n} \\}\"\n");
    assert_eq!(parts(&p), ["t:\\{ ", "h:n", "t: \\}"]);
}

#[test]
fn an_escaped_brace_may_end_the_string() {
    let p = clean("let A = \"{n}\\{\"\n");
    assert_eq!(parts(&p), ["h:n", "t:\\{"]);
    let p = clean("let A = \"\\{\"\n");
    assert_eq!(parts(&p), ["t:\\{"]);
}

#[test]
fn an_escaped_backslash_before_a_brace_leaves_the_brace_an_escape() {
    // `\\` then `\{`: a backslash and a brace, both text.
    let p = clean("let A = \"\\\\\\{n\\}\"\n");
    assert_eq!(parts(&p), [r"t:\\\{n\}"]);
}

#[test]
fn an_escaped_brace_in_a_string_that_is_no_template_is_a_character() {
    clean("sprite hero 8x8 from \"a\\{b\\}.png\" (idle)\n");
    clean("test t \"x \\} y \\{\" {\n  tick 1\n}\n");
    clean(
        "fn f(s: text) -> u8 {\n  match s {\n    \"\\{a\\}\" => 1,\n    _ => 0\n  }\n  return 0\n}\n",
    );
    let p = clean("record R { s: text }\ntable T: R (s) {\n  A: \"\\{n\\}\"\n}\n");
    assert!(no_holes(&p));
}

#[test]
fn an_escaped_close_brace_in_a_hole_does_not_close_it() {
    // The hole runs to the last `}`; its expression `n \}` holds a
    // backslash, which lexes nowhere outside a string.
    let p = check("t.ldh", "let A = \"{n \\}}\"\n");
    assert_eq!(errors(&p), [("D-SYNTAX", 1, 13)]);
    // With no other `}`, the hole is never closed.
    let p = check("t.ldh", "let A = \"{n \\}\"\n");
    assert_eq!(errors(&p), [("D-SYNTAX", 1, 10)]);
}

#[test]
fn an_escaped_open_brace_in_a_hole_opens_nothing() {
    let p = check("t.ldh", "let A = \"{\\{n}\"\n");
    assert_eq!(errors(&p), [("D-SYNTAX", 1, 11)]);
}

/// A lone `}` and a doubled `{{` are what they were, beside an escape.
#[test]
fn a_lone_close_brace_and_a_doubled_open_brace_stay_errors() {
    let p = check("t.ldh", "let A = \"\\{ } b\"\n");
    assert_eq!(errors(&p), [("D-SYNTAX", 1, 13)]);
    let p = check("t.ldh", "let A = \"{{a}}\\}\"\n");
    assert_eq!(errors(&p), [("D-SYNTAX", 1, 11)]);
}

#[test]
fn the_stray_brace_errors_name_the_short_escapes() {
    let p = check("t.ldh", "let A = \"a } b\"\n");
    assert!(p.errors()[0].message.contains(r"`\}`"), "{:?}", p.errors());
    let p = check("t.ldh", "let A = \"a { b\"\n");
    assert!(p.errors()[0].message.contains(r"`\{`"), "{:?}", p.errors());
}
