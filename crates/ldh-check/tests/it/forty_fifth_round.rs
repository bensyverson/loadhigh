//! Rulings ▸ Forty-fifth round 1 and 2 (questions 172 and 173; 03 ▸
//! Arrays): a nested array type's sizes read in the order its indexes are
//! written, and an array's typed index is a `u8` for up to 256 records and
//! a `u16` past that.

fn all(src: &str) -> Vec<String> {
    let parse = ldh_syntax::check("t.ldh", src);
    assert!(parse.errors().is_empty(), "{src}\n{:?}", parse.errors());
    let parses = [parse];
    ldh_check::check(&parses)
        .diagnostics
        .iter()
        .map(|d| format!("{}: {} :{}", d.code.name(), d.message, d.primary.line))
        .collect()
}

fn clean(src: &str) {
    assert_eq!(all(src), Vec::<String>::new(), "{src}");
}

const DECLS: &str = "var n: u8 = 0
var w: u16 = 0
var grid: u8[2][90]
var cube: u8[2][3][4]
";

fn with(body: &str) -> String {
    format!("{DECLS}{body}")
}

// ---- 1. sizes in index order (question 172) -----------------------------------

#[test]
fn each_index_is_below_the_size_written_in_its_place() {
    clean(&with(
        "proc p() {\n  n = grid[1][89]\n  grid[1][89] = 2\n  n = cube[1][2][3]\n  cube[1][2][3] = 4\n}\n",
    ));
}

#[test]
fn a_first_index_past_the_first_size_is_refused() {
    assert_eq!(
        all(&with("proc p() {\n  n = grid[2][0]\n}\n")),
        vec!["D-LITERAL-RANGE: 2 does not fit an index of grid (max 1) in grid[2] :6"]
    );
}

#[test]
fn a_second_index_past_the_second_size_is_refused() {
    assert_eq!(
        all(&with(
            "proc p() {\n  n = grid[0][90]\n  grid[1][90] = 1\n}\n"
        )),
        vec![
            "D-LITERAL-RANGE: 90 does not fit an index of grid[0] (max 89) in grid[0][90] :6",
            "D-LITERAL-RANGE: 90 does not fit an index of grid[1] (max 89) in grid[1][90] :7",
        ]
    );
}

#[test]
fn the_last_index_of_three_levels_is_below_the_last_size() {
    assert_eq!(
        all(&with("proc p() {\n  n = cube[0][0][4]\n}\n")),
        vec!["D-LITERAL-RANGE: 4 does not fit an index of cube[0][0] (max 3) in cube[0][0][4] :6"]
    );
}

#[test]
fn one_row_is_an_array_of_the_later_sizes() {
    clean(&with(
        "proc p() {\n  let row: u8[90] = grid[1]\n  let plane: u8[3][4] = cube[0]\n}\n",
    ));
    assert_eq!(
        all(&with("proc p() {\n  let row: u8[2] = grid[1]\n}\n")),
        vec!["D-TYPE-MISMATCH: expected u8[2] in local row, found u8[90] (grid[1]) :6"]
    );
}

/// A deliberate pin (green before the change): a message names a nested
/// type as it is written, whichever way the sizes are stored.
#[test]
fn a_nested_type_is_named_as_it_is_written() {
    assert_eq!(
        all("var a: u8[2][3]\nvar b: u8[2][4] = a\n"),
        vec!["D-TYPE-MISMATCH: expected u8[2][4] in var b, found u8[2][3] (a) :2"]
    );
}

#[test]
fn a_nested_rule_fills_the_sizes_in_index_order() {
    clean("let G: u8[2][3] = [for i in 0..2: [for j in 0..3: i + j]]\n");
    clean("var g: u8[2][3] = [[1, 2, 3], [4, 5, 6]]\n");
}

#[test]
fn a_parameters_nested_type_reads_the_same() {
    clean(&with(
        "proc f(g: u8[2][90]) {\n  n = g[1][89]\n}\nproc q() {\n  f(grid)\n}\n",
    ));
    assert_eq!(
        all(&with("proc f(g: u8[2][90]) {\n  n = g[89][1]\n}\n")),
        vec!["D-LITERAL-RANGE: 89 does not fit an index of g (max 1) in g[89] :6"]
    );
}

// ---- 2. a typed index as wide as its array needs (question 173) -----------------

const MOBS: &str = "record Mob { hp: u8 }
var mobs: Mob[300]
var foes: Mob[256]
var big: Mob[257]
var n: u8 = 0
var w: u16 = 0
";

/// A deliberate pin (green before the change): the boundary stays a `u8`.
#[test]
fn an_index_of_up_to_256_records_is_a_u8() {
    clean(&format!(
        "{MOBS}proc p() {{\n  let i: foes.Index = 255\n  n = i\n  w = i\n  foes[i].hp = n\n}}\n"
    ));
}

#[test]
fn an_index_past_256_records_is_a_u16() {
    clean(&format!(
        "{MOBS}proc p() {{\n  let i: mobs.Index = 299\n  w = i\n  mobs[i].hp = 1\n  let k: big.Index = 256\n  w = k\n}}\n"
    ));
    assert_eq!(
        all(&format!(
            "{MOBS}proc p() {{\n  let i: mobs.Index = 299\n  n = i\n  let k: big.Index = 0\n  n = k\n}}\n"
        )),
        vec![
            "D-NARROWING: assigning u16 (i) to u8 var n loses bits :9",
            "D-NARROWING: assigning u16 (k) to u8 var n loses bits :11",
        ]
    );
}

#[test]
fn a_wide_index_in_arithmetic_and_as_a_pair_binder_is_a_u16() {
    assert_eq!(
        all(&format!(
            "{MOBS}proc p() {{\n  let i: mobs.Index = 1\n  n = i + 1\n  for (j, m) in mobs {{\n    n = j\n  }}\n}}\n"
        )),
        vec![
            "D-NARROWING: assigning u16 (i + 1) to u8 var n loses bits :9",
            "D-NARROWING: assigning u16 (j) to u8 var n loses bits :11",
        ]
    );
}

/// A deliberate pin (green before the change): a wide index still passes
/// where its type or a `u16` is expected.
#[test]
fn a_wide_index_parameter_takes_a_wide_index() {
    clean(&format!(
        "{MOBS}proc f(i: mobs.Index, x: u16) {{\n  mobs[i].hp = 1\n}}\nproc p() {{\n  let i: mobs.Index = 299\n  f(i, i)\n}}\n"
    ));
}
