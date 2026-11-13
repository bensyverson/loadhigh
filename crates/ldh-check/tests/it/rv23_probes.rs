//! Probes from the independent review rv23 of c6bb075 and fa9e9f3 (the
//! fixes of reviews rv20 and rv21, rulings ▸ Forty-seventh round 1 to 7).
//! Each asserts the behavior the design states; the ignored ones are red
//! today, each with its reason. Forms questions 220 to 223 leave open are
//! not probed as red.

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

/// A single kind Ball (lines 1 to 4).
const DECLS: &str = "actor Ball 8x8 {
  vx: i8 = 0
}
var flag: bool = false
";

fn with(body: &str) -> String {
    format!("{DECLS}{body}")
}

// ---- D-OPTIONAL-UNCHECKED: false errors on correct programs ----------------

/// 04 §6 ▸ `&&` and `||` short-circuit: the right operand runs only when the
/// left does not decide, so `b != none && b.vx > 0` never reads through
/// none, wherever it stands. optional_flow.rs narrows by `!= none` only in
/// an `if` condition (`if_stmt`, `if_expr`); in a `return`, a `let` or an
/// assignment `visit` judges `b.vx` with nothing narrowed. The same
/// expression is clean as an `if` condition (rv21_fixes.rs ▸
/// pin_an_and_chain_with_a_none_test_checks_clean).
#[test]
/// An `&&` chain narrowed its later operands until rulings ▸ Seventy-sixth
/// round 1.
fn an_and_chain_outside_an_if_narrows_nothing() {
    let unchecked =
        |line: u32| format!("D-OPTIONAL-UNCHECKED: b may be none here (its type is Ball?) :{line}");
    assert_eq!(
        all(&with(
            "fn moving(b: Ball?) -> bool {
  return b != none && b.vx > 0
}
proc a(b: Ball?) {
  let ok = b != none && b.vx > 0
  flag = b != none && b.vx < 0
}
",
        )),
        [unchecked(6), unchecked(9), unchecked(10)]
    );
}

/// `b == none || b.vx == 0` was silent, inside an `if` condition and out,
/// until rulings ▸ Seventy-sixth round 1; it is reported in both.
#[test]
fn an_or_with_a_none_test_outside_an_if_is_reported_as_inside() {
    assert_eq!(
        all(&with(
            "proc c(b: Ball?) {\n  flag = b == none || b.vx == 0\n}\n",
        )),
        ["D-OPTIONAL-UNCHECKED: b may be none here (its type is Ball?) :6"]
    );
}

/// 03 ▸ Optional references: `if s != none { … s … }` is flow typing,
/// TS-style; inside the block `b` is a live reference, and so is a copy of
/// it. The checker types `let c = b` as `Ball?` (it does not narrow), and
/// optional_flow.rs judges `c` by that type with no record that its value
/// was a narrowed name.
#[test]
fn a_copy_of_a_narrowed_optional_is_not_unchecked() {
    clean(&with(
        "proc a(b: Ball?) {
  if let b {
    let c = b
    c.vx = 1
  }
}
",
    ));
}

// ---- D-OPTIONAL-UNCHECKED: silence where the value can be none -------------

/// 03 ▸ Revision 57: a `!= none` test in an `&&` chain narrows "its later
/// operands". `narrowed_by` collects every operand of the chain and
/// `if_stmt` walks the whole condition narrowed, so a read before the test
/// is silent, and it runs first, when `b` may be none.
#[test]
fn a_field_read_before_the_none_test_in_an_and_chain_is_unchecked() {
    let got = all(&with(
        "var g: i8 = 0\nproc c(b: Ball?) {\n  if b.vx > 0 && b != none {\n    g = 1\n  }\n}\n",
    ));
    assert_eq!(
        got,
        ["D-OPTIONAL-UNCHECKED: b may be none here (its type is Ball?) :7"]
    );
}

// ---- once per cause --------------------------------------------------------

const MAPS: &str = "tiles forest (grass, tree)
tiles cave (rock, mud)
map level1 cell 8 tiles forest legend { '.': grass } \"\"\"
.
\"\"\"
map level2 cell 8 tiles cave legend { '.': rock } \"\"\"
.
\"\"\"
let LEVELS = [level1, level2]
";

/// Rulings ▸ Forty-seventh round 5 and 08's style rule 3 (one diagnostic
/// per cause): the cause here is the one array LEVELS, and one change
/// (splitting the set) cures every index of it. tile_handles.rs ▸ check
/// keys a cause by the handle's source text, so `LEVELS[i]`, `LEVELS[j]`
/// and `LEVELS[i + 1]` in one proc are three diagnostics.
#[test]
fn indexes_of_one_map_array_in_one_callable_are_one_cause() {
    let got = all(&format!(
        "{MAPS}proc a(i: u8, j: u8) {{\n  let t = tile_at(LEVELS[i], 0, 0)\n  let u = tile_at(LEVELS[j], 0, 0)\n  let v = tile_at(LEVELS[i + 1], 0, 0)\n}}\n"
    ));
    assert_eq!(got.len(), 1, "{got:#?}");
    assert!(
        got[0].ends_with("and 2 more places in proc a :11"),
        "{got:#?}"
    );
}

// ---- remedies --------------------------------------------------------------

/// Review rv20 F6 made a declared name used as a color D-TYPE-MISMATCH
/// because "saying it is not declared would be false" (palette_colors.rs).
/// The same holds for a built-in callable: `rand is not declared` is false.
#[test]
fn a_built_in_name_as_a_palette_color_is_not_called_undeclared() {
    let got = all("palette q (white, rand, darkgray, black)\n");
    assert_eq!(got.len(), 1, "{got:#?}");
    assert!(!got[0].contains("is not declared"), "{got:#?}");
}

// ---- pins: green today, each guarding a line no test guarded ----------------

/// literal_locals.rs ▸ steps_type drops what its tries report
/// (`self.out.diags.truncate(reported)`); with that line removed every
/// test passed (rv23's mutation), while this program drew
/// D-NEGATE-UNSIGNED from the `u8` try.
#[test]
fn pin_a_steps_try_reports_nothing_of_its_own() {
    clean("var gi: i8 = 0\nproc p() {\n  var k = 0\n  k = -k\n  gi = k\n}\n");
}

/// A try must hold every literal the local is given (rulings ▸
/// Forty-seventh round 4): from -1 and 200, stepped down, `k` skips `u8`,
/// which holds 200 but not -1, and `i8`, which holds -1 but not 200, and
/// is `i16`. With steps_type's filter weakened to hold either bound, every
/// test passed (rv23's mutation). Since the hard line (rulings ▸ Fifty-second
/// round one) a step down keeps a `u8`, so the literals here take in -1, which
/// rules out `u8` (they were 0 and 200, and the step ruled it out).
#[test]
fn pin_a_try_holds_both_ends_of_the_literals() {
    let src =
        "var w: i16 = 0\nproc p() {\n  var k = 0\n  k = 200\n  k = -1\n  k = k - 1\n  w = k\n}\n";
    clean(src);
    let narrow = src.replace("var w: i16", "var w: i8");
    assert_eq!(
        all(&narrow),
        ["D-NARROWING: assigning i16 (k) to i8 var w loses bits :7"]
    );
}

/// The inner `if` of a narrowed block, its `match`, an `any` predicate, a
/// `for` and an `if` expression all see the narrowing (a pin).
#[test]
fn pin_narrowing_reaches_predicates_loops_and_if_expressions() {
    clean(&with(
        "pool shots: Ball[4]
var g: i8 = 0
proc a1(b: Ball?) {
  if let b {
    if any(shots, it.vx > b.vx) {
      g = b.vx
    }
    for s in shots {
      s.vx = b.vx
    }
    repeat 3 {
      if flag { break }
      b.vx = 1
    }
  }
}
proc a2(b: Ball?, c: Ball?) {
  if let b {
    g = if b.vx > 0 { b.vx } else { 0 }
    if let c {
      b.vx = c.vx
    } else {
      b.vx = 0
    }
    b.vx = 3
  }
}
",
    ));
}
