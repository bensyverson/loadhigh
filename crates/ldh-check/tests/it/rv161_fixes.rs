//! Leaf `dv2YXW`'s guards beside rv161's probes: a local's origin is
//! read from the binding the use names, never from another binding of the
//! name (F1); a `var` carries its value's origin only while nothing
//! rebinds it (F2).

use ldh_diag::Diagnostic;

use super::rv101_probes::diags_files;

fn diags(src: &str) -> Vec<Diagnostic> {
    diags_files(&[("t.ldh", src)])
}

fn shown(src: &str) -> Vec<String> {
    diags(src)
        .iter()
        .map(|d| format!("{} {}: {}", d.primary.line, d.code.name(), d.message))
        .collect()
}

fn exclusivity(src: &str) -> Vec<String> {
    shown(src)
        .into_iter()
        .filter(|d| d.contains(" D-EXCLUSIVITY: "))
        .collect()
}

const ENEMY: &str = "var g: u8 = 0\nactor Enemy 8x8 {\n  hp: u8 = 3\n  mp: u8 = 1\n  loop { yield }\n}\npool foes: Enemy[4]\n";

fn calls(procs: &str, call: &str) -> String {
    format!(
        "{ENEMY}{procs}scene S {{\n  loop {{\n    for f in foes {{\n      {call}\n    }}\n    yield\n  }}\n}}\nstart S\n"
    )
}

/// The parameter's binding second and the foreign one first: each use
/// still reads its own binding's origin, and the foreign one's write is
/// foreign.
#[test]
fn a_foreign_sibling_binding_before_the_parameters_writes_foreign() {
    let src = calls(
        "proc p(e: Enemy) {\n  for o in foes {\n    let x = o\n    x.hp = 0\n  }\n  if g == 0 {\n    let x = e\n    x.hp = 0\n  }\n}\n",
        "p(f)",
    );
    let got = exclusivity(&src);
    assert_eq!(got.len(), 1, "{src}\n{:#?}", shown(&src));
    assert!(got[0].contains("Enemy.hp is written by"), "{got:#?}");
}

/// Sibling arms of a `match`, one binding the parameter and one a foreign
/// actor, each reading only: clean; the foreign arm writing is refused.
#[test]
fn sibling_match_arms_keep_each_bindings_origin() {
    let read = calls(
        "proc p(e: Enemy) {\n  match g {\n    0 => {\n      let x = e\n      x.hp = 0\n    }\n    _ => {\n      for o in foes {\n        let x = o\n        g = x.mp\n      }\n    }\n  }\n}\n",
        "p(f)",
    );
    assert_eq!(shown(&read), Vec::<String>::new(), "{read}");
    let write = read.replace("g = x.mp", "x.hp = 0");
    assert_eq!(
        exclusivity(&write).len(),
        1,
        "{write}\n{:#?}",
        shown(&write)
    );
}

/// An `if let` binding of the parameter covers its own block only: an
/// `else` block's binding of the same name to a foreign actor writes
/// foreign.
#[test]
fn an_if_let_binding_does_not_reach_its_else_block() {
    let src = calls(
        "proc p(e: Enemy?) {\n  if let x = e {\n    x.hp = 0\n  } else {\n    for o in foes {\n      let x = o\n      x.hp = 0\n    }\n  }\n}\n",
        "p(f)",
    );
    assert_eq!(exclusivity(&src).len(), 1, "{src}\n{:#?}", shown(&src));
}

/// A `var` of the parameter assigned a foreign actor later writes
/// foreign: its origin holds only while nothing rebinds it.
#[test]
fn a_var_of_the_parameter_reassigned_writes_foreign() {
    let src = calls(
        "proc p(e: Enemy) {\n  var x = e\n  for o in foes {\n    x = o\n  }\n  x.hp = 0\n}\n",
        "p(f)",
    );
    let got = exclusivity(&src);
    assert_eq!(got.len(), 1, "{src}\n{:#?}", shown(&src));
}

/// A `var` of the parameter passed `inout`, which may rebind it, writes
/// foreign after.
#[test]
fn a_var_of_the_parameter_passed_inout_writes_foreign() {
    let src = calls(
        "proc other(inout x: Enemy) {\n  for o in foes {\n    x = o\n  }\n}\nproc p(e: Enemy) {\n  var x = e\n  other(&x)\n  x.hp = 0\n}\n",
        "p(f)",
    );
    let got = exclusivity(&src);
    assert_eq!(got.len(), 1, "{src}\n{:#?}", shown(&src));
}

/// A `var` of the parameter whose field (not the var itself) is
/// assigned still writes through the parameter.
#[test]
fn a_var_of_the_parameter_whose_field_is_assigned_writes_through_it() {
    let src = calls(
        "proc p(e: Enemy) {\n  var x = e\n  x.hp = 0\n  x.mp = 2\n}\n",
        "p(f)",
    );
    assert_eq!(shown(&src), Vec::<String>::new(), "{src}");
}

// ---- F4: an Index compares with integers and its own collection's -------

const TABLES: &str = "record R { a: u8 }\ntable tb: R (a) {\n  X: 1\n  Y: 2\n}\ntable other: R (a) {\n  P: 1\n  Q: 2\n}\nvar arr: u8[2] = [0, 0]\nvar brr: u8[2] = [0, 0]\nvar ai: arr.Index = 0\nvar bi: brr.Index = 0\nvar oi: other.Index = 0\nvar ti: tb.Index = 0\nvar tj: tb.Index = 1\nvar g: u8 = 0\n";

fn compared(cond: &str) -> Vec<String> {
    let src = format!("{TABLES}proc p() {{\n  if {cond} {{\n    g = 1\n  }}\n}}\n");
    shown(&src)
}

/// A table's `Index` beside its own row, another table's index or another
/// array's index is D-TYPE-MISMATCH, as a place of it refuses each; two
/// arrays' indexes likewise (question 785, provisional).
#[test]
fn an_index_beside_a_row_or_another_collections_index_is_a_mismatch() {
    for cond in [
        "ti == tb.X",
        "tb.X == ti",
        "ti == oi",
        "ti != oi",
        "tb.X == oi",
        "ai == tb.X",
        "ai == bi",
    ] {
        let got = compared(cond);
        assert_eq!(got.len(), 1, "{cond}: {got:#?}");
        assert!(got[0].contains("D-TYPE-MISMATCH"), "{cond}: {got:#?}");
    }
}

/// An index beside a number, a literal or an index of its own collection
/// compares; a pair binder over a table, a row again, compares with a row
/// name (rulings ▸ Hundred-seventh round 6).
#[test]
fn an_index_beside_a_number_or_its_own_index_compares() {
    for cond in ["ti == g", "ti == 1", "ti == tj", "ai == g", "g != ai"] {
        assert_eq!(compared(cond), Vec::<String>::new(), "{cond}");
    }
    let src = format!(
        "{TABLES}proc p() {{\n  for (k, r) in tb {{\n    if k == tb.X {{\n      g = r.a\n    }}\n    match k {{\n      tb.X => {{ g = 1 }}\n      .Y => {{ g = 2 }}\n    }}\n  }}\n}}\n"
    );
    assert_eq!(shown(&src), Vec::<String>::new(), "{src}");
}

// ---- F3: a typed index of an empty collection has no value ---------------

const EMPTY: &str = "game T { target: dmg, edition: 1 }\nrecord R { a: u8 }\ntable tb: R (a) {\n}\nactor K 8x8 {\n  hp: u8 = 1\n}\npool ks: K[0]\nvar xs: u8[0]\n";

/// Each empty collection's index, wherever its type is written, is
/// D-INDEX-OF-EMPTY at the written type, named with what it lacks: a
/// `var`'s, an array's element, a field's, a parameter's, a cast's and a
/// payload's.
#[test]
fn a_typed_index_of_an_empty_collection_is_refused_where_written() {
    let src = format!(
        "{EMPTY}var g: tb.Index\nvar h: ks.Index[2]\nrecord P {{ i: xs.Index }}\nproc p(i: tb.Index) {{\n  let n: u8 = 0\n  let k = n as ks.Index\n}}\nevent bump(j: xs.Index)\n"
    );
    assert_eq!(
        shown(&src),
        [
            "10 D-INDEX-OF-EMPTY: tb.Index has no value: table tb has no rows",
            "11 D-INDEX-OF-EMPTY: ks.Index has no value: pool ks has no slots",
            "12 D-INDEX-OF-EMPTY: xs.Index has no value: var xs has no elements",
            "13 D-INDEX-OF-EMPTY: tb.Index has no value: table tb has no rows",
            "15 D-INDEX-OF-EMPTY: ks.Index has no value: pool ks has no slots",
            "17 D-INDEX-OF-EMPTY: xs.Index has no value: var xs has no elements",
        ],
        "{src}"
    );
}

/// An index of a collection of one checks clean; the empty collections
/// themselves, and a pair binder over one, which never runs, are not
/// refused.
#[test]
fn an_empty_collection_and_its_binders_stay_clean() {
    let one = "game T { target: dmg, edition: 1 }\nrecord R { a: u8 }\ntable tb: R (a) {\n  X: 1\n}\nactor K 8x8 {\n  hp: u8 = 1\n}\npool ks: K[1]\nvar xs: u8[1]\nvar g: tb.Index\nvar h: ks.Index\nvar i: xs.Index\n";
    assert_eq!(shown(one), Vec::<String>::new(), "{one}");
    let binders = format!(
        "{EMPTY}var n: u8 = 0\nproc p() {{\n  for (i, x) in xs {{\n    n = i\n  }}\n  for (k, r) in tb {{\n    n = r.a\n  }}\n}}\n"
    );
    assert_eq!(shown(&binders), Vec::<String>::new(), "{binders}");
}

// ---- suspected: a pool's capacity named by a constant ---------------------

/// A pool whose capacity a top-level `let` names has an index as one
/// written with a number does: typed, and a literal judged against the
/// constant (it was D-CHECKER-GAP, `a global of no known type`).
#[test]
fn a_pool_index_with_a_constant_capacity_is_typed() {
    let src = |lit: u8| {
        format!(
            "game T {{ target: dmg, edition: 1 }}\nlet N = 3\nactor K 8x8 {{\n  hp: u8 = 1\n  loop {{ yield }}\n}}\npool ks: K[N]\nvar h: ks.Index = {lit}\nscene S {{\n  if let b = ks[h] {{\n    b.hp = 2\n  }}\n  loop {{ yield }}\n}}\nstart S\n"
        )
    };
    assert_eq!(shown(&src(2)), Vec::<String>::new());
    assert_eq!(
        shown(&src(3)),
        ["8 D-LITERAL-RANGE: 3 does not fit ks.Index (max 2) in h"]
    );
}

/// The constant's capacity reaches what a written one does: a literal
/// subscript past it is D-LITERAL-RANGE, and a capacity of 0 has an index
/// of no value.
#[test]
fn a_constant_capacity_judges_subscripts_and_an_empty_pool() {
    let head = |n: u8| {
        format!(
            "game T {{ target: dmg, edition: 1 }}\nlet N = {n}\nactor K 8x8 {{\n  hp: u8 = 1\n  loop {{ yield }}\n}}\npool ks: K[N]\n"
        )
    };
    let past = format!(
        "{}scene S {{\n  if let b = ks[3] {{\n    b.hp = 2\n  }}\n  loop {{ yield }}\n}}\nstart S\n",
        head(3)
    );
    let got = shown(&past);
    assert!(
        got.len() == 1 && got[0].starts_with("9 D-LITERAL-RANGE: 3 does not fit"),
        "{got:#?}"
    );
    let empty = format!("{}var h: ks.Index\n", head(0));
    assert_eq!(
        shown(&empty),
        ["8 D-INDEX-OF-EMPTY: ks.Index has no value: pool ks has no slots"]
    );
}

// ---- linearity of the scoped origins --------------------------------------

fn time(src: &str) -> std::time::Duration {
    let parses = [ldh_syntax::check("t.ldh", src)];
    assert!(parses[0].errors().is_empty(), "{:?}", parses[0].errors());
    (0..3)
        .map(|_| {
            let t = std::time::Instant::now();
            let _ = ldh_check::check(&parses);
            t.elapsed()
        })
        .min()
        .expect("three runs")
}

/// One proc of `n` sibling blocks binding one name, alternately to the
/// parameter's actor and to a foreign one, each read through: every use
/// finds its binding by where it stands.
fn sibling_bindings(n: usize) -> String {
    let mut body = String::new();
    for i in 0..n {
        if i % 2 == 0 {
            body.push_str("  if g == 0 {\n    let x = e\n    x.hp = 0\n  }\n");
        } else {
            body.push_str("  for o in foes {\n    let x = o\n    g = x.mp\n  }\n");
        }
    }
    calls(&format!("proc p(e: Enemy) {{\n{body}}}\n"), "p(f)")
}

/// Eight times the blocks check in at most sixteen times as long.
#[test]
#[ignore = "pre-release: a timing bound"]
fn prerelease_timing_dv2yxw_sibling_bindings_of_one_name_are_linear() {
    assert_eq!(shown(&sibling_bindings(8)), Vec::<String>::new());
    let a = time(&sibling_bindings(500)).max(std::time::Duration::from_millis(2));
    let b = time(&sibling_bindings(4000));
    eprintln!("small {a:?} large {b:?}");
    assert!(
        b.as_secs_f64() <= a.as_secs_f64() * 16.0,
        "{a:?} then {b:?}"
    );
}
