//! The canvas declaration, syntax side (02 Revision 1541; [question
//! 68](../../../project/design/11-answered-questions.md)): a top-level
//! `canvas NAME SIZE [saved]`, and `canvas` contextual — the keyword at an
//! item's start and where a type starts (the handle type), a name
//! everywhere else. The sides' range is the checker's (D-CANVAS-SIZE).

use ldh_diag::{Code, Diagnostic};
use ldh_syntax::ast::{ItemKind, TypeShape};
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
    assert!(!errs.is_empty(), "{src:?}: no error");
    let d = &errs[0];
    assert_eq!(d.code, code, "{src:?}: {d:#?}");
    assert_eq!((d.primary.line, d.primary.col), at, "{src:?}: {d:#?}");
}

/// The first item's canvas as written: its name, its size and whether it
/// is saved.
fn canvas(src: &str) -> (String, Option<(u32, u32)>, bool) {
    let p = parse("t.ldh", src);
    assert!(p.errors().is_empty(), "{:?}", p.errors());
    let item = p.file().items().next().unwrap();
    assert_eq!(item.kind, ItemKind::Canvas, "{src:?}");
    let c = item.canvas().expect("a canvas item's view");
    (item.name().unwrap().text.to_owned(), c.size(), c.is_saved())
}

#[test]
fn a_canvas_declares_a_name_and_a_size() {
    assert_eq!(
        canvas("canvas pad 128x96\n"),
        ("pad".to_owned(), Some((128, 96)), false)
    );
}

#[test]
fn a_saved_canvas_takes_the_word_a_var_takes() {
    assert_eq!(
        canvas("canvas pad 128x96 saved\n"),
        ("pad".to_owned(), Some((128, 96)), true)
    );
}

#[test]
fn a_side_out_of_range_still_parses_for_the_checker() {
    // 100 is no multiple of 8 and 256 past 248: D-CANVAS-SIZE, not syntax.
    assert_eq!(
        canvas("canvas odd 100x256\n"),
        ("odd".to_owned(), Some((100, 256)), false)
    );
    // `0x16` lexes as hex, as a picture's does.
    assert_eq!(canvas("canvas z 0x16\n").1, Some((0, 16)));
}

#[test]
fn canvases_sit_beside_other_items() {
    assert_parses(
        "canvas pad 128x96 saved\nscene Easel {\n  blit(pad, 2, 1)\n  wait 1\n}\ncanvas tiny 8x8\nstart Easel\n",
    );
}

#[test]
fn a_canvas_needs_its_size() {
    assert_error_at("canvas pad\n", Code::Syntax, (1, 11));
    assert_error_at("canvas pad saved\n", Code::Syntax, (1, 12));
}

#[test]
fn a_canvas_takes_nothing_past_saved() {
    assert_error_at("canvas pad 128x96 from \"p.png\"\n", Code::Syntax, (1, 19));
    assert_error_at("canvas pad 128x96 saved saved\n", Code::Syntax, (1, 25));
}

#[test]
fn a_canvas_needs_a_name() {
    assert_error_at("canvas 128x96\n", Code::Syntax, (1, 8));
}

#[test]
fn canvas_is_the_handle_type_where_a_type_starts() {
    let p = parse(
        "t.ldh",
        "var a: canvas = pad\nproc dab(c: canvas, p: u8) {\n  wait 1\n}\n",
    );
    assert!(p.errors().is_empty(), "{:?}", p.errors());
    let file = p.file();
    let items: Vec<_> = file.items().collect();
    let shape = items[0].binding().unwrap().ty().unwrap().shape();
    assert!(matches!(shape, TypeShape::Keyword(n) if n.text == "canvas"));
    let callable = items[1].callable().unwrap();
    let param = callable.params().next().unwrap();
    let shape = param.ty().unwrap().shape();
    assert!(matches!(shape, TypeShape::Keyword(n) if n.text == "canvas"));
}

#[test]
fn the_handle_type_is_never_optional() {
    // The keyword wins where a type starts, as `picture?` (02 ▸ Lexical
    // rules: a plain D-SYNTAX).
    assert_error_at("var a: canvas? = none\n", Code::Syntax, (1, 14));
    assert_error_at("var a: picture? = none\n", Code::Syntax, (1, 15));
}

#[test]
fn canvas_stays_a_name_everywhere_else() {
    assert_parses("let canvas = 3\n");
    assert_parses("var canvas: u8 = 0\n");
    assert_parses("proc f(canvas: u8) {\n  let x = canvas + 1\n}\n");
    assert_parses("actor A 8x8 {\n  canvas: u8 = 0\n  canvas = 3\n  wait 1\n}\n");
    assert_parses("scene S {\n  var canvas: u8 = 1\n  canvas += 1\n  wait 1\n}\n");
    assert_parses("record R { canvas: u8 }\n");
}
