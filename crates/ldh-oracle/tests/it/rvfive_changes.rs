//! Review rvfive's probes of parked and tracked handlers through pauses,
//! faded cuts, restarts, pool loops in branches and nested loops.

use crate::busy_handlers::{HEAD, all_agree};
use crate::rv114_probes::ticks;

fn game(act: &str, pause: &str, body: &str) -> String {
    format!(
        "{HEAD}event E
var x: bool = false
var starts: u8 = 0
actor T 8x8 {{
  k: u8 = 0
  y: bool = false
  on E {{
    yield
{body}
  }}
  when y {{
{body}
  }}
  loop {{
    k +%= 1
    if k % 5 == 1 {{ y = true }}
    if k % 5 == 4 {{ y = false }}
    yield
  }}
}}
pool ts: T[2]
scene S {{
  every 4 {{
{body}
  }}
  when x {{
{body}
  }}
{pause}
  starts +%= 1
  spawn T(pos: (0, 0)) in ts
  yield
  spawn T(pos: (8, 0)) in ts
  loop {{
    i +%= 1
    if i % 5 == 1 {{ x = true }}
    if i % 5 == 4 {{ x = false }}
    {act}
    emit E
    yield
  }}
}}
start S
"
    )
}

#[test]
#[ignore = "pre-release: review probe"]
fn prerelease_rvfive_changes_and_pauses() {
    let par = "par {
  wait 1
  n +%= 1
} with {
  wait 4
  n +%= 100
} finally {
  m +%= 1
}";
    let race = "race {
  wait 9
  n +%= 1000
} with {
  wait 3
  n +%= 10
} finally {
  m +%= 100
}";
    let walks = "par {
  for t in ts {
    t.k +%= 1
    wait 1
  }
} with {
  for t in ts {
    n +%= t.k as u16
    wait 2
  }
}";
    let nested = "repeat 2 {
  loop {
    par {
      wait 1
    } with {
      race {
        par {
          wait 2
          n +%= 1
        } with {
          wait 3
          n +%= 2
        }
      } with {
        wait 7
      }
      break
    }
  }
  race {
    wait 2
  } with {
    par {
      wait 1
    } with {
      wait 5
    } finally {
      m +%= 1
    }
  }
}";
    let restart = "if i % 11 == 6 { goto S }";
    let faded = "if i % 17 == 6 { cut fade 4 { goto S } }";
    let blank = "if i % 7 == 3 { cut { n +%= 3 } }";
    let faded_stay = "if i % 17 == 6 { cut fade 4 { n +%= 3 } }";
    let seam = "if i % 13 == 6 { goto S seamless }";
    let others = "if i % 7 == 3 { suspend others { wait 3 } }";
    let mut cases = Vec::new();
    for (b, body) in [
        ("par", par),
        ("race", race),
        ("walks", walks),
        ("nested", nested),
    ] {
        for (a, act) in [
            ("none", ""),
            ("restart", restart),
            ("seam", seam),
            ("others", others),
            ("blank", blank),
            ("faded", faded),
            ("fadedstay", faded_stay),
        ] {
            let mut src = game(act, "", body);
            // An `every N` whose body waits is not built with a `cut`.
            if act.contains("cut") {
                src = src.replace("every 4 {", "every frame {");
            }
            cases.push((format!("{b}-{a}"), src));
        }
    }
    let cases: Vec<_> = cases
        .iter()
        .map(|(n, s)| (n.as_str(), s.clone(), ticks(60)))
        .collect();
    all_agree("rvf-ch", &cases);
}
