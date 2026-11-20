//! How the trace records a union (06 ▸ Trace format; rulings ▸
//! Eighty-eighth round 11, question 527 (b)): `name` is the variant's
//! index and `name.<field>` each of the current variant's payload fields,
//! so the leaf set changes with the variant, in the record and in `wrote`.
//! A run whose shape asks for no arrays (TraceShape::arrays; array_trace.rs
//! has one that does) leaves an array out, a union inside it too.

use std::collections::BTreeMap;

use ldh_ir::TraceRecord;

use crate::support::{input, parse_clean, run, run_shaped};

const HEAD: &str = "game T { target: dmg, edition: 1 }\n";
/// Fight is variant 0, Fire 1 (no payload), Heal 2.
const ACT: &str = "union Act { Fight(target: u8, power: u8 = 3), Fire, Heal(amt: u8) }\n";

fn records(src: &str, ticks: u32) -> Vec<TraceRecord> {
    let files = parse_clean("t.ldh", &format!("{HEAD}{src}"));
    run(&files, &input(ticks, &[])).unwrap_or_else(|e| panic!("{e:?}\n{src}"))
}

/// A scene whose script is `stmts`, then waits.
fn scene(decls: &str, stmts: &str) -> String {
    format!("{decls}scene S {{\n{stmts}\n  loop {{ yield }}\n}}\nstart S\n")
}

/// The keys of `m` under `name` (itself and `name.…`), with their values.
fn under(m: &BTreeMap<String, i64>, name: &str) -> Vec<(String, i64)> {
    m.iter()
        .filter(|(k, _)| *k == name || k.starts_with(&format!("{name}.")))
        .map(|(k, v)| (k.clone(), *v))
        .collect()
}

fn pairs(want: &[(&str, i64)]) -> Vec<(String, i64)> {
    want.iter().map(|(k, v)| ((*k).to_owned(), *v)).collect()
}

/// A payload variant traces its index and each payload field; a variant
/// with no payload traces its index alone.
#[test]
fn a_union_var_traces_its_variant_and_the_variants_payload() {
    let src = scene(
        &format!(
            "{ACT}var a: Act = .Fight(target: 9)\nvar b: Act = .Fire\nvar c: Act = .Heal(amt: 7)\n"
        ),
        "  yield",
    );
    let v = &records(&src, 1)[0].vars;
    assert_eq!(
        under(v, "a"),
        pairs(&[("a", 0), ("a.power", 3), ("a.target", 9)])
    );
    assert_eq!(under(v, "b"), pairs(&[("b", 1)]));
    assert_eq!(under(v, "c"), pairs(&[("c", 2), ("c.amt", 7)]));
}

/// When the variant changes between ticks, the old variant's payload keys
/// go and the new one's come: nothing lingers.
#[test]
fn a_variant_change_replaces_the_payload_keys() {
    let src = scene(
        &format!("{ACT}var cur: Act = .Heal(amt: 4)\n"),
        "  yield\n  cur = .Fire\n  yield\n  cur = .Fight(target: 1, power: 2)",
    );
    let r = records(&src, 3);
    let at = |k: usize| under(&r[k].vars, "cur");
    assert_eq!(at(0), pairs(&[("cur", 2), ("cur.amt", 4)]));
    assert_eq!(at(1), pairs(&[("cur", 1)]));
    assert_eq!(
        at(2),
        pairs(&[("cur", 0), ("cur.power", 2), ("cur.target", 1)])
    );
}

/// A record's union field is traced under the record's path, and a
/// payload field that is itself a record or a `v2` is flattened as any
/// field is; a union inside an array is left out with the array, under a
/// shape that asks for no arrays.
#[test]
fn a_union_nests_in_records_and_holds_records_and_is_left_out_in_arrays() {
    let src = scene(
        "record P { hp: u8, at: v2 }\n\
union Hold { Some(p: P, n: u8), Empty }\n\
record Slot { h: Hold, n: u8 }\n\
var s: Slot = Slot(h: .Some(p: P(hp: 5, at: (1, 2)), n: 6), n: 4)\n\
var arr: Hold[2] = [.Empty, .Empty]\n",
        "  yield",
    );
    let v = &records(&src, 1)[0].vars;
    assert_eq!(
        under(v, "s"),
        pairs(&[
            ("s.h", 0),
            ("s.h.n", 6),
            ("s.h.p.at.x", 256),
            ("s.h.p.at.y", 512),
            ("s.h.p.hp", 5),
            ("s.n", 4),
        ])
    );
    assert_eq!(under(v, "arr"), pairs(&[]));
}

/// A union in an actor's field and in a scene's field is traced the same
/// way.
#[test]
fn a_union_in_an_actor_or_scene_field_is_traced() {
    let src = format!(
        "{ACT}actor K 8x8 {{\n  carry: Act = .Heal(amt: 40)\n  loop {{ yield }}\n}}\n\
scene S {{\n  grip: Act = .Fight(target: 2)\n  spawn K\n  loop {{ yield }}\n}}\nstart S\n"
    );
    let r = &records(&src, 1)[0];
    assert_eq!(
        under(&r.scene_fields, "grip"),
        pairs(&[("grip", 0), ("grip.power", 3), ("grip.target", 2)])
    );
    let k = r.actors.iter().find(|a| a.kind == "K").expect("K is live");
    assert_eq!(
        under(&k.fields, "carry"),
        pairs(&[("carry", 2), ("carry.amt", 40)])
    );
}

/// A union place with no initializer is traced as whatever it holds: its
/// variant's index and that variant's payload.
#[test]
fn a_union_with_no_initializer_is_traced_as_it_is_stored() {
    let src = scene("union M { On(level: u8), Off }\nvar blank: M\n", "  yield");
    let v = &records(&src, 1)[0].vars;
    let got = under(v, "blank");
    assert_eq!(
        got.iter().map(|(k, _)| k.as_str()).collect::<Vec<_>>(),
        ["blank", "blank.level"],
        "{got:?}"
    );
    assert_eq!(got[0].1, 0, "the first variant");
}

/// The record's line spells a union's leaves as keys like any other,
/// sorted: the tag before its payload.
#[test]
fn the_trace_line_sorts_a_unions_leaves_after_its_tag() {
    let src = scene(
        &format!("{ACT}var cur: Act = .Fight(target: 9)\nvar d: u8 = 1\n"),
        "  yield",
    );
    let line = records(&src, 1)[0].to_json_line();
    assert!(
        line.contains(r#""vars": {"cur": 0, "cur.power": 3, "cur.target": 9, "d": 1}"#),
        "{line}"
    );
}

/// The write log names a union store's leaves, the tag then the payload
/// in declaration order, as the record traces them; a record store that
/// holds a union names its leaves in field order.
#[test]
fn the_write_log_names_a_unions_leaves() {
    let src = format!(
        "{HEAD}{}",
        scene(
            &format!(
                "{ACT}record Slot {{ a: Act, n: u8 }}\nvar cur: Act = .Fire\nvar s: Slot = Slot(a: .Fire, n: 4)\n"
            ),
            "  cur = .Fight(target: 2)\n  cur = .Fire\n  s = Slot(a: .Heal(amt: 1), n: 5)\n  s.a = .Fire",
        )
    );
    let files = parse_clean("t.ldh", &src);
    let shape = ldh_interp::TraceShape {
        lines: true,
        ..Default::default()
    };
    let r = run_shaped(&files, &input(1, &[]), shape).unwrap();
    let paths: Vec<String> = r[0]
        .wrote
        .clone()
        .unwrap_or_default()
        .into_iter()
        .map(|w| w.path)
        .collect();
    assert_eq!(
        paths,
        [
            "vars.cur",
            "vars.cur.target",
            "vars.cur.power",
            "vars.cur",
            "vars.s.a",
            "vars.s.a.amt",
            "vars.s.n",
            "vars.s.a",
        ]
    );
}
