//! Step 4.5's jump rewrites (project/2026-11-27-typed-backend-design.md
//! ▸ Step 4.5; leaf Y0tol5) on lowered code: a conditional pair inverted
//! onto A's code laid out after it, a jump to a jump threaded, and `jr`
//! where a label is in reach. The text-level cases are in ldh's
//! tests/it/jumps.rs; here a program of branches, `else` chains, loops
//! and calls agrees with the interpreter with every rewrite on.

use crate::built_roms::lowered;
use crate::rv114_probes::{must_agree, ticks};
use ldh_gb::TrackSwitches as Switches;

const BRANCHES: &str = r"game GbJumps { target: dmg, edition: 1 }
var x: u8 = 0
var y: u8 = 7
var w: u8 = 0
var n: u8 = 0
var seen: u8 = 0
proc pick(a: u8, b: u8) -> u8 {
  if a < b {
    if a == 0 { return 1 }
    return 2
  } else if a == b {
    return 3
  } else {
    if b & 1 == 0 { return 4 } else { return 5 }
  }
}
scene S {
  every frame {
    w = 0
    if x & 1 == 0 { w = w | 1 } else { w = w | 2 }
    if x & 2 == 0 {
      if x & 4 == 0 { w = w | 4 } else { w = w | 8 }
    } else if x & 8 == 0 {
      w = w | 16
    } else {
      w = w | 32
    }
    n = 0
    while n < (x & 7) max 8 {
      if n == 3 { w = w +% 64 }
      n += 1
    }
    let p = pick(x & 3, y & 3)
    seen = seen +% p +% w
    x = x +% 1
    if x & 15 == 0 { y = y +% 5 }
  }
  loop { yield }
}
start S
";

/// The scripts' and routines' code of `source`'s assembly under `sw`,
/// from the first script block on.
fn code_of(name: &str, source: &str, sw: Switches) -> String {
    let asm = ldh_gb::track_with(sw, || lowered(name, source).expect("emits").1);
    let at = asm.find("\nS0_B0:").expect("the first script");
    asm[at..].to_owned()
}

/// `jp cc, A` followed by a plain `jp`: a pair the layout inverts.
fn pairs(code: &str) -> usize {
    let lines: Vec<&str> = code.lines().collect();
    lines
        .windows(2)
        .filter(|w| {
            let cond = ["\tjp z, ", "\tjp nz, ", "\tjp c, ", "\tjp nc, "]
                .iter()
                .any(|p| w[0].starts_with(p));
            cond && w[1].starts_with("\tjp ") && !w[1].contains(',')
        })
        .count()
}

/// With the rewrites on, the pairs the lowering writes for `if … else`
/// are gone and some jumps are `jr`; with them off, both are there.
#[test]
fn the_lowered_branches_lose_their_pairs_and_take_jr() {
    let off = Switches {
        layout: false,
        thread: false,
        relax: false,
        ..Switches::DEFAULT
    };
    let before = code_of("gbjumps", BRANCHES, off);
    assert!(pairs(&before) > 2, "{before}");
    assert!(
        !before.contains("\tjr z, S") && !before.contains("\tjr nz, S"),
        "{before}"
    );
    let after = code_of("gbjumps", BRANCHES, Switches::DEFAULT);
    assert!(pairs(&after) < pairs(&before), "{after}");
    assert!(
        after.contains("\tjr z, S") || after.contains("\tjr nz, S"),
        "{after}"
    );
    assert!(after.len() < before.len());
}

/// The module's smoke: every rewrite on, the branches agree with the
/// interpreter as `x` walks every combination of its low bits.
#[test]
fn every_jump_rewrite_on_agrees_with_the_interpreter() {
    must_agree("gbjumps", BRANCHES, &ticks(80));
}

/// Every rewrite off, the same program agrees (the switches' off side).
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_every_jump_rewrite_off_agrees_with_the_interpreter() {
    let off = Switches {
        layout: false,
        thread: false,
        relax: false,
        ..Switches::DEFAULT
    };
    ldh_gb::track_with(off, || must_agree("gbjumps-off", BRANCHES, &ticks(80)));
}
