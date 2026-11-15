//! A place with no initializer starts at its type's defaults (rulings ▸
//! Eighty-eighth round 10; questions 545 and 526): a record's fields at
//! their defaults, recursively, nested records and every array element
//! included, a field with no default at its type's start (a number's
//! zero); a union at its first variant, its payload the same way. It
//! reaches top-level `var`s (a `saved` one too), actors' and scenes'
//! fields with no default, at every spawn and scene start, and array
//! elements. A local always has an initializer (02: `var x: T` alone is
//! D-SYNTAX). A top-level start is held to its initializer's rules
//! (question 558 (b)): a default it reaches may not call a proc or read a
//! `var` that starts after it.

use std::collections::BTreeMap;

use ldh_interp::RunError;
use ldh_ir::TraceRecord;

use crate::support::{input, not_run, parse_clean, run};

const HEAD: &str = "game T { target: dmg, edition: 1, sram: 8192 }\n";
const R: &str = "record R { tempo: u8 = 120, step: u8 }\n";

fn outcome(src: &str, ticks: u32) -> Result<Vec<TraceRecord>, RunError> {
    let files = parse_clean("t.ldh", &format!("{HEAD}{src}"));
    run(&files, &input(ticks, &[]))
}

fn vars(src: &str, ticks: u32) -> BTreeMap<String, i64> {
    let r = outcome(src, ticks).unwrap_or_else(|e| panic!("{e:?}\n{src}"));
    r.last().expect("a record").vars.clone()
}

/// A scene whose script is `stmts`, then waits.
fn scene(decls: &str, stmts: &str) -> String {
    format!("{decls}scene S {{\n{stmts}\n  loop {{ yield }}\n}}\nstart S\n")
}

/// `var r: R` reads `tempo`'s default, and `step`, with none, its zero.
#[test]
fn a_record_var_with_no_initializer_starts_at_its_fields_defaults() {
    let v = vars(&scene(&format!("{R}var r: R\n"), "  yield"), 1);
    assert_eq!([v["r.tempo"], v["r.step"]], [120, 0], "{v:?}");
}

/// A nested record field with no default, an array field's elements and
/// a top-level array's elements each start at their record's defaults.
#[test]
fn nested_records_and_array_elements_start_at_their_defaults() {
    let src = scene(
        &format!(
            "{R}record O {{ inner: R, rs: R[2], k: u8 = 4 }}\nvar o: O\nvar arr: R[3]\n\
var a: u8 = 0\nvar b: u8 = 0\nvar c: u8 = 0\n"
        ),
        "  a = arr[2].tempo\n  b = o.rs[1].tempo\n  c = arr[0].step + o.rs[0].step",
    );
    let v = vars(&src, 1);
    assert_eq!(
        [
            v["o.inner.tempo"],
            v["o.inner.step"],
            v["o.k"],
            v["a"],
            v["b"],
            v["c"]
        ],
        [120, 0, 4, 120, 120, 0],
        "{v:?}"
    );
}

/// A field whose default is itself a construction starts at that value,
/// not at its type's defaults.
#[test]
fn a_fields_written_default_wins_over_its_types_defaults() {
    let src = scene(
        &format!("{R}record P {{ r: R = R(tempo: 9, step: 2), q: R }}\nvar p: P\n"),
        "  yield",
    );
    let v = vars(&src, 1);
    assert_eq!(
        [v["p.r.tempo"], v["p.r.step"], v["p.q.tempo"]],
        [9, 2, 120],
        "{v:?}"
    );
}

/// A union with no initializer starts at its first variant, its payload
/// at its defaults (a record payload field at its record's), else zero; so
/// does each element of an array of it, and a record's union field.
#[test]
fn a_union_starts_at_its_first_variant_with_its_payload_at_its_defaults() {
    let src = scene(
        &format!(
            "{R}union M {{ On(level: u8 = 5, r: R, n: u8), Off }}\nrecord H {{ m: M, k: u8 = 2 }}\n\
var m: M\nvar ms: M[2]\nvar h: H\nvar got: u16 = 0\n"
        ),
        "  if let .On(l, r, n) = m {\n    got = got + (l as u16) * 1000 + (r.tempo as u16) + (n as u16)\n  }\n  \
if let .On(l, r, n) = ms[1] {\n    got = got + (l as u16) * 100\n  }\n  \
if let .On(l, r, n) = h.m {\n    got = got + (l as u16) * 10 + (h.k as u16)\n  }",
    );
    // 5000 + 120 + 0, then 500, then 50 + 2.
    assert_eq!(vars(&src, 1)["got"], 5672);
}

/// An actor's field of record type with no default starts at its
/// record's defaults at the spawn, and again when a freed slot is reused.
#[test]
fn an_actor_field_with_no_default_starts_at_its_types_defaults_at_every_spawn() {
    let src = scene(
        &format!(
            "{R}var a: u8 = 0\nvar b: u8 = 0\nactor K 8x8 {{\n  r: R\n  loop {{ yield }}\n}}\npool ks: K[1]\n"
        ),
        "  if let k = spawn K in ks {\n    a = k.r.tempo\n    k.r.tempo = 1\n    kill k\n  }\n  yield\n  \
if let k = spawn K in ks {\n    b = k.r.tempo\n  }",
    );
    let v = vars(&src, 2);
    assert_eq!([v["a"], v["b"]], [120, 120], "{v:?}");
}

/// A scene's field of record type with no default starts at its record's
/// defaults.
#[test]
fn a_scene_field_with_no_default_starts_at_its_types_defaults() {
    let src = format!(
        "{R}var a: u8 = 0\nscene S {{\n  r: R\n  a = r.tempo\n  loop {{ yield }}\n}}\nstart S\n"
    );
    assert_eq!(vars(&src, 1)["a"], 120);
}

/// A default naming a constant reads it, and one naming an earlier `var`
/// reads that var's start.
#[test]
fn a_default_naming_a_constant_or_an_earlier_var_reads_it() {
    let src = scene(
        "let BASE: u8 = 7\nvar lvl: u8 = 5\nrecord C { a: u8 = BASE * 2, b: u8 = lvl }\nvar c: C\n",
        "  yield",
    );
    let v = vars(&src, 1);
    assert_eq!([v["c.a"], v["c.b"]], [14, 5], "{v:?}");
}

/// A default naming a later `var` would read it before it starts, as the
/// written `D()` would: ldh-check refuses both (question 558 (b),
/// D-VAR-NOT-STARTED), so neither runs. This test ran them and compared
/// the interpreter's two stops ("a value read before it is initialized").
#[test]
fn a_default_naming_a_later_var_is_refused_as_the_written_construction_is() {
    for var in ["var d: D", "var d: D = D()"] {
        let src = scene(
            &format!("record D {{ a: u8 = lvl }}\n{var}\nvar lvl: u8 = 5\n"),
            "  yield",
        );
        not_run(
            &parse_clean("t.ldh", &format!("{HEAD}{src}")),
            "D-VAR-NOT-STARTED",
        );
    }
}

/// A default that calls a proc would run it at power-on, outside every
/// trail, as the written `Q()` would: ldh-check refuses both (question
/// 558 (b), D-PROC-IN-EXPRESSION). This test ran them and found the two
/// starts alike, the proc run once for each.
#[test]
fn a_default_that_calls_a_proc_is_refused_as_the_written_construction_is() {
    let decls = "var cnt: u8 = 0\nproc bump() -> u8 {\n  cnt += 1\n  return cnt\n}\nrecord Q { a: u8 = bump() }\n";
    for var in ["var q: Q", "var q: Q = Q()"] {
        let src = scene(&format!("{decls}{var}\n"), "  yield");
        not_run(
            &parse_clean("t.ldh", &format!("{HEAD}{src}")),
            "D-PROC-IN-EXPRESSION",
        );
    }
}

/// A `saved` var with no initializer starts at its defaults, and a
/// restore from an empty slot leaves it there.
#[test]
fn a_saved_var_with_no_initializer_starts_at_its_defaults() {
    let src = scene(
        &format!("{R}var s: R saved\nvar got: bool = true\n"),
        "  got = restore(1)",
    );
    let v = vars(&src, 1);
    assert_eq!([v["s.tempo"], v["got"]], [120, 0], "{v:?}");
}
