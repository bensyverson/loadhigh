//! Review reviewer-93 (2026-11-27) of 6184e6f6: W-SEAMLESS-STREAMS folds
//! a goto reached through several trails into one warning by its span
//! alone, so two gotos in two files at the same byte span are one.

use ldh_lower::seamless_streams;

const GAME: &str = "game G { target: dmg, edition: 1 }\n";

fn tileset(name: &str, kinds: usize) -> String {
    let names: Vec<String> = (0..kinds).map(|k| format!("{name}_{k}")).collect();
    format!(
        "tiles {name} ({})\nmap m_{name} cell 8 legend {{ '.': {name}_0 }} \"\"\"\n.\n\"\"\"\n",
        names.join(", ")
    )
}

/// A's goto in `a.ldh` and B's in `b.ldh`, padded so both sit at one byte
/// span: two statements, two warnings (A streams `tc` over `ta`'s slots,
/// B streams `tc` over `tb`'s).
#[test]
fn two_gotos_in_two_files_at_one_span_are_two_warnings() {
    let head = format!(
        "{GAME}{}{}{}scene C {{\n  map m_tc\n  loop {{ yield }}\n}}\nstart A\n",
        tileset("ta", 200),
        tileset("tb", 200),
        tileset("tc", 200),
    );
    let a = format!("{head}scene A {{\n  map m_ta\n  wait 3\n  goto C seamless\n}}\n");
    let pad = format!("//{}\n", "x".repeat(head.len() - 3));
    assert_eq!(pad.len(), head.len());
    let b = format!("{pad}scene B {{\n  map m_tb\n  wait 3\n  goto C seamless\n}}\n");
    assert_eq!(a.find("goto C"), b.find("goto C"));
    let parses = Box::leak(Box::new(vec![
        ldh_syntax::check("a.ldh", &a),
        ldh_syntax::check("b.ldh", &b),
    ]));
    let c = ldh_check::check(parses);
    assert!(c.runnable().is_some(), "{:?}", c.diagnostics);
    let s = seamless_streams(&c).expect("analyzes");
    let files: Vec<_> = s.iter().map(|o| o.origin.file).collect();
    assert_eq!(s.len(), 2, "one warning a goto: {files:?} {s:?}");
}

/// The control: the same two files, B's goto one byte later, warn twice.
#[test]
fn the_control_two_gotos_at_two_spans_are_two_warnings() {
    let head = format!(
        "{GAME}{}{}{}scene C {{\n  map m_tc\n  loop {{ yield }}\n}}\nstart A\n",
        tileset("ta", 200),
        tileset("tb", 200),
        tileset("tc", 200),
    );
    let a = format!("{head}scene A {{\n  map m_ta\n  wait 3\n  goto C seamless\n}}\n");
    let pad = format!("//{}\n", "x".repeat(head.len() - 2));
    let b = format!("{pad}scene B {{\n  map m_tb\n  wait 3\n  goto C seamless\n}}\n");
    let parses = Box::leak(Box::new(vec![
        ldh_syntax::check("a.ldh", &a),
        ldh_syntax::check("b.ldh", &b),
    ]));
    let c = ldh_check::check(parses);
    assert!(c.runnable().is_some(), "{:?}", c.diagnostics);
    assert_eq!(seamless_streams(&c).expect("analyzes").len(), 2);
}
