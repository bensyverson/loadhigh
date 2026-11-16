//! Rulings ▸ Ninety-fourth round 5 (question 608), syntax side: an `sfx`
//! may be declared inline as one tone, a note and a length in ticks, with
//! an optional end note it glides to, `sfx blip: tone E6 to A6 for 4` (02 ▸
//! Revision 470). The form names one effect; `tone` and `to` are
//! contextual, keywords only there, and the notes are words the checker
//! reads (D-TONE-NOTE), so the parser takes any word where a note stands.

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

/// A tone as written: its start note, its end note, its length.
type Written = (String, Option<String>, String);

/// The first item's name, and its tone as written.
fn tone(src: &str) -> (Option<String>, Option<Written>) {
    let p = parse("t.ldh", src);
    assert!(p.errors().is_empty(), "{:?}", p.errors());
    let file = p.file();
    let item = file.items().next().unwrap();
    assert_eq!(item.kind, ItemKind::Sfx);
    let t = item.sfx_tone().map(|t| {
        (
            t.from().unwrap().text.to_owned(),
            t.to().map(|n| n.text.to_owned()),
            t.length().unwrap().to_owned(),
        )
    });
    (item.name().map(|n| n.text.to_owned()), t)
}

#[test]
fn a_tone_with_a_slide_parses() {
    assert_parses("sfx blip: tone E6 to A6 for 4\n");
}

#[test]
fn a_tone_without_a_slide_parses() {
    assert_parses("sfx bloop: tone G5 for 3\n");
}

#[test]
fn the_view_gives_the_name_the_notes_and_the_length() {
    assert_eq!(
        tone("sfx blip: tone E6 to A6 for 4\n"),
        (
            Some("blip".into()),
            Some(("E6".into(), Some("A6".into()), "4".into()))
        )
    );
    assert_eq!(
        tone("sfx bloop: tone Gs5 for 3\n"),
        (Some("bloop".into()), Some(("Gs5".into(), None, "3".into())))
    );
}

#[test]
fn the_file_form_has_no_tone() {
    assert_eq!(
        tone("sfx jump coin from \"assets/sfx/game.sfx\"\n"),
        (Some("jump".into()), None)
    );
    assert_eq!(tone("sfx blip bloop point\n"), (Some("blip".into()), None));
}

#[test]
fn the_tone_words_are_not_names_the_item_declares() {
    let p = parse("t.ldh", "sfx blip: tone E6 to A6 for 4\n");
    let file = p.file();
    let item = file.items().next().unwrap();
    let words: Vec<&str> = item.item_words().iter().map(|w| w.text).collect();
    assert_eq!(words, ["sfx", "blip"]);
}

#[test]
fn a_note_must_follow_tone() {
    assert_error_at("sfx blip: tone for 4\n", Code::Syntax, (1, 16));
    assert_error_at("sfx blip: tone 5 for 4\n", Code::Syntax, (1, 16));
}

#[test]
fn tone_must_follow_the_colon() {
    assert_error_at("sfx blip: E6 for 4\n", Code::Syntax, (1, 11));
}

#[test]
fn a_note_must_follow_to() {
    assert_error_at("sfx blip: tone E6 to for 4\n", Code::Syntax, (1, 22));
}

#[test]
fn the_length_is_required_and_an_integer() {
    assert_error_at("sfx blip: tone E6 to A6\n", Code::Syntax, (1, 24));
    assert_error_at("sfx blip: tone E6 for n\n", Code::Syntax, (1, 23));
    assert_error_at("sfx blip: tone E6 for\n", Code::Syntax, (1, 22));
}

#[test]
fn the_inline_form_names_one_effect() {
    assert_error_at("sfx blip blop: tone E6 for 4\n", Code::Syntax, (1, 14));
}

#[test]
fn nothing_follows_the_length() {
    assert_error_at(
        "sfx blip: tone E6 for 4 from \"x.sfx\"\n",
        Code::Syntax,
        (1, 25),
    );
}

#[test]
fn tone_and_to_stay_names_elsewhere() {
    assert_parses("var tone: u8 = 0\nlet to: u8 = 3\nproc f(to: u8) { tone = to }\n");
}
