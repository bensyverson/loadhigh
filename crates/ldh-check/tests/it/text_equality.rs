//! `==` and `!=` on a `text`, and on a record or array holding one at any
//! depth: D-TEXT-EQUALITY (rulings ▸ Ninety-second round 3, question 598
//! (c); 04 §6 Revision 250). What two texts' equality would compare, the
//! glyphs shown now or the stored template, is left unstated, so the
//! comparison is refused as D-UNION-EQUALITY refuses a union's.

use ldh_diag::Diagnostic;

fn checked(src: &str) -> Vec<Diagnostic> {
    let parse = ldh_syntax::check("t.ldh", src);
    assert!(parse.errors().is_empty(), "{src}\n{:?}", parse.errors());
    ldh_check::check(&[parse]).diagnostics
}

/// Each diagnostic as `CODE line:col: message | remedy`.
fn all(src: &str) -> Vec<String> {
    checked(src)
        .iter()
        .map(|d| {
            format!(
                "{} {}:{}: {} | {}",
                d.code.name(),
                d.primary.line,
                d.primary.col,
                d.message,
                d.remedy.as_deref().unwrap_or("")
            )
        })
        .collect()
}

fn codes(src: &str) -> Vec<String> {
    checked(src)
        .iter()
        .map(|d| d.code.name().to_owned())
        .collect()
}

fn scene(decls: &str, stmts: &str) -> String {
    format!("{decls}var b: bool = false\nscene S {{\n{stmts}\n  loop {{ yield }}\n}}\n")
}

const TEXTS: &str = "var t: text = \"x\"\nvar u: text = \"y\"\n";

const REMEDY: &str = "compare what the text stands for instead: keep it in a number or an enum";

#[test]
fn two_texts_are_refused() {
    let src = scene(TEXTS, "  b = t == u");
    assert_eq!(
        all(&src),
        [format!(
            "D-TEXT-EQUALITY 5:7: t == u compares text with ==; a text is shown, not compared | {REMEDY}"
        )]
    );
}

#[test]
fn a_text_beside_a_literal_is_refused_on_either_side_and_with_not_equal() {
    let src = scene(TEXTS, "  b = t != \"YES\"\n  b = \"YES\" == u");
    assert_eq!(
        all(&src),
        [
            format!(
                "D-TEXT-EQUALITY 5:7: t != \"YES\" compares text with !=; a text is shown, not compared | {REMEDY}"
            ),
            format!(
                "D-TEXT-EQUALITY 6:7: \"YES\" == u compares text with ==; a text is shown, not compared | {REMEDY}"
            ),
        ]
    );
}

/// Two literals have no place either: still a text compared.
#[test]
fn two_literals_are_refused() {
    let src = scene("", "  b = \"a\" == \"a\"");
    assert_eq!(codes(&src), ["D-TEXT-EQUALITY"], "{:#?}", all(&src));
}

/// An optional text beside a text is refused; beside `none` it is the
/// optional's presence test, which compares no text.
#[test]
fn an_optional_text_is_refused_but_its_none_test_is_not() {
    let decls = "record N { name: text }\nactor K 8x8 {\n  n: N = N(name: \"k\")\n  loop { yield }\n}\npool ks: K[2]\n";
    let src = scene(decls, "  b = ks[0]?.n.name == \"k\"");
    assert_eq!(codes(&src), ["D-TEXT-EQUALITY"], "{:#?}", all(&src));
    let src = scene(decls, "  b = ks[0]?.n.name != none");
    assert_eq!(all(&src), Vec::<String>::new());
}

/// An optional record or array holding a text, read through a chain, is
/// refused beside its own type and tested for presence beside `none`.
#[test]
fn an_optional_record_or_array_holding_a_text_beside_none_is_clean() {
    let decls = "record N { name: text }
actor K 8x8 {
  n: N = N(name: \"k\")
  names: text[2] = [\"a\", \"b\"]
  loop { yield }
}
pool ks: K[2]
var m: N = N(name: \"m\")
";
    let src = scene(decls, "  b = ks[0]?.n == m");
    assert_eq!(codes(&src), ["D-TEXT-EQUALITY"], "{:#?}", all(&src));
    let src = scene(decls, "  b = ks[0]?.names != ks[1]?.names");
    assert_eq!(codes(&src), ["D-TEXT-EQUALITY"], "{:#?}", all(&src));
    let src = scene(decls, "  b = ks[0]?.n == none\n  b = ks[0]?.names != none");
    assert_eq!(all(&src), Vec::<String>::new());
}

#[test]
fn a_record_with_a_text_field_is_refused() {
    let decls = "record M { name: text, hp: u8 }\nvar p: M = M(name: \"a\", hp: 1)\nvar q: M = M(name: \"a\", hp: 1)\n";
    let src = scene(decls, "  b = p == q");
    assert_eq!(
        all(&src),
        [
            "D-TEXT-EQUALITY 6:7: p == q compares record M, whose field name holds text, with ==; a text is shown, not compared | compare the other fields one by one with ==, leaving out name"
        ]
    );
}

#[test]
fn a_nested_records_text_field_is_refused_with_not_equal() {
    let decls = "record In { k: u8, name: text }\nrecord R { n: u8, i: In }\n\
var p: R = R(n: 1, i: In(k: 0, name: \"a\"))\nvar q: R = R(n: 1, i: In(k: 0, name: \"b\"))\n";
    let src = scene(decls, "  b = p != q");
    assert_eq!(
        all(&src),
        [
            "D-TEXT-EQUALITY 7:7: p != q compares record R, whose field i.name holds text, with !=; a text is shown, not compared | compare the other fields one by one with !=, leaving out i.name"
        ]
    );
}

#[test]
fn an_array_fields_texts_are_refused() {
    let decls = "record W { n: u8, names: text[2] }\n\
var p: W = W(n: 1, names: [\"a\", \"b\"])\nvar q: W = W(n: 1, names: [\"a\", \"b\"])\n";
    let src = scene(decls, "  b = p == q");
    let got = all(&src);
    assert_eq!(got.len(), 1, "{got:#?}");
    assert!(
        got[0].starts_with(
            "D-TEXT-EQUALITY 6:7: p == q compares record W, whose field names holds text"
        ),
        "{got:#?}"
    );
}

/// A ring field's texts are found as an array field's are, before the ring
/// itself, as a ring field's union is.
#[test]
fn a_ring_fields_texts_are_refused() {
    let decls = "record W { n: u8, log: ring<text, 2> }\nvar p: W\nvar q: W\n";
    let src = scene(decls, "  b = p == q");
    let got = all(&src);
    assert_eq!(got.len(), 1, "{got:#?}");
    assert!(
        got[0].starts_with(
            "D-TEXT-EQUALITY 6:7: p == q compares record W, whose field log holds text"
        ),
        "{got:#?}"
    );
}

#[test]
fn two_arrays_of_text_are_refused() {
    let decls = "var p: text[2] = [\"a\", \"b\"]\nvar q: text[2] = [\"a\", \"b\"]\n";
    let src = scene(decls, "  b = p == q\n  b = p != [\"a\", \"b\"]");
    assert_eq!(
        all(&src),
        [
            "D-TEXT-EQUALITY 5:7: p == q compares text with ==; a text is shown, not compared | compare the elements one by one in a for loop, each by what its text stands for",
            "D-TEXT-EQUALITY 6:7: p != [\"a\", \"b\"] compares text with !=; a text is shown, not compared | compare the elements one by one in a for loop, each by what its text stands for",
        ]
    );
}

#[test]
fn two_arrays_of_records_holding_a_text_are_refused() {
    let decls = "record M { name: text, hp: u8 }\n\
var p: M[2] = [M(name: \"a\", hp: 1), M(name: \"b\", hp: 1)]\nvar q: M[2] = [M(name: \"a\", hp: 1), M(name: \"b\", hp: 1)]\n";
    let src = scene(decls, "  b = p == q");
    assert_eq!(
        all(&src),
        [
            "D-TEXT-EQUALITY 6:7: p == q compares record M, whose field name holds text, with ==; a text is shown, not compared | compare the elements one by one in a for loop, and in each the fields other than name with =="
        ]
    );
}

/// In a condition, a `wait until`, an `expect`, and inside a larger
/// expression on either side of `&&`.
#[test]
fn it_is_refused_wherever_the_comparison_stands() {
    let src = format!(
        "{}test T \"t\" {{\n  expect t == u\n}}\n",
        scene(
            TEXTS,
            "  if t != u {\n    b = true\n  }\n  wait until t == u\n  b = b && t == u\n  b = t == u || b"
        )
    );
    let got: Vec<String> = checked(&src)
        .iter()
        .map(|d| format!("{} {}", d.code.name(), d.primary.line))
        .collect();
    assert_eq!(
        got,
        [
            "D-TEXT-EQUALITY 5",
            "D-TEXT-EQUALITY 8",
            "D-TEXT-EQUALITY 9",
            "D-TEXT-EQUALITY 10",
            "D-TEXT-EQUALITY 14"
        ],
        "{src}"
    );
}

/// A record holding a union and a text is D-UNION-EQUALITY, whatever the
/// fields' order: one error per comparison.
#[test]
fn a_record_holding_a_union_and_a_text_is_the_unions_error() {
    let decls =
        "union A { On, Off }\nrecord R { name: text, a: A }\nvar p: R = R(name: \"a\", a: .On)\n";
    let src = scene(decls, "  b = p == p");
    assert_eq!(codes(&src), ["D-UNION-EQUALITY"], "{:#?}", all(&src));
}

/// A text beside a value of another type is the pair's D-TYPE-MISMATCH,
/// as before.
#[test]
fn a_text_beside_a_number_is_a_type_mismatch() {
    let src = scene(TEXTS, "  b = t == 1");
    assert_eq!(codes(&src), ["D-TYPE-MISMATCH"], "{:#?}", all(&src));
}

/// Reported beside an unrelated error, not merged away.
#[test]
fn it_is_reported_beside_another_error() {
    let src = scene(TEXTS, "  b = t == u\n  nope = 1");
    let got = codes(&src);
    assert!(
        got.contains(&"D-TEXT-EQUALITY".to_owned()),
        "{:#?}",
        all(&src)
    );
    assert!(got.len() >= 2, "{:#?}", all(&src));
}

/// Rows of a table whose record holds a text compare as rows, by which row
/// (03 ▸ Tables), and a text is still shown.
#[test]
fn rows_of_a_record_holding_a_text_compare_as_rows() {
    let decls =
        "record R { name: text, n: u8 }\ntable tb: R (name, n) {\n  P: \"p\" 1\n  Q: \"q\" 2\n}\n";
    let src = scene(decls, "  b = tb.P == tb.Q\n  text tb.P.name at (0, 0)");
    assert_eq!(all(&src), Vec::<String>::new());
}

/// A record holding a text and a ring is this code, as one holding a union
/// and a ring is D-UNION-EQUALITY: the ring's D-TYPE-MISMATCH comes last.
#[test]
fn a_record_holding_a_text_and_a_ring_is_this_code() {
    let decls = "record R { log: ring<u8, 2>, name: text }\nvar p: R\n";
    let src = scene(decls, "  b = p == p");
    assert_eq!(codes(&src), ["D-TEXT-EQUALITY"], "{:#?}", all(&src));
}

// ---- a text pattern (leaf o3jjsG) -----------------------------------------

/// A text pattern compares texts as `==` does: refused at the pattern
/// (rulings ▸ Ninety-second round 3), where it checked clean and the
/// interpreter stopped at the arm.
#[test]
fn a_text_pattern_in_a_match_is_refused() {
    let src = scene(
        TEXTS,
        "  match t {\n    \"YES\" => { b = true }\n    _ => { b = false }\n  }",
    );
    assert_eq!(
        all(&src),
        [format!(
            "D-TEXT-EQUALITY 6:5: match pattern \"YES\" compares text as == does; a text is shown, not compared | {REMEDY}"
        )]
    );
}

/// Every text pattern of a match is refused, each once.
#[test]
fn each_text_pattern_is_refused() {
    let src = scene(
        TEXTS,
        "  match t {\n    \"YES\" => { b = true }\n    \"NO\" => { b = false }\n    _ => { }\n  }",
    );
    assert_eq!(
        codes(&src),
        ["D-TEXT-EQUALITY", "D-TEXT-EQUALITY"],
        "{:#?}",
        all(&src)
    );
}

/// A text in a variant's payload, matched by a text sub-pattern.
#[test]
fn a_text_sub_pattern_is_refused() {
    let src = scene(
        "union M { Say(s: text), Quit }\nvar m: M = .Quit\n",
        "  match m {\n    .Say(\"HI\") => { b = true }\n    _ => { }\n  }",
    );
    assert_eq!(codes(&src), ["D-TEXT-EQUALITY"], "{:#?}", all(&src));
}

/// A binder or a wildcard compares nothing.
#[test]
fn a_match_on_a_text_without_a_text_pattern_is_clean() {
    let src = scene(
        TEXTS,
        "  match t {\n    s => { u = s }\n  }\n  match t {\n    _ => { b = true }\n  }",
    );
    assert_eq!(all(&src), Vec::<String>::new());
}

/// Refused beside another error, as every elaborator refusal must be.
#[test]
fn a_text_pattern_is_refused_beside_another_error() {
    let src = scene(
        TEXTS,
        "  match t {\n    \"YES\" => { b = 300 }\n    _ => { }\n  }",
    );
    let got = codes(&src);
    assert!(
        got.contains(&"D-TEXT-EQUALITY".to_owned()),
        "{:#?}",
        all(&src)
    );
}
