//! Review rvfive's probes of parked records an `emit` raises: emitters
//! before and after the record in the walk, and several emits a tick.

use crate::busy_handlers::{HEAD, all_agree};
use crate::rv114_probes::ticks;

fn game(head: &str, main: &str) -> String {
    format!(
        "{HEAD}event E
var x: bool = false
actor T 8x8 {{
  on E {{
{head}
    par {{
      wait until x
      n +%= 1
    }} with {{
      wait until !x
      wait 2
      n +%= 100
    }}
    m +%= 1
    par {{
      wait 1
    }} with {{
      yield
      yield
      n +%= 1000
    }}
  }}
  loop {{ yield }}
}}
actor U 8x8 {{
  loop {{
    emit E
    yield
  }}
}}
pool us: U[1]
pool ts: T[2]
pool vs: U[1]
scene S {{
  on E {{
{head}
    par {{
      wait until x
      n +%= 1
    }} with {{
      wait until !x
      n +%= 100
    }}
  }}
  spawn U() in us
  spawn T(pos: (0, 0)) in ts
  spawn T(pos: (8, 0)) in ts
  spawn U() in vs
  loop {{
    i +%= 1
    x = i % 7 < 3
{main}
    yield
  }}
}}
start S
"
    )
}

#[test]
#[ignore = "pre-release: review probe"]
fn prerelease_rvfive_raised_records_that_park() {
    let mut cases = Vec::new();
    for (h, head) in [("yield", "    yield"), ("timed", "    wait 2")] {
        for (a, main) in [
            ("one", ""),
            ("two", "    emit E\n    emit E"),
            (
                "susp",
                "    if i % 6 == 4 { suspend others { emit E\n wait 3 } }",
            ),
        ] {
            cases.push((format!("{h}-{a}"), game(head, main)));
        }
    }
    let cases: Vec<_> = cases
        .iter()
        .map(|(n, s)| (n.as_str(), s.clone(), ticks(60)))
        .collect();
    all_agree("rvf-raise", &cases);
}
