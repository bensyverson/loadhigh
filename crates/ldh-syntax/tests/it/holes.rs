//! Template holes in the tree (rulings ▸ Forty-second round 5, open
//! question 133): each `{…}` of a string literal that stands as an
//! expression is a `Hole` node under the literal, holding its expression,
//! parsed by the expression parser, and its format, every token placed by
//! its bytes in the file (02 ▸ Literals; 03 ▸ Templates).

use ldh_diag::Code;
use ldh_syntax::ast::{Expr, Literal, Node, TemplatePart};
use ldh_syntax::{NodeKind, Parse, check, parse};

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

/// The string literals of the file, in source order.
fn literals(p: &Parse) -> Vec<Literal<'_>> {
    p.root()
        .descendants()
        .into_iter()
        .filter_map(|n| Literal::cast(Node::new(n, p.source())))
        .filter(|l| l.text().starts_with('"'))
        .collect()
}

/// Each part of a literal as text: `t:…` for text as written, `h:…` for a
/// hole's expression, with `:format` after it.
fn parts(l: Literal<'_>) -> Vec<String> {
    l.parts()
        .map(|part| match part {
            TemplatePart::Text(t) => format!("t:{}", t.text),
            TemplatePart::Hole(h) => {
                let e = h
                    .expr()
                    .map_or(String::new(), |e| e.syntax().text().to_owned());
                match h.format() {
                    Some(f) => format!("h:{e}:{}", f.text),
                    None => format!("h:{e}"),
                }
            }
        })
        .collect()
}

#[test]
fn a_hole_is_a_child_of_its_literal() {
    let p = clean("proc f() {\n  text \"hp {a.b:3} of {max_hp}!\" at (0, 0)\n}\n");
    let lits = literals(&p);
    assert_eq!(lits.len(), 1);
    assert_eq!(
        parts(lits[0]),
        ["t:hp ", "h:a.b:3", "t: of ", "h:max_hp", "t:!"]
    );
    let holes: Vec<_> = lits[0].holes().collect();
    assert_eq!(holes.len(), 2);
    assert!(matches!(holes[0].expr(), Some(Expr::Field(_))));
    assert!(matches!(holes[1].expr(), Some(Expr::Name(_))));
    assert_eq!(holes[0].syntax().kind(), NodeKind::Hole);
}

#[test]
fn a_hole_holds_any_expression() {
    let p = clean(
        "proc f() {\n  text \"{a == .Idle} {foes[t].name} {f(x, y: 2) + 1} {if a { 1 } else { 2 }} {n as u8}\" at (0, 0)\n}\n",
    );
    let lit = literals(&p)[0];
    let kinds: Vec<_> = lit
        .holes()
        .map(|h| match h.expr() {
            Some(Expr::Binary(_)) => "binary",
            Some(Expr::Field(_)) => "field",
            Some(Expr::If(_)) => "if",
            Some(Expr::Cast(_)) => "cast",
            _ => "other",
        })
        .collect();
    assert_eq!(kinds, ["binary", "field", "binary", "if", "cast"]);
}

#[test]
fn a_hole_and_its_format_are_placed_in_the_file() {
    let src =
        "proc f() {\n  // a comment\n  await say \"\\u{2665} \\\"é\\\" {n:03} and {x:fx}\"\n}\n";
    let p = clean(src);
    let lit = literals(&p)[0];
    let holes: Vec<_> = lit.holes().collect();
    let n = src.find("n:03").unwrap();
    assert_eq!(holes[0].expr().unwrap().syntax().range(), (n, n + 1));
    let f = holes[0].format().unwrap();
    assert_eq!((f.token.start, f.text), (n + 2, "03"));
    let x = src.find("x:fx").unwrap();
    assert_eq!(holes[1].expr().unwrap().syntax().range(), (x, x + 1));
    assert_eq!(holes[1].format().unwrap().text, "fx");
    assert_eq!(holes[0].syntax().range(), (n - 1, n + 5));
}

#[test]
fn the_text_pieces_stay_reachable_with_their_places() {
    let src = "let T = \"a\\n{b}\\u{7B}c\"\n";
    let p = clean(src);
    let lit = literals(&p)[0];
    let texts: Vec<_> = lit
        .parts()
        .filter_map(|part| match part {
            TemplatePart::Text(t) => Some((t.text, t.start)),
            TemplatePart::Hole(_) => None,
        })
        .collect();
    assert_eq!(texts, [("a\\n", 9), ("\\u{7B}c", 15)]);
}

/// Guard: green once `parts` existed, before holes were parsed.
#[test]
fn a_string_with_no_hole_is_one_text_part() {
    let p = clean("let T = \"plain \\u{7B} text\\u{7D}\"\nlet E = \"\"\n");
    let lits = literals(&p);
    assert_eq!(parts(lits[0]), ["t:plain \\u{7B} text\\u{7D}"]);
    assert_eq!(lits[0].holes().count(), 0);
    assert!(parts(lits[1]).is_empty());
}

#[test]
fn a_hole_may_stand_first_last_or_alone() {
    let p = clean("let A = \"{a}\"\nlet B = \"{a}{b}\"\n");
    let lits = literals(&p);
    assert_eq!(parts(lits[0]), ["h:a"]);
    assert_eq!(parts(lits[1]), ["h:a", "h:b"]);
}

/// Guard: a template is an operand like any literal.
#[test]
fn a_template_takes_a_field_access_and_an_operator() {
    let p = clean("let N = \"{a}\".len + 1\n");
    assert_eq!(parts(literals(&p)[0]), ["h:a"]);
}

#[test]
fn spaces_around_a_holes_expression_are_trivia() {
    let p = clean("let A = \"{ a + 1 }\"\n");
    assert_eq!(parts(literals(&p)[0]), ["h:a + 1"]);
}

#[test]
fn formats_are_words_digits_and_plus() {
    let p = clean("let A = \"{n} {n:3} {n:03} {n:+} {x:fx}\"\n");
    let formats: Vec<_> = literals(&p)[0]
        .holes()
        .map(|h| h.format().map(|f| f.text))
        .collect();
    assert_eq!(
        formats,
        [None, Some("3"), Some("03"), Some("+"), Some("fx")]
    );
}

#[test]
fn a_format_starts_at_the_first_colon_outside_brackets() {
    let p = clean("let A = \"{f(x: 1):3} {[for i in 0..2: i][0]:2}\"\n");
    assert_eq!(
        parts(literals(&p)[0]),
        ["h:f(x: 1):3", "t: ", "h:[for i in 0..2: i][0]:2"]
    );
}

#[test]
fn an_empty_hole_wants_an_expression_at_its_close() {
    let p = check("t.ldh", "let A = \"ab {} c\"\n");
    assert_eq!(errors(&p), [("D-SYNTAX", 1, 14)]);
    assert!(p.errors()[0].message.contains("expected an expression"));
    assert_eq!(p.reprint(), "let A = \"ab {} c\"\n");
}

#[test]
fn junk_after_a_holes_expression_is_an_error_where_it_starts() {
    let p = check("t.ldh", "let A = \"{a b}\"\n");
    assert_eq!(errors(&p), [("D-SYNTAX", 1, 13)]);
}

#[test]
fn a_bad_expression_in_a_hole_is_an_error_inside_the_string() {
    let p = check("t.ldh", "proc f() {\n  await say \"é{a +}\"\n}\n");
    assert_eq!(errors(&p), [("D-SYNTAX", 2, 19)]);
}

#[test]
fn an_unclosed_hole_is_an_error_at_its_brace() {
    let p = check("t.ldh", "proc f() {\n  await say \"hp {a\"\n  let = 1\n}\n");
    assert_eq!(errors(&p), [("D-SYNTAX", 2, 17), ("D-SYNTAX", 3, 7)]);
}

#[test]
fn a_brace_closing_no_hole_is_an_error() {
    let p = check("t.ldh", "let A = \"a } b\"\n");
    assert_eq!(errors(&p), [("D-SYNTAX", 1, 12)]);
    let p = check("t.ldh", "let A = \"{a}}\"\n");
    assert_eq!(errors(&p), [("D-SYNTAX", 1, 13)]);
}

#[test]
fn a_doubled_brace_is_not_a_literal_brace() {
    // 02 ▸ Literals: a literal brace is `\{` or `\u{7B}`; `{{a}}` is a hole whose
    // expression starts with `{`, which no expression does.
    let p = check("t.ldh", "let A = \"{{a}}\"\n");
    assert_eq!(errors(&p), [("D-SYNTAX", 1, 11)]);
}

#[test]
fn an_empty_or_malformed_format_is_an_error() {
    let p = check("t.ldh", "let A = \"{n:}\"\n");
    assert_eq!(errors(&p), [("D-SYNTAX", 1, 13)]);
    assert!(p.errors()[0].message.contains("a format"));
    let p = check("t.ldh", "let A = \"{n:3 x}\"\n");
    assert_eq!(errors(&p), [("D-SYNTAX", 1, 14)]);
    // A `.` is a format character since question 789 (`{x:.1}`), so a
    // format with a `,` stands where `{n:0.5}` stood.
    let p = check("t.ldh", "let A = \"{n:0,5}\"\n");
    assert_eq!(errors(&p), [("D-SYNTAX", 1, 14)]);
    assert!(
        p.errors()[0].message.contains("`.`"),
        "{}",
        p.errors()[0].message
    );
}

/// `{x:.1}` (rulings ▸ Hundred-ninth round 2, question 789): the format's
/// characters take `.`, and a format 03 does not define (`0.5`) parses and
/// is the checker's to refuse (D-HOLE-FORMAT).
#[test]
fn a_format_may_hold_a_point() {
    let p = clean("let A = \"{x:.1} {x:.0} {n:0.5}\"\n");
    let formats: Vec<_> = literals(&p)[0]
        .holes()
        .map(|h| h.format().map(|f| f.text))
        .collect();
    assert_eq!(formats, [Some(".1"), Some(".0"), Some("0.5")]);
}

#[test]
fn a_character_that_lexes_nowhere_in_a_hole_is_an_error_there() {
    let p = check("t.ldh", "let A = \"{a ü}\"\n");
    assert_eq!(errors(&p), [("D-SYNTAX", 1, 13)]);
    let p = check("t.ldh", "let A = \"{a; b}\"\n");
    assert_eq!(errors(&p), [("D-SYNTAX", 1, 12)]);
    // Found by the drift test (seed 3): a `;` before the close is a
    // terminator no expression takes.
    let p = check("t.ldh", "let A = \"{b;}\"\n");
    assert_eq!(errors(&p), [("D-SYNTAX", 1, 12)]);
}

#[test]
fn an_error_in_a_hole_leaves_the_rest_of_the_statement_parsed() {
    let p = check("t.ldh", "proc f() {\n  g(\"{a b}\", 2)\n  h(3 4)\n}\n");
    assert_eq!(errors(&p), [("D-SYNTAX", 2, 9), ("D-SYNTAX", 3, 7)]);
    let args = p
        .root()
        .descendants()
        .into_iter()
        .filter(|n| n.kind == NodeKind::Arg)
        .count();
    assert!(args >= 2, "{args}");
}

/// Guard: green before holes were parsed.
#[test]
fn a_hole_after_an_error_in_its_statement_adds_none() {
    // The statement's first error put the parser in panic mode, which a
    // hole keeps: one error per bad statement, as everywhere else.
    let p = check("t.ldh", "proc f() {\n  let = \"{a b} {\"\n  x = 1\n}\n");
    assert_eq!(errors(&p), [("D-SYNTAX", 2, 7)]);
}

#[test]
fn a_string_with_a_bad_escape_keeps_its_one_error() {
    let p = check("t.ldh", "let A = \"\\t{a b}\"\n");
    assert_eq!(errors(&p), [("D-SYNTAX", 1, 9)]);
    assert!(literals(&p).is_empty() || literals(&p)[0].holes().count() == 0);
}

/// Guard: green before holes were parsed.
#[test]
fn a_string_that_is_no_expression_has_no_holes() {
    // An asset's file, a test's name and a pattern are not templates: a
    // brace there is a character of the string.
    clean("sprite hero 8x8 from \"a{b}.png\" (idle)\n");
    clean("test t \"x {y\" {\n  tick 1\n}\n");
    clean(
        "fn f(s: text) -> u8 {\n  match s {\n    \"{a}\" => 1,\n    _ => 0\n  }\n  return 0\n}\n",
    );
}

/// A table cell's string is a template (rulings ▸ Eighty-eighth round 8,
/// question 522): its holes are parsed, and an unclosed one is the hole's
/// syntax error. Until then a cell was no template, a brace a character.
#[test]
fn a_table_cells_string_is_a_template() {
    let p = clean("record R { s: text }\ntable T: R (s) {\n  A: \"HI {n:3}\"\n}\n");
    assert!(
        p.root()
            .descendants()
            .iter()
            .any(|n| n.kind == NodeKind::Hole)
    );
    let p = check(
        "t.ldh",
        "record R { s: text }\ntable T: R (s) {\n  A: \"{n\"\n}\n",
    );
    assert_eq!(p.errors().len(), 1, "{:?}", p.errors());
    assert!(
        p.errors()[0].message.contains("a `}` closing the hole"),
        "{:?}",
        p.errors()
    );
}

#[test]
fn every_string_literal_has_one_range_however_it_is_split() {
    let src = "sprite s 8x8 from \"s.png\" (a)\nlet A = \"x{a}y\"\nlet B = \"plain\"\n";
    let p = clean(src);
    let want: Vec<_> = ["\"s.png\"", "\"x{a}y\"", "\"plain\""]
        .iter()
        .map(|s| {
            let i = src.find(s).unwrap();
            (i, i + s.len())
        })
        .collect();
    assert_eq!(p.root().string_ranges(), want);
}

#[test]
fn a_hole_counts_as_a_nesting_level() {
    let fits = format!("let A = \"{{{}1{}}}\"\n", "(".repeat(255), ")".repeat(255));
    clean(&fits);
    let deep = format!("let A = \"{{{}1{}}}\"\n", "(".repeat(256), ")".repeat(256));
    let p = check("t.ldh", &deep);
    assert_eq!(p.reprint(), deep);
    let codes: Vec<_> = p.errors().iter().map(|d| d.code).collect();
    assert_eq!(codes, [Code::NestingTooDeep]);
}

#[test]
fn deep_input_in_a_hole_is_one_error() {
    let src = format!(
        "let A = \"{{{}1{}}}\"\n",
        "(".repeat(10_000),
        ")".repeat(10_000)
    );
    std::thread::Builder::new()
        .stack_size(2 << 20)
        .spawn(move || {
            let p = check("t.ldh", &src);
            assert_eq!(p.reprint(), src);
            let codes: Vec<_> = p.errors().iter().map(|d| d.code).collect();
            assert_eq!(codes, [Code::NestingTooDeep]);
        })
        .expect("a thread")
        .join()
        .expect("no panic");
}

#[test]
fn every_template_reprints_byte_for_byte() {
    for src in [
        "let A = \"{\"\n",
        "let A = \"}{\"\n",
        "let A = \"{ }\"\n",
        "let A = \"{a:}\"\n",
        "let A = \"{:3}\"\n",
        "let A = \"x{a +}y{b c}z\"\n",
    ] {
        let p = parse("t.ldh", src);
        assert_eq!(p.reprint(), src);
        assert!(!p.errors().is_empty(), "{src:?} was accepted");
    }
}
