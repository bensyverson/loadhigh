//! Leaf `A0A2yv`: review rv23's findings, beyond its probes
//! (rv23_probes.rs): one cause per handle's array or `fn`, a stepped
//! local's remedy for any step, and a built-in's name as a palette color.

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

fn clean(src: &str) {
    assert_eq!(all(src), Vec::<String>::new(), "{src}");
}

const MAPS: &str = "tiles forest (grass, tree)
tiles cave (rock, mud)
map level1 cell 8 tiles forest legend { '.': grass } \"\"\"
.
\"\"\"
map level2 cell 8 tiles cave legend { '.': rock } \"\"\"
.
\"\"\"
let LEVELS = [level1, level2]
let OTHERS = [level2, level1]
fn pick(k: u8) -> map {
  if k == 0 { return level1 }
  return level2
}
";

/// Two calls of one `fn` as handles are one cause: which maps it returns.
#[test]
fn calls_of_one_map_fn_in_one_callable_are_one_cause() {
    let got = all(&format!(
        "{MAPS}proc a() {{\n  let t = tile_at(pick(0), 0, 0)\n  let u = tile_at(pick(1), 0, 0)\n}}\n"
    ));
    assert_eq!(got.len(), 1, "{got:#?}");
    assert!(got[0].contains("and 1 more place in proc a"), "{got:#?}");
}

/// Two arrays are two causes, and a parenthesized index is its array's.
#[test]
fn two_map_arrays_are_two_causes_and_parens_are_the_arrays() {
    let got = all(&format!(
        "{MAPS}proc a(i: u8) {{\n  let t = tile_at(LEVELS[i], 0, 0)\n  let u = tile_at(OTHERS[i], 0, 0)\n  let v = tile_at((LEVELS[0]), 0, 0)\n}}\n"
    ));
    assert_eq!(got.len(), 2, "{got:#?}");
    assert!(got[0].contains("and 1 more place in proc a"), "{got:#?}");
}

/// A step that is not `k = k op e` keeps the local's literal type too:
/// `5 - k` on a `u32` is a `u32` under the hard line (rulings ▸
/// Fifty-second round 1), so the local needs no annotation. (While the
/// step was an `i32` this was D-ANNOTATION-NEEDED, whose remedy this test
/// followed.)
#[test]
fn a_u32_locals_step_with_the_local_on_the_right_checks_clean() {
    clean("proc h() {\n  var k = 4000000000\n  k = 5 - k\n  let b: u32 = k\n}\n");
}

/// A built-in value's name as a color names its type.
#[test]
fn a_built_in_value_as_a_palette_color_is_a_type_mismatch() {
    let got = all("palette q (white, ticks, darkgray, black)\n");
    assert_eq!(
        got,
        ["D-TYPE-MISMATCH: expected a color in palette q, found u32 (ticks) :1"]
    );
}

/// A built-in callable's name as a color is a built-in callable.
#[test]
fn a_built_in_callable_as_a_palette_color_is_a_type_mismatch() {
    let got = all("palette q (white, rand, darkgray, black)\n");
    assert_eq!(
        got,
        ["D-TYPE-MISMATCH: expected a color in palette q, found built-in callable (rand) :1"]
    );
}
