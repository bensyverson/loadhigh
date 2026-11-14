//! Rulings ▸ Eighty-first round 4, syntax side: an event's payload is
//! declared by a top-level `event` item written like a `fn` signature,
//! `event struck(dmg: u8, at: v2)`, or `event go` with no payload; `event` is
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

// ---- Eighty-first round 5: press, release and hit are the system's ------

/// Each error of `src`, which must be D-RESERVED-NAME, as `line:col
/// message | remedy`.
fn reserved(src: &str) -> Vec<String> {
    errors(src)
        .iter()
        .map(|d| {
            assert_eq!(d.code, Code::ReservedName, "{src:?}: {d:#?}");
            format!(
                "{}:{} {} | {}",
                d.primary.line,
                d.primary.col,
                d.message,
                d.remedy.as_deref().unwrap_or("")
            )
        })
        .collect()
}

const RENAME: &str =
    "name the event something else; press, release and hit are the system's events";

#[test]
fn an_event_declaration_cannot_take_a_system_events_name() {
    for (src, word, how) in [
        ("event hit\n", "hit", "collision event (on hit Walker as w)"),
        (
            "event hit(dmg: u8)\n",
            "hit",
            "collision event (on hit Walker as w)",
        ),
        ("event press()\n", "press", "button event (on press a)"),
        (
            "event release(n: u8, at: v2)\n",
            "release",
            "button event (on release a)",
        ),
    ] {
        assert_eq!(
            reserved(src),
            [format!(
                "1:7 `{word}` is the system's {how}; no program event can take its name | {RENAME}"
            )],
            "{src:?}"
        );
    }
}

#[test]
fn an_emit_cannot_name_a_system_event() {
    for (src, at) in [
        (
            "actor A 8x8 sprite d {\n  on press a { emit hit }\n}\n",
            "2:21",
        ),
        ("actor A 8x8 sprite d {\n  emit press(3, 4)\n}\n", "2:8"),
        ("scene S {\n  emit release\n}\n", "2:8"),
        ("proc p() {\n  emit hit(1)\n}\n", "2:8"),
        ("task t() {\n  emit release()\n  yield\n}\n", "2:8"),
    ] {
        let r = reserved(src);
        assert_eq!(r.len(), 1, "{src:?}: {r:#?}");
        assert!(r[0].starts_with(&format!("{at} `")), "{src:?}: {r:#?}");
        assert!(r[0].ends_with(RENAME), "{src:?}: {r:#?}");
    }
}

/// Each site is refused by itself: an emit's file may hold no declaration
/// (a payload-free event needs none), and each site must be renamed.
#[test]
fn the_declaration_and_every_emit_are_each_refused() {
    let src = "event hit(d: u8)\nproc p() {\n  emit hit(1)\n  emit hit(2)\n}\n";
    let at: Vec<String> = reserved(src)
        .iter()
        .map(|r| r.split(' ').next().unwrap().to_owned())
        .collect();
    assert_eq!(at, ["1:7", "3:8", "4:8"]);
}

#[test]
fn the_system_events_names_stay_ordinary_names() {
    assert_parses(
        "var hit: u8 = 0\nvar press: bool = false\nrecord R { release: u8, hit: u8 }\n\
         actor A 8x8 sprite d {\n  hit: u8 = 0\n  on hit A as o { hit += 1 }\n  on press a { emit Hit }\n}\n\
         proc p(hit: u8, release: u8) {\n  let press = hit + release\n  var hits = press\n}\n\
         event Hit\nevent hits(n: u8)\nevent pressed\n",
    );
}
