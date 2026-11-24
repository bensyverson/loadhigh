//! Leaf zkgx2s: a record construction whose default runs a proc counts as
//! a pure right side (question 743 (a)), so in an assignment the place's
//! index expressions are read before the value, left to right, whatever
//! the place's form (04 ▸ 6, Revision 999). `bump` writes the indexes the
//! place reads and `Q`'s left-out `b` calls it, so the store lands at the
//! index read before `bump` ran. (A right side that is itself a `proc`
//! call or `rand` is hoisted into a hidden local first, so only a record
//! default reaches here.) The interpreter's values are pinned in
//! ldh-interp's place_order_values.rs. Built through gbcli and compared.

use crate::rv114_probes::{agrees_or_is_refused, must_agree, ticks};

/// `bump` sets both indexes to 1 and returns 7; `Q().b` is that call.
const HEAD: &str = r#"var i: u8 = 0
var j: u8 = 0
var n: u8 = 0
proc bump() -> u8 {
  i = 1
  j = 1
  return 7
}
proc count() -> u8 {
  n += 1
  return n
}
record Q { b: u8 = bump() }
record C { c: u8 = count() }
"#;

fn program(name: &str, extra: &str, every: &str) -> String {
    format!(
        "game {name} {{ target: dmg, edition: 1 }}\n{HEAD}{extra}scene S {{\n  every frame {{\n    i = 0\n    j = 0\n    n = 0\n{every}\n  }}\n  loop {{ yield }}\n}}\nstart S\n"
    )
}

/// A nested index, `g[i][j] = Q().b`.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_nested_index_is_read_before_the_value() {
    let src = program(
        "PlaceNested",
        "var g: u8[2][2] = [[0, 0], [0, 0]]\n",
        "    g[i][j] = Q().b",
    );
    must_agree("place-nested", &src, &ticks(3));
}

/// The compound form of a nested index.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_nested_compound_index_is_read_once_before_the_value() {
    let src = program(
        "PlaceNestedAdd",
        "var g: u8[2][2] = [[0, 0], [0, 0]]\n",
        "    g[i][j] += Q().b",
    );
    must_agree("place-nested-add", &src, &ticks(3));
}

/// A record field's array, `bx.xs[i] = Q().b`.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_record_fields_array_index_is_read_before_the_value() {
    let src = program(
        "PlaceField",
        "record Box { xs: u8[2] = [0, 0] }\nvar bx: Box = Box()\n",
        "    bx.xs[i] = Q().b",
    );
    must_agree("place-field", &src, &ticks(3));
}

/// An array of records' element's array, `recs[i].xs[j] = Q().b`.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_an_index_below_an_element_is_read_before_the_value() {
    let src = program(
        "PlaceBelow",
        "record Cell { xs: u8[2] = [0, 0], a: u8 = 0 }\nvar recs: Cell[2] = [Cell(), Cell()]\n",
        "    recs[i].xs[j] = Q().b",
    );
    must_agree("place-below", &src, &ticks(3));
}

/// Compound assignment to a field below an element, `recs[i].a += Q().b`.
#[test]
fn a_compound_field_below_an_element_reads_its_index_once_first() {
    let src = program(
        "PlaceCompoundField",
        "record Cell { xs: u8[2] = [0, 0], a: u8 = 0 }\nvar recs: Cell[2] = [Cell(), Cell()]\n",
        "    recs[i].a += Q().b",
    );
    must_agree("place-compound-field", &src, &ticks(3));
}

/// A whole element stored, `recs[i] = Cell(a: Q().b)`.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_whole_element_is_stored_where_its_index_read_first() {
    let src = program(
        "PlaceWhole",
        "record Cell { xs: u8[2] = [0, 0], a: u8 = 0 }\nvar recs: Cell[2] = [Cell(), Cell()]\n",
        "    recs[i] = Cell(a: Q().b)",
    );
    must_agree("place-whole", &src, &ticks(3));
}

/// A computed index that is itself effectful runs before the value's
/// effects: `xs[C().c] = C().c` stores 2 at 1 where value-first would
/// store 1 at 2.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_an_effectful_index_runs_before_an_effectful_value() {
    let src = program(
        "PlaceEffectfulIndex",
        "var xs: u8[4] = [0, 0, 0, 0]\n",
        "    xs[C().c] = C().c",
    );
    must_agree("place-effectful-index", &src, &ticks(3));
}

/// The same with a nested place and a compound operator.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_an_effectful_index_in_a_compound_nested_place_runs_first() {
    let src = program(
        "PlaceEffectfulNested",
        "var g: u8[4][4] = [[0, 0, 0, 0], [0, 0, 0, 0], [0, 0, 0, 0], [0, 0, 0, 0]]\n",
        "    g[C().c][i] += C().c",
    );
    must_agree("place-effectful-nested", &src, &ticks(3));
}

/// A value that reads the same element, `xs[i] = xs[i] + Q().b`: the
/// left operand's read and the place's index both precede the bump.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_value_reading_the_place_sees_the_same_index() {
    let src = program(
        "PlaceReadsSelf",
        "var xs: u8[2] = [3, 4]\n",
        "    xs[i] = xs[i] + Q().b",
    );
    must_agree("place-reads-self", &src, &ticks(3));
}

/// An actor's own array field at a computed index, written from its script.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_an_actors_array_field_index_is_read_before_the_value() {
    let src = format!(
        "game PlaceActor {{ target: dmg, edition: 1 }}\n{HEAD}actor Cat 8x8 {{\n  xs: u8[2] = [0, 0]\n  every frame {{\n    i = 0\n    xs[i] = Q().b\n  }}\n  loop {{ yield }}\n}}\nscene S {{\n  spawn Cat()\n  loop {{ yield }}\n}}\nstart S\n"
    );
    agrees_or_is_refused("place-actor", &src, &ticks(3), "computed index");
}

/// An actor's array field through a reference the script holds.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_an_index_through_a_script_held_reference_is_read_before_the_value() {
    let src = format!(
        "game PlaceRef {{ target: dmg, edition: 1 }}\n{HEAD}var seen: u8 = 0\nactor Cat 8x8 {{\n  xs: u8[2] = [0, 0]\n  loop {{ yield }}\n}}\npool cats: Cat[1]\nscene S {{\n  spawn Cat() in cats\n  every frame {{\n    i = 0\n    for c in cats {{\n      c.xs[i] = Q().b\n      seen = c.xs[1]\n    }}\n  }}\n  loop {{ yield }}\n}}\nstart S\n"
    );
    agrees_or_is_refused("place-ref", &src, &ticks(4), "computed index");
}

/// A value that reads an element of the same array of records and runs a
/// record default: pinning its reads (pinned.rs) once copied the array's
/// first byte as the chain's root, which the lowering refused.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_record_default_beside_a_read_below_an_index_lowers() {
    let src = program(
        "PlaceBeside",
        "record Cell { xs: u8[2] = [0, 0], a: u8 = 0 }\nvar recs: Cell[2] = [Cell(), Cell()]\n",
        "    recs[i].a = Q().b + recs[i].a",
    );
    must_agree("place-beside", &src, &ticks(3));
}
