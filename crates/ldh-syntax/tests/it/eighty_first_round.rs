//! Rulings ▸ Eighty-first round 4, syntax side: an event's payload is
//! declared by a top-level `event` item written like a `fn` signature,
//! `event hit(dmg: u8, at: v2)`, or `event go` with no payload; `event` is
//! reserved.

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
    assert!(!errs.is_empty(), "{src:?}: no error");
    let d = &errs[0];
    assert_eq!(d.code, code, "{src:?}: {d:#?}");
    assert_eq!((d.primary.line, d.primary.col), at, "{src:?}: {d:#?}");
}

/// The first item's kind, name, and payload as `name: type` pairs.
fn event(src: &str) -> (ItemKind, String, Vec<String>) {
    let p = parse("t.ldh", src);
    let file = p.file();
    let item = file.items().next().expect("an item");
    let name = item.name().map_or(String::new(), |n| n.text.to_owned());
    let payload = item
        .event_payload()
        .map(|p| {
            format!(
                "{}: {}",
                p.name().map_or("?", |n| n.text),
                p.ty()
                    .map_or(String::new(), |t| t.0.text().trim().to_owned())
            )
        })
        .collect();
    (item.kind, name, payload)
}

#[test]
fn an_event_declares_its_payload_like_a_signature() {
    let src = "event Scored(points: u8, at: v2)\n";
    assert_parses(src);
    assert_eq!(
        event(src),
        (
            ItemKind::Event,
            "Scored".to_owned(),
            vec!["points: u8".to_owned(), "at: v2".to_owned()]
        )
    );
}

#[test]
fn an_event_may_declare_no_payload() {
    for src in ["event go\n", "event go()\n"] {
        assert_parses(src);
        assert_eq!(event(src), (ItemKind::Event, "go".to_owned(), vec![]));
    }
}

#[test]
fn a_payload_may_wrap_after_a_comma_and_end_with_one() {
    let src = "event Hit(\n  dmg: u8,\n  pos: v2,\n)\n";
    assert_parses(src);
    assert_eq!(
        event(src).2,
        vec!["dmg: u8".to_owned(), "pos: v2".to_owned()]
    );
}

#[test]
fn a_payload_takes_any_written_type() {
    let src = "event Moved(path: u8[4], who: Hero?, hist: ring<u8, 4>)\n";
    assert_parses(src);
    assert_eq!(event(src).2.len(), 3);
}

#[test]
fn event_is_reserved() {
    assert_error_at(
        "proc p() {\n  let event = 3\n}\n",
        Code::ReservedName,
        (2, 7),
    );
    assert_error_at("var event: u8 = 0\n", Code::ReservedName, (1, 5));
}

#[test]
fn a_payload_value_needs_its_type() {
    assert_error_at("event go(a)\n", Code::Syntax, (1, 11));
}

#[test]
fn a_payload_value_takes_no_default_and_no_inout() {
    assert_error_at("event go(a: u8 = 3)\n", Code::Syntax, (1, 16));
    assert!(!errors("event go(inout a: u8)\n").is_empty());
}

#[test]
fn an_event_has_no_body_or_result() {
    assert_error_at("event go(a: u8) -> u8\n", Code::Syntax, (1, 17));
    assert_error_at("event go(a: u8) { }\n", Code::Syntax, (1, 17));
}

#[test]
fn an_event_needs_a_name() {
    assert_error_at("event (a: u8)\n", Code::Syntax, (1, 7));
}

#[test]
fn an_event_inside_a_body_is_refused_at_the_word() {
    let errs = errors("proc p() {\n  event go\n}\n");
    let d = errs.first().expect("an error");
    assert_eq!((d.primary.line, d.primary.col), (2, 3), "{d:#?}");
    assert!(d.message.contains("event"), "{d:#?}");
}
