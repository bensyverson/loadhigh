//! The newline rule, error recovery, the fixes the parser attaches, and
//! properties over damaged input: the parser never panics, always ends, and
//! the tree always reprints the source.

use std::fs;
use std::path::Path;

use ldh_diag::Code;
use ldh_syntax::{NodeKind, SyntaxError, check, parse};

fn errors(src: &str) -> Vec<SyntaxError> {
    check("t.ldh", src).errors().to_vec()
}

fn codes(src: &str) -> Vec<(Option<&'static str>, u32, u32)> {
    errors(src)
        .iter()
        .map(|e| (e.code().map(Code::name), e.line(), e.col()))
        .collect()
}

fn assert_parses(src: &str) {
    let errs = errors(src);
    assert!(
        errs.is_empty(),
        "{src:?}: {:?}",
        errs.iter().map(SyntaxError::text).collect::<Vec<_>>()
    );
}

/// Applies every fix of every error to `src`.
fn apply_fixes(src: &str) -> String {
    let mut edits: Vec<_> = errors(src)
        .into_iter()
        .filter_map(|e| match e {
            SyntaxError::Coded(d) => Some(d.fixes.clone()),
            SyntaxError::Plain(_) => None,
        })
        .flatten()
        .collect();
    edits.sort_by_key(|e| std::cmp::Reverse(e.span.start));
    let mut out = src.to_owned();
    for e in edits {
        assert_eq!(&out[e.span.start..e.span.end], e.old);
        out.replace_range(e.span.start..e.span.end, &e.replacement);
    }
    out
}

#[test]
fn a_line_ending_in_an_operator_continues() {
    assert_parses("proc f() {\n  x = 1 +\n    2\n}\n");
    assert!(!errors("proc f() {\n  x = 1\n    + 2\n}\n").is_empty());
}

#[test]
fn the_ring_closer_ends_a_line() {
    assert_parses("actor A 8x8 {\n  h: ring<u8, 4>\n  n: u8\n}\n");
    assert_parses("proc f() {\n  let ok = ring < 4\n}\n");
}

#[test]
fn semicolons_terminate_and_runs_collapse() {
    assert_parses("proc f() { x = 1;; y = 2 ;\n\n\n z = 3 }\n");
}

#[test]
fn several_bad_lines_give_one_error_each_and_the_rest_parses() {
    let src =
        "proc f() {\n  x = = 1\n  y = 2\n  z = ) 3\n}\nproc g() {\n  w = * 4\n}\nscene S {\n}\n";
    let result = check("t.ldh", src);
    let lines: Vec<u32> = result.errors().iter().map(SyntaxError::line).collect();
    assert_eq!(lines, [2, 4, 7], "{:?}", result.errors());
    let kinds: Vec<NodeKind> = result.root().nodes().map(|n| n.kind).collect();
    assert_eq!(kinds, [NodeKind::Proc, NodeKind::Proc, NodeKind::Scene]);
}

#[test]
fn a_reserved_name_and_a_later_error_are_both_reported() {
    let got = codes("var loop: u8\nproc f() {\n  x = = 1\n}\n");
    assert_eq!(got, [(Some("D-RESERVED-NAME"), 1, 5), (None, 3, 7)]);
}

#[test]
fn else_on_a_new_line_is_reported_joined_and_fixed() {
    let src = "proc f() {\n  if a {\n    x = 1\n  }\n  else {\n    x = 2\n  }\n  y = 3\n}\n";
    assert_eq!(codes(src), [(Some("D-ELSE-ON-NEW-LINE"), 5, 3)]);
    let fixed = apply_fixes(src);
    assert!(fixed.contains("  } else {"), "{fixed}");
    assert_parses(&fixed);
}

#[test]
fn with_on_a_new_line_is_reported_and_fixed() {
    let src = "task t() {\n  race {\n    wait 1\n  }\n  with {\n    wait 2\n  }\n}\n";
    assert_eq!(codes(src), [(Some("D-ELSE-ON-NEW-LINE"), 5, 3)]);
    assert_parses(&apply_fixes(src));
}

#[test]
fn and_or_not_are_reported_and_fixed() {
    let src = "proc f() {\n  if a and b or not c {\n    x = 1\n  }\n}\n";
    let got: Vec<_> = codes(src).into_iter().map(|c| (c.0, c.2)).collect();
    assert_eq!(
        got,
        [
            (Some("D-LOGIC-SPELLING"), 8),
            (Some("D-LOGIC-SPELLING"), 14),
            (Some("D-LOGIC-SPELLING"), 17)
        ]
    );
    assert_eq!(
        apply_fixes(src),
        src.replace("a and b or not c", "a && b || ! c")
    );
    assert_parses(&apply_fixes(src));
}

#[test]
fn both_foreign_conditionals_are_fixed_to_if_else() {
    for (src, want) in [
        ("let X = a if c else b\n", "let X = if c { a } else { b }\n"),
        ("let X = c ? a : b\n", "let X = if c { a } else { b }\n"),
    ] {
        assert_eq!(codes(src)[0].0, Some("D-COND-SPELLING"));
        assert_eq!(apply_fixes(src), want);
        assert_parses(want);
    }
}

/// Regression (found by scripts/ldh_syntax_drift.py): a conditional cut
/// short before its condition panicked reading the condition's text.
#[test]
fn a_conditional_cut_short_is_a_plain_error() {
    for src in ["let X = a if\n", "let X = c ?\n", "let X = a if c else\n"] {
        assert_eq!(codes(src).len(), 1, "{src:?}");
    }
}

/// Regressions (found by scripts/ldh_syntax_drift.py): a newline after `.`
/// or after a sprite override's target is a terminator, as in Lark.
#[test]
fn a_newline_after_a_dot_or_an_override_target_ends_the_line() {
    assert!(!errors("fn level() -> map { return Level.\nmap }\n").is_empty());
    assert!(!errors("sprite s 8x8 from \"a.png\" dmg\n \"b.png\" (f)\n").is_empty());
}

/// Regression (found by scripts/ldh_syntax_drift.py): ldh.lark's CHAR
/// takes any character but `'` and `\` between the quotes, a newline too.
#[test]
fn a_character_literal_may_hold_a_newline() {
    assert_eq!(ldh_syntax::lex("'\n'").0.len(), 1);
}

#[test]
fn const_and_equals_labels_are_fixed() {
    let src = "const X = Stats(hp = 1)\n";
    let got: Vec<_> = codes(src).into_iter().map(|c| c.0).collect();
    assert_eq!(got, [Some("D-CONST-SPELLING"), Some("D-LABEL-SPELLING")]);
    assert_eq!(apply_fixes(src), "let X = Stats(hp : 1)\n");
}

fn fixes(src: &str) -> usize {
    errors(src)
        .iter()
        .map(|e| match e {
            SyntaxError::Coded(d) => d.fixes.len(),
            SyntaxError::Plain(_) => 0,
        })
        .sum()
}

/// The rewrite would rebuild the expression from its operands' text, so a
/// comment between them would be lost: the mistake is reported unfixed.
#[test]
fn a_conditional_around_a_comment_is_not_fixed() {
    let src = "proc f() {\n  let y = a if b else // keep me\n    c\n}\n";
    assert_eq!(codes(src), [(Some("D-COND-SPELLING"), 2, 13)]);
    assert_eq!(fixes(src), 0);
    let src = "proc f() {\n  let y = b ? a : /* */ c\n}\n".replace("/* */", "// c\n");
    assert_eq!(fixes(&src), 0);
}

/// Python's conditional groups to the right, `a if b else (c if d else
/// e)`, and so does C's: the chain is one mistake, fixed to an else-if.
#[test]
fn a_chain_of_conditionals_groups_to_the_right() {
    let want = "let X = if b { a } else if d { c } else { e }\n";
    for src in [
        "let X = a if b else c if d else e\n",
        "let X = b ? a : d ? c : e\n",
    ] {
        assert_eq!(codes(src), [(Some("D-COND-SPELLING"), 1, 11)], "{src:?}");
        assert_eq!(apply_fixes(src), want);
    }
    assert_parses(want);
    let src = "let X = a if b else c if d else e if f else g\n";
    assert_eq!(codes(src).len(), 1);
    let want = "let X = if b { a } else if d { c } else if f { e } else { g }\n";
    assert_eq!(apply_fixes(src), want);
    assert_parses(want);
}

/// Only an if-block (or a `let` whose value ends in one) takes an `else`,
/// and only `race` and `par` take a `with`: elsewhere the word starting the
/// line is still D-ELSE-ON-NEW-LINE, as the Python checker says, but
/// joining it to the `}` would not make the program right.
#[test]
fn else_on_a_new_line_is_fixed_only_where_it_can_follow() {
    for src in [
        "proc f() {\n  while x {\n  }\n  else {\n  }\n}\n",
        "proc f() {\n  loop {\n  }\n  with {\n  }\n}\n",
        "proc f() {\n  if x {\n  }\n  with {\n  }\n}\n",
    ] {
        assert_eq!(codes(src), [(Some("D-ELSE-ON-NEW-LINE"), 4, 3)], "{src:?}");
        assert_eq!(fixes(src), 0, "{src:?}");
    }
    let src = "proc f() {\n  let y = if a { 1 } else { 2 }\n  else {\n    x = 1\n  }\n}\n";
    assert_eq!(codes(src), [(Some("D-ELSE-ON-NEW-LINE"), 3, 3)]);
    assert_parses(&apply_fixes(src));
}

/// A reserved word where a statement or expression goes is one mistake.
#[test]
fn a_reserved_word_in_the_wrong_place_is_one_error() {
    for (src, want) in [
        ("proc f() {\n  x = in + 1\n  y = 2\n}\n", (2, 7)),
        ("proc f() {\n  else\n}\n", (2, 3)),
        ("scene S {\n  hud = 1\n}\n", (2, 3)),
        ("scene S {\n  hud\n}\n", (2, 3)),
        ("proc f() {\n  await in(1)\n}\n", (2, 9)),
    ] {
        assert_eq!(
            codes(src),
            [(Some("D-RESERVED-NAME"), want.0, want.1)],
            "{src:?}"
        );
    }
}

/// Text that does not lex is reported once, by the lexer.
#[test]
fn a_stray_character_is_one_error() {
    for (src, want) in [
        ("proc f() {\n  x = a $ b\n  y = 2\n}\n", (2, 9)),
        ("let s = \"é\" + $\n", (1, 15)),
        ("proc f() {\n  $\n}\n", (2, 3)),
        ("let a = 1\nlet b = \"\"\"oops\nlet c = 2\n", (2, 9)),
    ] {
        assert_eq!(codes(src), [(None, want.0, want.1)], "{src:?}");
    }
}

#[test]
fn columns_count_characters_not_bytes() {
    let got = codes("proc f() {\n  x = \"éé\" = 1\n}\n");
    assert_eq!(got, [(None, 2, 12)]);
}

/// A tiny deterministic generator, so the property tests need no crate.
struct Lcg(u64);
impl Lcg {
    fn below(&mut self, n: usize) -> usize {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        ((self.0 >> 33) as usize) % n
    }
}

fn corpus() -> Vec<String> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/parse/s4");
    let mut paths: Vec<_> = fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .collect();
    paths.sort();
    paths
        .iter()
        .map(|p| fs::read_to_string(p).unwrap())
        .collect()
}

/// Deleting, duplicating or swapping in a token anywhere in a real program
/// never panics or hangs, and the tree still holds every byte.
#[test]
fn damaged_programs_still_reprint_exactly() {
    let mut rng = Lcg(11);
    let junk = [
        "}", "{", "(", "else", "\n", "=", "and", "\"", "fn x", ";", "let", ",", "\"\"\"",
    ];
    for src in corpus() {
        let tokens = ldh_syntax::lex(&src).0;
        for _ in 0..60 {
            let t = tokens[rng.below(tokens.len())];
            let mut damaged = src.clone();
            match rng.below(3) {
                0 => damaged.replace_range(t.start..t.end(), ""),
                1 => damaged.insert_str(t.start, t.text(&src)),
                _ => damaged.replace_range(t.start..t.end(), junk[rng.below(junk.len())]),
            }
            let result = parse("t.ldh", &damaged);
            assert_eq!(result.reprint(), damaged);
        }
    }
}

/// Every error lies inside the source, in order.
#[test]
fn errors_come_in_source_order_within_the_file() {
    let mut rng = Lcg(5);
    for src in corpus() {
        let cut = rng.below(src.len());
        let damaged = format!(
            "{}}}){}",
            &src[..src.floor_char_boundary(cut)],
            "\n  x = = 1\n"
        );
        let result = check("t.ldh", &damaged);
        let starts: Vec<usize> = result.errors().iter().map(|e| e.span().start).collect();
        assert!(starts.windows(2).all(|w| w[0] <= w[1]));
        assert!(starts.iter().all(|&s| s <= damaged.len()));
    }
}
