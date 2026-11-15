//! Review rv118's probes on the interpreter half of f275b1c4.

use ldh_interp::TestOutcome;

use crate::waits::outcomes;

fn one(src: &str) -> TestOutcome {
    let mut o = outcomes(src);
    assert_eq!(o.len(), 1, "{o:?}");
    o.pop().unwrap().1
}

/// `for` over an array visits every element, a reference to an actor
/// killed this tick included (exec.rs ▸ for_step: "an array's elements
/// are all visited"); `any` and `all` over the same array must agree with
/// it, but builtins.rs ▸ any_all skips any actor item killed this tick,
/// arrays included.
#[test]
#[ignore = "red probe: rv118 any/all skip a killed actor in a plain array, which for visits"]
fn any_over_an_array_visits_a_killed_reference_as_for_does() {
    let o = one("protocol Hurt {
  hp: u8
}
actor B: Hurt 8x8 {
  hp: u8 = 1
  loop { yield }
}
pool bs: B[2]
var n: u8 = 0
var some: bool = false
var each: bool = true
scene S {
  if let x = spawn B(hp: 5) in bs {
    let a: B[1] = [x]
    kill x
    for y in a {
      n = n + 1
    }
    some = any(a, n == 1)
    each = all(a, n == 0)
  }
  wait 100
}
start S
test T \"array\" in S {
  tick 4
  expect n == 1
  expect some == true
  expect each == false
}
");
    assert_eq!(o, TestOutcome::Passed);
}

/// A chain of stored texts, each naming the one before twice through a
/// top-level array's element (a place, read when shown, so question 603's
/// copy bound never sees it), shows 2^n glyphs: rendering is exponential
/// in the program's length and unbounded, with no stop by name or limit.
fn doubling(n: usize) -> String {
    let mut body = String::from("  a[0] = \"x\"\n");
    for i in 1..n {
        body.push_str(&format!(
            "  a[{i}] = \"{{a[{}]}}{{a[{}]}}\"\n",
            i - 1,
            i - 1
        ));
    }
    format!(
        "var a: text[{n}]
scene S {{
{body}  text a[{}] at (0, 0)
  wait 100
}}
start S
test T \"doubling\" in S {{
  tick 2
}}
",
        n - 1
    )
}

/// 22 stored texts, the last showing 2^21 glyphs, take about 4.7 s
/// (debug, M1), four times as long for each 2 more: 40 lines would run for
/// days and exhaust memory before TextOutsideMap, judged on the finished
/// glyphs, could stop it. A text past the map's cells could stop as it is
/// rendered, in milliseconds.
#[test]
#[ignore = "red probe: rv118 a stored text's places render 2^n glyphs before any stop"]
fn a_doubling_chain_of_stored_texts_stops_before_rendering_millions_of_glyphs() {
    let t = std::time::Instant::now();
    let o = one(&doubling(22));
    assert!(matches!(o, TestOutcome::Stopped { .. }), "{o:?}");
    assert!(
        t.elapsed() < std::time::Duration::from_millis(500),
        "{:?}",
        t.elapsed()
    );
}
