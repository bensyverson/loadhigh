//! The `shade` item, syntax side ([question 993](../../../project/design/11-answered-questions.md);
//! 02 ▸ Revision 1360): a top-level `shade #346856 darkgray` pins one
//! color, hex only (`#rgb` or `#rrggbb`), to a gray's name. `shade` is
//! contextual — the keyword at an item's start only, a name everywhere
//! else — and the gray slot takes any word not reserved, which words name
//! grays being the checker's (D-UNKNOWN-NAME), as an inline `sfx`'s notes
//! are (D-TONE-NOTE).

use ldh_diag::{Code, Diagnostic};
use ldh_syntax::ast::ItemKind;
use ldh_syntax::{check, parse};

fn errors(src: &str) -> Vec<Diagnostic> {
    check("t.ldh", src).errors().to_vec()
}

#[track_caller]
fn assert_parses(src: &str) {
    let errs = errors(src);
    let described: Vec<String> = errs
        .iter()
        .map(|d| format!("{}:{}: {}", d.primary.line, d.primary.col, d.message))
        .collect();
    assert!(errs.is_empty(), "{src:?}: {described:?}");
}

#[track_caller]
fn assert_error_at(src: &str, code: Code, at: (u32, u32)) {
    let errs = errors(src);
    assert_eq!(errs.len(), 1, "{src:?}: {errs:#?}");
    let d = &errs[0];
    assert_eq!(d.code, code, "{src:?}: {d:#?}");
    assert_eq!((d.primary.line, d.primary.col), at, "{src:?}: {d:#?}");
}

/// The first item's pin as written: its color and its shade's name.
fn pin(src: &str) -> (Option<String>, Option<String>) {
    let p = parse("t.ldh", src);
    assert!(p.errors().is_empty(), "{:?}", p.errors());
    let item = p.file().items().next().unwrap();
    assert_eq!(item.kind, ItemKind::Shade, "{src:?}");
    assert_eq!(item.name(), None, "{src:?}: a pin declares no name");
    item.shade_pin()
        .and_then(|s| s.written())
        .map(|(color, shade)| (Some(color.to_owned()), Some(shade.text.to_owned())))
        .unwrap_or((None, None))
}

#[test]
fn a_pin_parses() {
    assert_parses("shade #346856 darkgray\n");
    assert_parses("shade #f80 lightgray\n");
    assert_parses("shade #F80 darkgray\n");
    assert_parses("shade #ff8800 black\n");
}

#[test]
fn pins_sit_beside_other_items() {
    assert_parses(
        "palette normal (white, lightgray, darkgray, black)\nshade #346856 darkgray\nshade #f80 lightgray\nscene Play {\n  bg.pal = normal\n  wait 1\n}\nstart Play\n",
    );
}

#[test]
fn the_view_gives_the_color_and_the_shade() {
    assert_eq!(
        pin("shade #346856 darkgray\n"),
        (Some("#346856".into()), Some("darkgray".into()))
    );
    assert_eq!(
        pin("shade #f80 lightgray\n"),
        (Some("#f80".into()), Some("lightgray".into()))
    );
}

#[test]
fn the_item_declares_no_name() {
    let p = parse("t.ldh", "shade #346856 darkgray\n");
    let item = p.file().items().next().unwrap();
    assert_eq!(item.kind, ItemKind::Shade);
    assert_eq!(item.name(), None);
}

#[test]
fn shade_stays_a_name_everywhere_else() {
    assert_parses("let shade = 3\n");
    assert_parses("actor Paddle 8x8 {\n  shade: u8 = 1\n}\n");
    assert_parses("scene S {\n  shade = 1\n}\n");
    assert_parses("palette p (shade, black)\n");
    assert_parses("fn shade() -> u8 {\n  return 1\n}\n");
}

#[test]
fn a_gray_written_as_the_color_is_d_syntax() {
    // A gray already is its shade, so the color is hex only.
    assert_error_at("shade white black\n", Code::Syntax, (1, 7));
    assert_error_at("shade lightgray darkgray\n", Code::Syntax, (1, 7));
}

#[test]
fn a_color_of_wrong_digits_is_d_syntax() {
    // The lexer takes 3 to 6 hex digits as one COLOR, so the count is the
    // parser's to read (a palette's own colors are palette_shape.rs's).
    for color in ["#1234", "#12345"] {
        let src = format!("shade {color} darkgray\n");
        let errs = errors(&src);
        assert_eq!(errs.len(), 1, "{src:?}: {errs:#?}");
        assert_eq!(errs[0].code, Code::Syntax, "{src:?}: {errs:#?}");
        let found = &src[errs[0].primary.start as usize..errs[0].primary.end as usize];
        assert_eq!(found, color, "{src:?}: {errs:#?}");
    }
    // One or two digits leave `#` starting no token at all, the lexer's
    // half, as a palette color's is.
    for color in ["#1", "#12"] {
        let src = format!("shade {color} darkgray\n");
        let errs = errors(&src);
        assert_eq!(errs.len(), 1, "{src:?}: {errs:#?}");
        assert_eq!(errs[0].code, Code::Syntax, "{src:?}: {errs:#?}");
        assert_eq!(errs[0].primary.line, 1, "{src:?}: {errs:#?}");
    }
}

#[test]
fn a_missing_shade_is_d_syntax() {
    assert_error_at("shade #f80\n", Code::Syntax, (1, 11));
}

#[test]
fn a_reserved_word_is_no_shade() {
    assert_error_at("shade #f80 none\n", Code::Syntax, (1, 12));
}

#[test]
fn a_pin_reprints_byte_for_byte() {
    let src = "shade #346856 darkgray\nshade #f80 lightgray\n";
    let result = check("t.ldh", src);
    assert!(result.errors().is_empty(), "{:?}", result.errors());
    assert_eq!(result.reprint(), src);
}
