//! A literal-only local is promoted by the literals assigned to it, not to
//! its name (03 ▸ Inference; review rv19 H1): two locals of one name stand
//! only in sibling scopes (03 ▸ Scopes, D-SHADOWS-LOCAL), and each one's
//! writes are its own.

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

const DECLS: &str = "var n: u8 = 0
var w: u16 = 0
var g: bool = false
proc bump(inout v: u8) {
  v += 1
}
";

fn with(body: &str) -> String {
    format!("{DECLS}{body}")
}

fn clean(src: &str) {
    assert_eq!(all(src), Vec::<String>::new(), "{src}");
}

#[test]
fn two_match_arms_locals_are_apart() {
    clean(&with(
        "proc p() {\n  match n {\n    0 => {\n      var x = 0\n      x = 300\n      w = x\n    }\n    _ => {\n      var x = 0\n      n = x\n    }\n  }\n}\n",
    ));
}

#[test]
fn a_loop_bodys_local_and_a_later_local_are_apart() {
    clean(&with(
        "proc p() {\n  for k in 0..3 {\n    var x = 0\n    x = 300\n    w = x\n  }\n  var x = 0\n  n = x\n}\n",
    ));
}

#[test]
fn a_handlers_write_does_not_promote_the_scripts_local() {
    clean(&with(
        "actor A 8x8 {\n  on hit A {\n    var k = 0\n    k = 1000\n    w = k\n  }\n  var k = 0\n  n = k\n  yield\n}\n",
    ));
}

#[test]
fn the_scripts_write_does_not_promote_a_handlers_local() {
    clean(&with(
        "actor A 8x8 {\n  on hit A {\n    var k = 0\n    n = k\n  }\n  var k = 0\n  k = 1000\n  w = k\n  yield\n}\n",
    ));
}

#[test]
fn an_inner_write_promotes_the_inner_local_only() {
    let got = all(&with(
        "proc p() {\n  if g {\n    if g {\n      var x = 0\n      x = 300\n      n = x\n    }\n  }\n  var x = 0\n  n = x\n}\n",
    ));
    assert_eq!(
        got,
        vec!["D-NARROWING: assigning u16 (x) to u8 var n loses bits :12"]
    );
}

#[test]
fn a_siblings_unread_write_leaves_this_local_typed() {
    let got = all(&with(
        "proc p() {\n  if g {\n    var x = 0\n    x = n\n  }\n  var x = 0\n  g = x\n}\n",
    ));
    assert_eq!(
        got,
        vec!["D-TYPE-MISMATCH: expected bool in var g, found u8 (x) :13"]
    );
}

#[test]
fn a_siblings_inout_argument_leaves_this_local_typed() {
    let got = all(&with(
        "proc p() {\n  if g {\n    var x = 0\n    bump(&x)\n  }\n  var x = 0\n  g = x\n}\n",
    ));
    assert_eq!(
        got,
        vec!["D-TYPE-MISMATCH: expected bool in var g, found u8 (x) :13"]
    );
}

#[test]
fn a_later_siblings_write_does_not_promote_an_earlier_local() {
    let got = all(&with(
        "proc p() {\n  if g {\n    var x = 0\n    n = x\n  }\n  var x = 0\n  x = 300\n  n = x\n}\n",
    ));
    assert_eq!(
        got,
        vec!["D-NARROWING: assigning u16 (x) to u8 var n loses bits :14"]
    );
}
