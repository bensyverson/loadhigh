//! Review rv118's probes on the interpreter half of f275b1c4.

use ldh_interp::{DebugCheck, RunError, TestOutcome};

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
/// in the program's length. `n` past 8 nests past the 8 levels a shown
/// text may nest (rulings ▸ Hundred-seventeenth round 3).
fn doubling(n: usize) -> String {
    let mut body = String::from("  a[0] = \"x\"\n");
    for i in 1..n {
        body.push_str(&format!(
            "  a[{i}] = \"{{a[{}]}}{{a[{}]}}\"\n",
            i - 1,
            i - 1
        ));
    }
    shown(n, &body)
}

/// A program that runs `body`, filling `a`, `n` stored texts, then shows
/// `a[n - 1]`.
fn shown(n: usize, body: &str) -> String {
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

/// `a[7]` shows 2^21 glyphs, as `doubling(22)`'s last text does, through 8
/// levels (support.rs ▸ eightfold_texts).
fn eightfold() -> String {
    shown(8, &crate::support::eightfold_texts())
}

/// 22 stored texts, the last showing 2^21 glyphs, took about 4.7 s
/// (debug, M1), four times as long for each 2 more: 40 lines would run for
/// days and exhaust memory before TextOutsideMap, judged on the finished
/// glyphs, could stop it. The render now stops once the text passes the
/// map's 1,024 cells, as `TextPastMap`, which only a stop as it renders
/// raises for a text this long (a finished 2^21 glyphs was
/// `TextOutsideMap`). The time it takes is the pre-release test below's.
/// The 2^21 glyphs are shown through 8 levels, each naming the one before 8
/// times: the 22 levels this probe nested now stop as `text_too_deep`
/// first (below).
#[test]
fn a_doubling_chain_of_stored_texts_stops_before_rendering_millions_of_glyphs() {
    let o = one(&eightfold());
    assert!(
        matches!(
            &o,
            TestOutcome::Stopped {
                error: RunError::Debug {
                    check: DebugCheck::TextPastMap { cells: 1024, .. },
                    ..
                },
                ..
            }
        ),
        "{o:?}"
    );
}

/// The 22-level chain stops at its ninth level, before a glyph is rendered
/// (rulings ▸ Hundred-seventeenth round 3).
#[test]
fn a_doubling_chain_22_deep_stops_as_text_too_deep() {
    let o = one(&doubling(22));
    assert!(
        matches!(
            &o,
            TestOutcome::Stopped {
                error: RunError::Debug {
                    check: DebugCheck::TextTooDeep { limit: 8 },
                    ..
                },
                ..
            }
        ),
        "{o:?}"
    );
}

/// The same stop, in milliseconds rather than seconds: a time bound, so
/// pre-release only (AGENTS.md).
#[test]
#[ignore = "pre-release: measures wall time"]
fn prerelease_timing_a_doubling_chain_of_stored_texts_stops_in_milliseconds() {
    let t = std::time::Instant::now();
    let o = one(&eightfold());
    assert!(matches!(o, TestOutcome::Stopped { .. }), "{o:?}");
    assert!(
        t.elapsed() < std::time::Duration::from_millis(500),
        "{:?}",
        t.elapsed()
    );
}
