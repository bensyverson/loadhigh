//! Leaf `mPaBV2`: review rv26's findings in typing, beyond its probes
//! (rv26_probes.rs): `inout` arguments, destructuring counts, rows, and a
//! literal-only local read in its own widening write.

use ldh_diag::Diagnostic;

fn checked(src: &str) -> Vec<Diagnostic> {
    let p = ldh_syntax::check("t.ldh", src);
    assert!(p.errors().is_empty(), "{src}\n{:?}", p.errors());
    ldh_check::check(&[p]).diagnostics
}

fn all(src: &str) -> Vec<String> {
    checked(src)
        .iter()
        .map(|d| format!("{}: {} :{}", d.code.name(), d.message, d.primary.line))
        .collect()
}

fn codes(src: &str) -> Vec<String> {
    checked(src)
        .iter()
        .map(|d| format!("{} :{}", d.code.name(), d.primary.line))
        .collect()
}

/// No diagnostic but W-WIDENED-LOCAL, the warning a promotion these tests
/// pin draws since leaf `RZoSi3` (rulings ▸ Forty-ninth round 1;
/// round49_widening.rs tests it).
fn clean(src: &str) {
    let got: Vec<String> = all(src)
        .into_iter()
        .filter(|d| !d.starts_with("W-WIDENED-LOCAL"))
        .collect();
    assert_eq!(got, Vec::<String>::new(), "{src}");
}

// ---- F12: an `inout` argument is exactly its parameter's type ---------------

/// Forty-eighth round 1's own case: `k` is made a `u16` by its literal,
/// so it is not the `u8` the callee writes; a narrower place is refused
/// too, and a field's.
#[test]
fn an_inout_argument_names_both_types() {
    let src = "record P { x: u16 }
proc bump8(inout x: u8) {
  x = x + 1
}
proc bump(inout x: u16) {
  x = x + 1
}
proc a() {
  var k = 300
  bump8(&k)
  var m: u8 = 1
  bump(&m)
  var p = P(x: 1)
  bump8(&p.x)
}
";
    assert_eq!(
        all(src),
        [
            "D-TYPE-MISMATCH: expected u8 in argument x of bump8, found u16 (&k) :10",
            "D-TYPE-MISMATCH: expected u16 in argument x of bump, found u8 (&m) :12",
            "D-TYPE-MISMATCH: expected u8 in argument x of bump8, found u16 (&p.x) :14"
        ]
    );
}

/// The nearest legal programs: a literal local that fits is made the
/// parameter's type, and a local of that type passes.
#[test]
fn an_inout_argument_of_the_parameters_type_is_clean() {
    clean(
        "proc bump8(inout x: u8) {
  x = x + 1
}
proc bump(inout x: u16) {
  x = x + 1
}
proc a() {
  var k = 3
  bump8(&k)
  var j = 3
  bump(&j)
  var m: u16 = 1
  bump(&m)
}
",
    );
}

// ---- F11: a destructuring of the wrong count --------------------------------

/// Fewer or more names than components, parenthesized or not; the same
/// count is clean.
#[test]
fn a_destructuring_names_both_counts() {
    let src = "proc q() {
  let (x, y) = (1, 2, 3)
  let (a, b, c) = ((4, 5))
  let (d, e) = (6, 7)
  let f: u8 = d + e
}
";
    assert_eq!(
        all(src),
        [
            "D-TYPE-MISMATCH: expected 2 components in let (x, y), found 3 components ((1, 2, 3)) :2",
            "D-TYPE-MISMATCH: expected 3 components in let (a, b, c), found 2 components ((4, 5)) :3"
        ]
    );
}

// ---- F3: a written `t.Row` before its table --------------------------------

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

/// A field's and a parameter's `t.Row` written before the table is
/// declared is a row, as a global's is.
#[test]
fn a_row_type_written_before_its_table_is_a_row() {
    let src = "record Pick { kind: foe_kinds.Row }
proc q(r: foe_kinds.Row, p: Pick) {
  let a: bool = r
  let b: bool = p.kind
}
record Foe { hp: u8, atk: u8 }
table foe_kinds: Foe (hp, atk) {
  SLIME: 12 5
}
";
    assert_eq!(
        found(src),
        ["foe_kinds.Row (r) :3", "foe_kinds.Row (p.kind) :4"]
    );
}

// ---- F4: a literal-only local read in its own widening write ---------------

/// Since the hard line (rulings ▸ Fifty-second round 1 and 2) the local is
/// its literal type, a `u8`, in its own write, so the write is
/// D-MIXED-TYPES naming both types (it was D-ANNOTATION-NEEDED naming the
/// write and the type it widened to).
#[test]
fn a_self_widening_write_mixes_the_locals_literal_type() {
    let src = "var w: u16 = 0\nproc a() {\n  var c = 0\n  c = c + w\n}\n";
    assert_eq!(
        all(src),
        ["D-MIXED-TYPES: c + w mixes u8 c with u16 w; two numbers that meet are one type :4"]
    );
}

/// The nearest legal programs: a write of the local's own width, after
/// which the local is that type; and the written type.
#[test]
fn a_self_write_that_does_not_widen_types_the_local() {
    let src = "var n: u8 = 0
var w: u16 = 0
var xs: u16[4] = [1, 2, 3, 4]
proc a() {
  var c = 0
  c = c + n
  let b: bool = c
  var total: u16 = 0
  for x in xs {
    total = total + x
  }
}
";
    assert_eq!(
        all(src),
        ["D-TYPE-MISMATCH: expected bool in local b, found u8 (c) :7"]
    );
}

// ---- F9: a write through a row reaches ROM ---------------------------------

const TABLES: &str = "record Foe { hp: u8, atk: u8 }
table foe_kinds: Foe (hp, atk) {
  SLIME: 12 5
  BAT: 9 6
}
record Pick { kind: foe_kinds.Row }
";

/// A row parameter's field and a row field's field are the table's too.
#[test]
fn a_write_through_a_row_parameter_or_field_is_a_rom_write() {
    let src = format!(
        "{TABLES}proc a(r: foe_kinds.Row) {{
  r.hp = 3
}}
proc b() {{
  var p = Pick(kind: foe_kinds.BAT)
  p.kind.atk = 1
}}
"
    );
    assert_eq!(codes(&src), ["D-ROM-WRITE :8", "D-ROM-WRITE :12"]);
}

/// A top-level `var` of a row type (typed since F3) writes ROM too.
#[test]
fn a_write_through_a_row_global_is_a_rom_write() {
    let src = format!(
        "{TABLES}var cur: foe_kinds.Row = foe_kinds.SLIME
proc a() {{
  cur.hp = 3
  cur = foe_kinds.BAT
}}
"
    );
    assert_eq!(codes(&src), ["D-ROM-WRITE :9"]);
}

/// The remedy of a row local names the record it can copy into.
#[test]
fn a_row_locals_rom_write_names_the_copy() {
    let src = format!("{TABLES}proc a() {{\n  var r = foe_kinds.BAT\n  r.hp = 3\n}}\n");
    let d = checked(&src);
    assert_eq!(d.len(), 1, "{:#?}", all(&src));
    assert_eq!(
        d[0].remedy.as_deref(),
        Some("write var r: Foe where r is declared, so it holds a copy of the row")
    );
}

/// The nearest legal programs: a copy's field, and the row local itself
/// written (a `var` may hold another row).
#[test]
fn a_copy_of_a_row_and_a_row_var_reassigned_are_clean() {
    clean(&format!(
        "{TABLES}proc a() {{
  var c: Foe = foe_kinds.BAT
  c.hp = 3
  var r = foe_kinds.BAT
  r = foe_kinds.SLIME
  var p = Pick(kind: foe_kinds.BAT)
  p.kind = foe_kinds.SLIME
}}
"
    ));
}

// ---- question 332: a subscript expects its own array's index ----------------

/// Another table's row or another array's index subscripting a top-level
/// table or array is D-TYPE-MISMATCH, read or written; its own, a plain
/// number and a cast are clean.
#[test]
fn a_subscript_of_another_arrays_index_or_tables_row_is_a_mismatch() {
    let src = format!(
        "{TABLES}table bosses: Foe (hp, atk) {{
  OGRE: 90 9
}}
var big: u8[300] = [for i in 0..300: 0]
var small: u8[4] = [1, 2, 3, 4]
proc q(r: foe_kinds.Row, i: small.Index, j: big.Index, n: u8) {{
  let a = bosses[r]
  let b = big[i]
  small[j] = 1
  let c = foe_kinds[r]
  let d = big[j]
  let e = small[n]
  let f = big[i as big.Index]
}}
"
    );
    let got: Vec<String> = all(&src)
        .into_iter()
        .map(|d| d.split(", found").next().unwrap_or("").to_owned())
        .collect();
    assert_eq!(
        got,
        [
            "D-TYPE-MISMATCH: expected bosses.Row in an index of bosses",
            "D-TYPE-MISMATCH: expected big.Index in an index of big",
            "D-TYPE-MISMATCH: expected small.Index in an index of small"
        ]
    );
}
