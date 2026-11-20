//! Typed indexes and rows under rulings ▸ Forty-eighth round 20, 21 and 25
//! (questions 212 and 214): every top-level array has `arr.Index`, a pair
//! binder over one gives it, over a field's or a local's array a plain
//! `u8` or `u16` by the length; and `t.Row` is a type.

use ldh_diag::Diagnostic;

fn checked(src: &str) -> Vec<Diagnostic> {
    let p = ldh_syntax::check("t.ldh", src);
    assert!(p.errors().is_empty(), "{src}\n{:?}", p.errors());
    ldh_check::check(&[p]).diagnostics
}

/// Each diagnostic as `CODE: message :line`.
fn all(src: &str) -> Vec<String> {
    checked(src)
        .iter()
        .map(|d| format!("{}: {} :{}", d.code.name(), d.message, d.primary.line))
        .collect()
}

fn clean(src: &str) {
    assert_eq!(all(src), Vec::<String>::new(), "{src}");
}

/// What each `let b: bool = x` says `x` is.
fn found(src: &str) -> Vec<String> {
    all(src)
        .into_iter()
        .filter_map(|d| {
            let rest = d.strip_prefix("D-TYPE-MISMATCH: expected bool in local ")?;
            Some(rest.split_once(", found ")?.1.to_owned())
        })
        .collect()
}

const ARRAYS: &str = "var small: u8[4] = [1, 2, 3, 4]
var big: u8[300] = [for i in 0..300: 0]
var dirs: Dir[8] = [for i in 0..8: .up]
let STEPS: i16[3] = [1, -1, 2]
var n: u8 = 0
var w: u16 = 0
";

/// `body` inside `proc q() { … }` after ARRAYS; its first line is 8.
fn in_proc(body: &str) -> String {
    format!("{ARRAYS}proc q() {{\n{body}}}\n")
}

// ---- items 20 and 25: arr.Index on every top-level array ---------------------------

#[test]
fn a_pair_binder_over_a_byte_array_is_its_index() {
    let src = in_proc("  for (i, x) in small {\n    let b: bool = i\n  }\n");
    assert_eq!(found(&src), ["small.Index (i) :9"]);
}

#[test]
fn a_pair_binder_over_an_array_of_enums_or_signed_numbers_is_its_index() {
    let src = in_proc(
        "  for (i, d) in dirs {\n    let b: bool = i\n  }\n  for (k, s) in STEPS {\n    let c: bool = k\n  }\n",
    );
    assert_eq!(found(&src), ["dirs.Index (i) :9", "STEPS.Index (k) :12"]);
}

#[test]
fn every_top_level_array_has_a_written_index_type() {
    let src = in_proc("  let i: dirs.Index = 7\n  let j: big.Index = 299\n  let b: bool = j\n");
    assert_eq!(found(&src), ["big.Index (j) :10"]);
    let past = in_proc("  let i: dirs.Index = 8\n");
    assert_eq!(
        all(&past),
        ["D-LITERAL-RANGE: 8 does not fit dirs.Index (max 7) in i :8"]
    );
}

/// An index past 256 elements is a `u16`, which no `u8` holds.
#[test]
fn an_index_of_a_long_array_is_a_u16() {
    let src = in_proc("  for (i, x) in big {\n    n = i\n  }\n");
    assert_eq!(
        all(&src),
        ["D-NARROWING: assigning u16 (i) to u8 var n loses bits :9"]
    );
}

/// An index is its integer to the number rules: a `u8` one goes in a `u8`
/// place, takes part in arithmetic and indexes its array (a pin).
#[test]
fn pin_an_index_is_an_integer_in_a_place_and_in_arithmetic() {
    clean(&in_proc(
        "  for (i, x) in small {\n    n = i\n    n = i + 1\n    w = i\n    n = small[i]\n  }\n",
    ));
}

#[test]
fn a_parameter_may_be_any_arrays_index() {
    let src = format!("{ARRAYS}proc p(i: dirs.Index) {{\n  let b: bool = i\n}}\n");
    assert_eq!(found(&src), ["dirs.Index (i) :8"]);
}

/// Over a field's array the index is a plain integer by the length.
#[test]
fn a_pair_binder_over_a_fields_array_is_a_plain_integer() {
    let src = "actor Hero 8x8 {\n  marks: u8[300] = [for i in 0..300: 0]\n  for (i, m) in marks {\n    let b: bool = i\n  }\n}\n";
    assert_eq!(found(src), ["u16 (i) :4"]);
}

/// Over a local array of other elements too.
#[test]
fn a_pair_binder_over_a_local_array_is_a_plain_integer() {
    let src = in_proc(
        "  var ks: i16[4] = [1, 2, 3, 4]\n  for (i, k) in ks {\n    let b: bool = i\n  }\n",
    );
    assert_eq!(found(&src), ["u8 (i) :10"]);
}

/// A field's array has no written index type: the remedy names the
/// integer by its length.
#[test]
fn a_fields_index_type_remedy_names_the_integer() {
    let src =
        "actor Hero 8x8 {\n  marks: u8[300] = [for i in 0..300: 0]\n  cur: marks.Index = 0\n}\n";
    let ds = checked(src);
    assert_eq!(ds.len(), 1, "{:#?}", all(src));
    assert_eq!(
        ds[0].remedy.as_deref(),
        Some("a typed index is of a top-level array, and marks is none: use u16")
    );
}

// ---- item 21: t.Row --------------------------------------------------------------

const TABLES: &str = "record Foe { hp: u8, atk: u8 }
table foe_kinds: Foe (hp, atk) {
  SLIME: 12 5
  BAT: 9 6
}
table bosses: Foe (hp, atk) {
  OGRE: 90 9
}
var n: u8 = 0
";

/// `body` inside `proc q() { … }` after TABLES; its first line is 11.
fn with_tables(body: &str) -> String {
    format!("{TABLES}proc q() {{\n{body}}}\n")
}

#[test]
fn a_row_name_is_a_row_of_its_table() {
    let src = with_tables("  let r: foe_kinds.Row = foe_kinds.BAT\n  let b: bool = r\n");
    assert_eq!(found(&src), ["foe_kinds.Row (r) :12"]);
}

#[test]
fn a_row_of_another_table_is_a_mismatch() {
    let src = with_tables("  let r: foe_kinds.Row = bosses.OGRE\n");
    let got = all(&src);
    assert_eq!(got.len(), 1, "{got:#?}");
    assert!(
        got[0].starts_with(
            "D-TYPE-MISMATCH: expected foe_kinds.Row in local r, found bosses.Row (bosses.OGRE)"
        ),
        "{got:#?}"
    );
}

/// A row is made by a row name, a pair binder or a cast, not a number.
#[test]
fn a_number_is_no_row() {
    let got = all(&with_tables("  let r: foe_kinds.Row = 1\n"));
    assert_eq!(got.len(), 1, "{got:#?}");
    assert!(
        got[0].starts_with("D-TYPE-MISMATCH: expected foe_kinds.Row in local r, found 1"),
        "{got:#?}"
    );
}

/// A cast makes a row; a pair binder over the table gives its `Index`, as
/// one over an array does (03 ▸ Tables, Revision 170: rulings ▸
/// Eighty-third round 3 made it so; it gave a row until leaf a2iggP).
#[test]
fn a_cast_makes_a_row_and_a_pair_binder_the_tables_index() {
    let src = with_tables(
        "  let r = n as foe_kinds.Row\n  let b: bool = r\n  for (k, f) in foe_kinds {\n    let c: bool = k\n  }\n",
    );
    assert_eq!(
        found(&src),
        ["foe_kinds.Row (r) :12", "foe_kinds.Index (k) :14"]
    );
}

/// A row reads its record's fields, indexes its table, compares with its
/// own rows and is an integer to the number rules (a pin of the corpus's
/// uses, spikes/s4/rpg.ldh).
#[test]
fn pin_a_row_reads_fields_indexes_compares_and_counts() {
    clean(&with_tables(
        "  let r = foe_kinds.SLIME\n  n = foe_kinds.SLIME.hp\n  n = foe_kinds[r].atk\n  if r == foe_kinds.BAT { n = 1 }\n  n = (r as u8) + 1\n  n = r\n",
    ));
}

/// Where its record is expected a row stands for the row, copied, as
/// before `t.Row` was built (review_r24_probes.rs ▸
/// guard_tuples_rows_and_indexes_are_not_mismatches); a record of another
/// type is still a mismatch.
#[test]
fn a_row_where_its_record_is_expected_is_the_row() {
    clean(&with_tables("  let s: Foe = foe_kinds.SLIME\n"));
    let other = format!(
        "record Hit {{ d: u8 }}\n{}",
        with_tables("  let h: Hit = foe_kinds.SLIME\n")
    );
    let got = all(&other);
    assert_eq!(got.len(), 1, "{got:#?}");
    assert!(
        got[0].starts_with("D-TYPE-MISMATCH: expected Hit in local h, found foe_kinds.Row"),
        "{got:#?}"
    );
}

/// A `match` on a row is written as an enum's and is exhaustive over the
/// rows (question 300, ruled since this was written: it pinned both
/// matches clean, the second's missing row unjudged; leaf `RZoSi3`).
#[test]
fn a_match_on_a_row_is_judged_as_an_enums() {
    assert_eq!(
        all(&with_tables(
            "  let r = foe_kinds.BAT\n  match r {\n    foe_kinds.SLIME => { n = 1 }\n    .BAT => { n = 2 }\n  }\n  match r {\n    foe_kinds.SLIME => { n = 3 }\n  }\n",
        )),
        ["D-MATCH-NOT-EXHAUSTIVE: match on foe_kinds.Row misses BAT :16"]
    );
}

#[test]
fn comparing_rows_of_two_tables_is_a_mismatch() {
    let got = all(&with_tables(
        "  if foe_kinds.SLIME == bosses.OGRE { n = 1 }\n",
    ));
    assert_eq!(got.len(), 1, "{got:#?}");
    assert!(
        got[0].starts_with("D-TYPE-MISMATCH: expected foe_kinds.Row"),
        "{got:#?}"
    );
}

#[test]
fn a_parameter_and_a_field_of_a_row_type_are_rows() {
    let src = format!(
        "{TABLES}record Pick {{ kind: foe_kinds.Row }}\nfn hp_of(k: foe_kinds.Row) -> u8 {{\n  return foe_kinds[k].hp\n}}\nproc q() {{\n  n = hp_of(bosses.OGRE)\n  let p = Pick(kind: foe_kinds.BAT)\n  let b: bool = p.kind\n}}\n"
    );
    let got = all(&src);
    assert_eq!(got.len(), 2, "{got:#?}");
    assert!(
        got[0].contains("expected foe_kinds.Row in argument k of hp_of, found bosses.Row"),
        "{got:#?}"
    );
    assert!(got[1].contains("found foe_kinds.Row (p.kind)"), "{got:#?}");
}
