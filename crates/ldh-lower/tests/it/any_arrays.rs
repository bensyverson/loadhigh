//! Leaf qyEY4k: `any(arr, pred)` and `all(arr, pred)` over an array (03 ▸
//! A protocol as the set of its live conformers, Revision 115; ldh-interp
//! builtins.rs ▸ any_all): `pred` with `it` each element in index order,
//! left on the first element that settles the answer. The RPG's
//! `any(foes, it.hp > 0)` over an array of records was refused as "a pool
//! given this way", and one over scalars as "an `any` or `all` over an
//! array". crates/ldh-oracle/tests/it/any_arrays.rs holds the ROM to the
//! interpreter.

use crate::support::lower_text;

#[track_caller]
fn lowers(name: &str, text: &str) {
    if let Err(e) = lower_text(name, text) {
        panic!("{name}: {e}");
    }
}

/// The RPG's own form: `any` over a top-level array of records in a `fn`.
#[test]
fn any_over_a_record_array_in_a_fn_lowers() {
    lowers(
        "aa-rec",
        r"game AaRec { target: dmg, edition: 1 }
record Foe { hp: u8, atk: u8 }
var foes: Foe[3] = [Foe(hp: 1, atk: 2), Foe(hp: 0, atk: 1), Foe(hp: 2, atk: 3)]
var a: bool = false
var b: bool = false
fn foes_alive() -> bool { return any(foes, it.hp > 0) }
fn all_strong() -> bool { return all(foes, it.atk >= 2) }
scene S {
  every frame {
    a = foes_alive()
    b = all_strong()
  }
  loop { yield }
}
start S
",
    );
}

/// Over scalars: a top-level array, a parameter, a condition, and in a
/// scene's script.
#[test]
fn any_and_all_over_scalar_arrays_lower() {
    lowers(
        "aa-scalar",
        r"game AaScalar { target: dmg, edition: 1 }
var xs: u8[4] = [1, 5, 2, 9]
var d: bool = false
var e: bool = false
var n: u8 = 0
fn big(ys: u8[4], k: u8) -> bool { return any(ys, it > k) }
scene S {
  every frame {
    d = all(xs, it < 9)
    e = big(xs, 8)
    if any(xs, it == 7) { n +%= 1 }
  }
  loop { yield }
}
start S
",
    );
}

/// An actor's field as the set is the computed-index read of an owner's
/// field, which the backend refuses by name for a `for` over it too.
#[test]
fn any_over_an_owner_field_array_is_refused_by_name() {
    let e = lower_text(
        "aa-fields",
        r"game AaFields { target: dmg, edition: 1 }
var f: bool = false
var g: bool = false
actor Bag 8x8 {
  inv: u8[3] = [0, 4, 1]
  loop {
    g = any(inv, it > 3)
    yield
  }
}
scene S {
  marks: i8[2] = [-1, 2]
  every frame { f = all(marks, it < 0) }
  spawn Bag()
  loop { yield }
}
start S
",
    )
    .expect_err("a computed index into an owner's field lowers");
    assert!(
        e.to_string()
            .contains("a computed index into an owner's field"),
        "another refusal: {e}"
    );
}

/// An array's walk inside a pool's `for` body touches no walk base.
#[test]
fn any_over_an_array_inside_a_pool_walk_lowers() {
    lowers(
        "aa-in-for",
        r"game AaInFor { target: dmg, edition: 1 }
var xs: u8[3] = [1, 2, 3]
var n: u8 = 0
actor B 8x8 { v: u8 = 0 }
pool bs: B[2]
scene S {
  spawn B(v: 2) in bs
  every frame {
    for b in bs {
      if any(xs, it == b.v) { n +%= 1 }
    }
  }
  loop { yield }
}
start S
",
    );
}

/// An index is one byte: a walk over more than 256 elements is refused by
/// name, as `for` refuses one (for_arrays.rs).
#[test]
fn any_over_more_than_256_elements_is_refused_by_name() {
    let e = lower_text(
        "aa-long",
        r"game AaLong { target: dmg, edition: 1 }
var xs: u8[300]
var d: bool = false
scene S {
  every frame { d = any(xs, it == 7) }
  loop { yield }
}
start S
",
    )
    .expect_err("a walk past 256 elements lowers");
    assert!(
        e.to_string().contains("more than 256 elements"),
        "another refusal: {e}"
    );
}

/// A predicate holding `it` inside each kind of expression that can hold
/// one (any_arrays.rs ▸ children_mut walks the kinds one by one, with no
/// wildcard, so a new `ExprKind` is a compile error there): each lowers
/// (an `it` left unreplaced is refused as a name with no place, so it
/// would not).
#[test]
fn a_predicate_holding_it_in_each_expression_kind_lowers() {
    let cases: [(&str, &str); 10] = [
        ("field", "it.hp > 0"),
        ("unary", "!(it.hp == 0)"),
        ("convert", "(it.hp as u16) > 3"),
        ("binary", "it.hp + it.atk > 3"),
        ("if", "if it.hp > 1 { it.atk > 1 } else { it.atk > 2 }"),
        ("call", "weak(it.hp, it.atk)"),
        ("index", "xs[it.hp] > 1"),
        ("record", "Foe(hp: it.hp, atk: 1).hp > 0"),
        ("array", "[it.hp, it.atk][1] > 1"),
        ("logic", "it.hp > 0 && (it.atk > 0 || it.hp > 5)"),
    ];
    for (name, pred) in cases {
        let src = format!(
            "game AaKinds {{ target: dmg, edition: 1 }}
record Foe {{ hp: u8, atk: u8 }}
var foes: Foe[3] = [Foe(hp: 1, atk: 2), Foe(hp: 0, atk: 1), Foe(hp: 2, atk: 3)]
var xs: u8[4] = [1, 5, 2, 9]
var a: bool = false
fn weak(h: u8, k: u8) -> bool {{ return h > k }}
scene S {{
  every frame {{ a = any(foes, {pred}) }}
  loop {{ yield }}
}}
start S
"
        );
        lowers(&format!("aa-kind-{name}"), &src);
    }
}
