//! Declared unions run as the built-in `Choice` does, a variant's index
//! and its payload (03 ▸ Unions): construction with and without a
//! payload, a payload field's default, `match` with binders, nested and
//! literal sub-patterns and guards, `is`, `if let` and `guard let`, and a
//! union stored in a field, an array, a record, an event's payload and a
//! `saved` var.

use std::collections::BTreeMap;

use ldh_interp::RunError;
use ldh_ir::TraceRecord;

use crate::support::{input, parse_clean, run};

const HEAD: &str = "game T { target: dmg, edition: 1, sram: 8192 }\n";
const ACT: &str = "union Act { Fight(target: u8, power: u8 = 3), Fire, Heal(amt: u8) }\n";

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

/// `power` of each variant, through a `match` whose arms bind the payload;
/// `.Fight(target: 5)` leaves `power` to its default, 3.
#[test]
fn a_match_binds_each_variants_payload_and_a_left_out_field_takes_its_default() {
    let src = scene(
        &format!(
            "{ACT}var a: u8 = 0\nvar b: u8 = 0\nvar c: u8 = 0\nvar d: u8 = 0\n\
fn power(x: Act) -> u8 {{\n  match x {{\n    .Fight(t, p) => {{ return t * 10 + p }}\n    \
.Fire => {{ return 1 }}\n    .Heal(h) => {{ return h + 100 }}\n  }}\n}}\n"
        ),
        "  a = power(.Fight(target: 5))\n  b = power(Act.Fight(target: 2, power: 7))\n  \
c = power(.Fire)\n  d = power(.Heal(amt: 4))",
    );
    let v = vars(&src, 1);
    assert_eq!([v["a"], v["b"], v["c"], v["d"]], [53, 27, 1, 104], "{v:?}");
}

/// A sub-pattern may be a literal or a nested variant, which narrows its
/// arm (rulings ▸ Twenty-fifth round 3), and an arm's guard is tested
/// after its pattern binds.
#[test]
fn nested_and_literal_sub_patterns_and_guards_choose_the_arm() {
    let src = scene(
        "union Mode { Off, On(level: u8) }\nunion Wrap { W(m: Mode), Bare }\n\
var n: u16 = 0\n\
fn pick(w: Wrap) -> u16 {\n  match w {\n    .W(.On(3)) => { return 1 }\n    \
.W(.On(l)) if l > 5 => { return 2 }\n    .W(_) => { return 3 }\n    .Bare => { return 4 }\n  }\n}\n",
        "  n = pick(.W(.On(level: 3))) * 1000 + pick(.W(.On(level: 9))) * 100 + \
pick(.W(.On(level: 4))) * 10 + pick(.Bare)",
    );
    assert_eq!(vars(&src, 1)["n"], 1234);
}

/// `is` tests the tag alone; `if let` and `guard let` match a variant and
/// bind its payload, and fall through on another variant.
#[test]
fn is_if_let_and_guard_let_read_a_unions_tag_and_payload() {
    let src = scene(
        &format!(
            "{ACT}var cur: Act = .Heal(amt: 6)\nvar other: Act = .Fire\n\
var heal: bool = false\nvar fire: bool = true\nvar got: u8 = 0\nvar missed: u8 = 0\nvar after: u8 = 0\n"
        ),
        "  heal = cur is .Heal\n  fire = cur is Act.Fire\n  \
if let .Heal(h) = cur {\n    got = h\n  }\n  \
if let .Heal(h) = other {\n    got = 99\n  } else {\n    missed = 1\n  }\n  \
guard let .Heal(k) = cur else { return }\n  after = k + 1",
    );
    let v = vars(&src, 1);
    assert_eq!(
        [v["heal"], v["fire"], v["got"], v["missed"], v["after"]],
        [1, 0, 6, 1, 7],
        "{v:?}"
    );
}

/// A union is a value: it is stored in a top-level var, an array element,
/// a record's field and an actor's field, each written through its place,
/// and read back by a `match`.
#[test]
fn a_union_is_stored_in_vars_arrays_records_and_actor_fields() {
    let src = scene(
        &format!(
            "{ACT}record Slot {{ a: Act, n: u8 }}\n\
var arr: Act[2] = [.Fire, .Heal(amt: 1)]\n\
var s: Slot = Slot(a: .Fire, n: 2)\n\
var n: u8 = 0\n\
fn amt(x: Act) -> u8 {{\n  match x {{\n    .Heal(h) => {{ return h }}\n    _ => {{ return 0 }}\n  }}\n}}\n\
actor K 8x8 {{\n  carry: Act = .Heal(amt: 40)\n  loop {{ yield }}\n}}\n"
        ),
        "  spawn K\n  arr[0] = .Heal(amt: 20)\n  s.a = arr[0]\n  \
let k: Act = .Heal(amt: amt(s.a) + amt(arr[1]))\n  \
n = amt(k) + amt(K.carry)\n  K.carry = .Fire\n  n = n + amt(K.carry)",
    );
    assert_eq!(vars(&src, 1)["n"], 61);
}

/// An event carries a union in its payload to its handler's binder.
#[test]
fn an_event_carries_a_union_to_its_handler() {
    let src = scene(
        &format!(
            "{ACT}var n: u8 = 0\nevent Did(a: Act)\n\
actor K 8x8 {{\n  on Did(x) {{\n    if let .Fight(t, p) = x {{\n      n = t + p\n    }}\n  }}\n  \
loop {{ yield }}\n}}\n"
        ),
        "  spawn K\n  yield\n  emit Did(.Fight(target: 30))",
    );
    assert_eq!(vars(&src, 2)["n"], 33);
}

/// A `saved` union var is copied into a slot by `save` and back by
/// `restore`, payload and all.
#[test]
fn a_saved_union_var_survives_save_and_restore() {
    let src = scene(
        &format!("{ACT}var keep: Act = .Heal(amt: 9) saved\nvar n: u8 = 0\nvar ok: bool = false\n"),
        "  save(0)\n  keep = .Fire\n  ok = restore(0)\n  \
if let .Heal(h) = keep {\n    n = h\n  }",
    );
    let v = vars(&src, 1);
    assert_eq!([v["ok"], v["n"]], [1, 9], "{v:?}");
}

/// A union var written with no initializer starts as its first variant,
/// its payload zeros, as zeroed memory reads (open question 526,
/// provisional; a record var starts as zeros the same way, TG-2).
#[test]
fn a_union_var_with_no_initializer_starts_as_its_first_variant_zeroed() {
    let src = scene(
        "union M { On(level: u8), Off }\nvar blank: M\nvar arr: M[2]\n\
var first: bool = false\nvar n: u8 = 7\n",
        "  first = blank is .On && arr[1] is .On\n  if let .On(l) = blank {\n    n = l\n  }",
    );
    let v = vars(&src, 1);
    assert_eq!([v["first"], v["n"]], [1, 0], "{v:?}");
}

/// The trace has no form for a union (06 ▸ Trace format; open question
/// 527): a union var is left out of `vars` as an array is, and a record's
/// union field out of its traced leaves, while the rest is traced.
#[test]
fn the_trace_leaves_a_union_out_and_keeps_the_rest() {
    let src = scene(
        &format!(
            "{ACT}record Slot {{ a: Act, n: u8 }}\nvar cur: Act = .Fire\nvar s: Slot = Slot(a: .Fire, n: 4)\n"
        ),
        "  s.n = 5",
    );
    let v = vars(&src, 1);
    assert_eq!(v.get("cur"), None, "{v:?}");
    assert_eq!(v.get("s.a"), None, "{v:?}");
    assert_eq!(v["s.n"], 5, "{v:?}");
}

/// The write log names only traced leaves, so a write of a union var or
/// a record's union field logs nothing for the union.
#[test]
fn the_write_log_leaves_a_union_out() {
    let src = format!(
        "{HEAD}{}",
        scene(
            &format!(
                "{ACT}record Slot {{ a: Act, n: u8 }}\nvar cur: Act = .Fire\nvar s: Slot = Slot(a: .Fire, n: 4)\n"
            ),
            "  cur = .Heal(amt: 2)\n  s = Slot(a: .Fire, n: 5)",
        )
    );
    let files = parse_clean("t.ldh", &src);
    let shape = ldh_interp::TraceShape {
        lines: true,
        ..Default::default()
    };
    let r = crate::support::run_shaped(&files, &input(1, &[]), shape).unwrap();
    let paths: Vec<String> = r[0]
        .wrote
        .clone()
        .unwrap_or_default()
        .into_iter()
        .map(|w| w.path)
        .collect();
    assert_eq!(paths, ["vars.s.n"]);
}

/// A union or record that holds itself has no size; ldh-check accepts one
/// (a checker defect, this leaf's report), and the interpreter refuses it
/// rather than recurse without end building its storage.
#[test]
fn a_type_that_holds_itself_is_refused_not_a_stack_overflow() {
    for decls in [
        "union U { A(x: U), B }\nvar u: U = .B\n",
        "record Q { r: Q[1], n: u8 }\nvar q: Q\n",
    ] {
        match outcome(&scene(decls, "  yield"), 1) {
            Err(RunError::Unsupported(u)) => {
                assert!(u.what.contains("holds itself"), "{decls}: {u:?}");
            }
            other => panic!("{decls}: {other:?}"),
        }
    }
}
