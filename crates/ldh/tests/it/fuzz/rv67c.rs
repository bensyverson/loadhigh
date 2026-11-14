//! Review rv67c's probes of ldh-fuzz (8ee9740e): each failing one is
//! marked `#[ignore = "rv67c F<n>: …"]`, the fix's red test.

use ldh_fuzz::judge;

/// The KNOWN entry `untyped: D-UNKNOWN-NAME` (leaf npJ5ln) silenced every
/// accepted program the elaborator alone refused as an unknown name, so a
/// new class of that code was never reported. Since the cut-over (leaf
/// kVipam) the elaborator's refusal is the checker's: each is refused,
/// and no `untyped:` key of an elaborator code can arise.
#[test]
fn each_unknown_name_class_is_refused() {
    let gap = "game G { target: dmg, edition: 1 }\nprotocol Rival { lane: px }\nactor Car: Rival 8x8 {\n  lane: px = 0\n}\npool cars: Car[2]\nproc show(cs: pool Actor) {\n  for c in cs {\n    let g = c.gap\n  }\n}\nscene A {\n  show(cars)\n  loop { yield }\n}\nstart A\n";
    let push = "game G { target: dmg, edition: 1 }\nvar hs: u8[3] = [0, 0, 0]\nscene A {\n  hs.push(1)\n  loop { yield }\n}\nstart A\n";
    let font = "game G { target: dmg, edition: 1 }\nfont talk fixed\nscene A {\n  text \"Hi\" at (1, 2) font tolk\n  loop { yield }\n}\nstart A\n";
    for src in [gap, push, font] {
        let j = judge(src);
        assert!(
            !j.accepted && j.failures.is_empty(),
            "{j:?}
{src}"
        );
    }
}
